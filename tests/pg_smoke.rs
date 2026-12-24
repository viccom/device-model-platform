use std::time::{SystemTime, UNIX_EPOCH};

use device_model_platform::domain::{
    now_secs, BusinessProfile, BusinessProfileStatus, Category, DeviceModel, Document,
    DocumentOwnerType, DocumentType, Extensions, ModelStatus, ModelVersion, ModelVersionStatus,
    Projection, ProjectionRules, ProjectionStatus, TagProps, TagRw, TagTemplate, Vendor,
    VersionContent,
};
use device_model_platform::store::{
    business_profile, category, document, model, projection, vendor, version, Db,
};

#[tokio::test]
#[ignore = "requires DMP_TEST_PG_URL pointing at a dedicated PostgreSQL test database"]
async fn postgres_connect_migrate_and_ready() {
    let Some(url) = std::env::var("DMP_TEST_PG_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        if std::env::var("DMP_REQUIRE_PG").as_deref() == Ok("1") {
            panic!("DMP_REQUIRE_PG=1 but DMP_TEST_PG_URL is not set");
        }
        eprintln!("DMP_TEST_PG_URL is not set; PostgreSQL smoke test skipped");
        return;
    };

    let db = Db::connect(&url, 2).await.expect("connect postgres");
    db.migrate().await.expect("migrate postgres");
    db.ping().await.expect("ping postgres");
    assert!(db.ready().await.expect("ready postgres"));
}

/// PG 侧 store/约束 parity：验证新表、批量查询、CHECK 与 FK 在 PostgreSQL 上同样成立。
#[tokio::test]
#[ignore = "requires DMP_TEST_PG_URL pointing at a dedicated PostgreSQL test database"]
async fn postgres_store_parity_and_constraints() {
    let Some(url) = std::env::var("DMP_TEST_PG_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        if std::env::var("DMP_REQUIRE_PG").as_deref() == Ok("1") {
            panic!("DMP_REQUIRE_PG=1 but DMP_TEST_PG_URL is not set");
        }
        eprintln!("DMP_TEST_PG_URL is not set; PostgreSQL parity test skipped");
        return;
    };
    let db = Db::connect(&url, 2).await.expect("connect postgres");
    db.migrate().await.expect("migrate postgres");
    let Db::Postgres(pool) = &db else {
        panic!("expected postgres pool");
    };

    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos()
        .to_string();
    let vendor_id = format!("pg-v-{suffix}");
    let category_id = format!("pg-c-{suffix}");
    let model_code = format!("pg-m-{suffix}");
    let now = now_secs();
    let actor = "pg-test";

    vendor::create(
        &db,
        &Vendor {
            vendor_id: vendor_id.clone(),
            name: "PG Vendor".to_string(),
            aliases: Vec::new(),
            desc: None,
            extensions: Extensions::new(),
            created_at: now,
            updated_at: now,
        },
        actor,
    )
    .await
    .expect("create vendor");
    category::create(
        &db,
        &Category {
            category_id: category_id.clone(),
            parent_id: None,
            name: "PG Category".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: Extensions::new(),
            created_at: now,
            updated_at: now,
        },
        actor,
    )
    .await
    .expect("create category");
    model::create(
        &db,
        &DeviceModel {
            model_code: model_code.clone(),
            vendor_id: vendor_id.clone(),
            category_id: category_id.clone(),
            model_no: format!("PG-{suffix}"),
            name: None,
            desc: None,
            identifiers: Vec::new(),
            aliases: Vec::new(),
            oem_equivalents: Vec::new(),
            doc_refs: Vec::new(),
            status: ModelStatus::Active,
            extensions: Extensions::new(),
            created_at: now,
            updated_at: now,
        },
        actor,
    )
    .await
    .expect("create model");

    let draft = ModelVersion {
        model_code: model_code.clone(),
        revision: 0,
        label: None,
        status: ModelVersionStatus::Draft,
        hardware_rev: None,
        firmware_range: None,
        compat: None,
        content: VersionContent {
            params: Vec::new(),
            tags: vec![TagTemplate {
                name: "ua".to_string(),
                semantic: Some("meter.voltage_a".to_string()),
                data_type: "f32".to_string(),
                unit: Some("V".to_string()),
                rw: TagRw::R,
                addr_template: Some("holding:0:f32".to_string()),
                props: TagProps::default(),
                desc: None,
                extensions: Extensions::new(),
            }],
            comm_profiles: Vec::new(),
        },
        content_hash: None,
        edit_version: 1,
        created_at: now,
        updated_at: now,
        published_at: None,
        retired_at: None,
    };
    let created = version::create_next_draft(&db, draft, actor)
        .await
        .expect("create draft");
    assert_eq!(created.revision, 1);
    version::publish(&db, &model_code, 1, actor)
        .await
        .expect("publish");
    let published = version::get(&db, &model_code, 1)
        .await
        .expect("get")
        .expect("published row");
    assert_eq!(published.status, ModelVersionStatus::Published);

    let profile = BusinessProfile {
        model_code: model_code.clone(),
        profile_id: "billing".to_string(),
        name: "计费".to_string(),
        select: vec!["tag:ua".to_string()],
        extend: Vec::new(),
        status: BusinessProfileStatus::Draft,
        desc: None,
        edit_version: 1,
        created_at: now,
        updated_at: now,
        published_at: None,
    };
    profile.validate().expect("valid profile");
    business_profile::create(&db, &profile, actor)
        .await
        .expect("create profile");
    business_profile::publish(&db, &model_code, "billing", actor)
        .await
        .expect("publish profile");
    let profiles =
        business_profile::list_published_by_model(&db, std::slice::from_ref(&model_code))
            .await
            .expect("list profiles");
    assert_eq!(profiles.len(), 1);

    let doc = Document {
        doc_id: format!("doc-pg-{suffix}"),
        owner_type: DocumentOwnerType::Model,
        owner_id: model_code.clone(),
        doc_type: DocumentType::Manual,
        title: "手册".to_string(),
        version: None,
        lang: Some("zh-CN".to_string()),
        uri: "https://example.com/manual.pdf".to_string(),
        checksum: None,
        notes: None,
        edit_version: 1,
        created_at: now,
        updated_at: now,
    };
    doc.validate().expect("valid document");
    document::create(&db, &doc, actor)
        .await
        .expect("create document");
    let documents = document::list_by_owners(&db, &[], std::slice::from_ref(&model_code), &[])
        .await
        .expect("list documents");
    assert_eq!(documents.len(), 1);

    let bad_owner = sqlx::query(
        "INSERT INTO documents (doc_id, owner_type, owner_id, doc_type, title, uri, created_at, updated_at) VALUES ($1, 'bogus', 'm', 'manual', 't', 'https://e.com/x', 1, 1)",
    )
    .bind(format!("doc-bad-owner-{suffix}"))
    .execute(pool)
    .await;
    assert!(bad_owner.is_err(), "owner_type must be CHECKed");

    let bad_doc_type = sqlx::query(
        "INSERT INTO documents (doc_id, owner_type, owner_id, doc_type, title, uri, created_at, updated_at) VALUES ($1, 'model', 'm', 'bogus', 't', 'https://e.com/x', 1, 1)",
    )
    .bind(format!("doc-bad-type-{suffix}"))
    .execute(pool)
    .await;
    assert!(bad_doc_type.is_err(), "doc_type must be CHECKed");

    let bad_version = sqlx::query(
        "INSERT INTO model_versions (model_code, revision, status, content_json, created_at, updated_at) VALUES ($1, 9999, 'bogus', '{}', 1, 1)",
    )
    .bind(&model_code)
    .execute(pool)
    .await;
    assert!(bad_version.is_err(), "version status must be CHECKed");

    let bad_projection = sqlx::query(
        "INSERT INTO projections (name, version, output_schema, rules_json, status, created_at, updated_at) VALUES ($1, 1, 1, '{}', 'bogus', 1, 1)",
    )
    .bind(format!("pg-bad-projection-{suffix}"))
    .execute(pool)
    .await;
    assert!(bad_projection.is_err(), "projection status must be CHECKed");

    let bad_profile = sqlx::query(
        "INSERT INTO business_profiles (model_code, profile_id, name, status, created_at, updated_at) VALUES ($1, 'bad', 'bad', 'bogus', 1, 1)",
    )
    .bind(&model_code)
    .execute(pool)
    .await;
    assert!(bad_profile.is_err(), "profile status must be CHECKed");

    let indexed: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tag_index WHERE model_code = $1")
        .bind(&model_code)
        .fetch_one(pool)
        .await
        .expect("tag count");
    assert_eq!(indexed, 1);
    sqlx::query("DELETE FROM model_versions WHERE model_code = $1 AND revision = 1")
        .bind(&model_code)
        .execute(pool)
        .await
        .expect("delete version");
    let indexed: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tag_index WHERE model_code = $1")
        .bind(&model_code)
        .fetch_one(pool)
        .await
        .expect("tag count");
    assert_eq!(indexed, 0, "tag_index must cascade on version delete");

    sqlx::query("DELETE FROM documents WHERE owner_id = $1")
        .bind(&model_code)
        .execute(pool)
        .await
        .expect("cleanup documents");
    sqlx::query("DELETE FROM device_models WHERE model_code = $1")
        .bind(&model_code)
        .execute(pool)
        .await
        .expect("cleanup model");
}

/// 发布与草稿编辑并发时，发布不得用旧 content 覆盖已提交的编辑。
/// 该竞态只在 PostgreSQL 的 READ COMMITTED 下出现（SQLite BEGIN IMMEDIATE 串行化）。
#[tokio::test]
#[ignore = "requires DMP_TEST_PG_URL pointing at a dedicated PostgreSQL test database"]
async fn postgres_concurrent_draft_edit_and_publish_never_loses_update() {
    let Some(url) = std::env::var("DMP_TEST_PG_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        if std::env::var("DMP_REQUIRE_PG").as_deref() == Ok("1") {
            panic!("DMP_REQUIRE_PG=1 but DMP_TEST_PG_URL is not set");
        }
        eprintln!("DMP_TEST_PG_URL is not set; PostgreSQL concurrency test skipped");
        return;
    };
    let db = Db::connect(&url, 4).await.expect("connect postgres");
    db.migrate().await.expect("migrate postgres");
    let Db::Postgres(pool) = &db else {
        panic!("expected postgres pool");
    };

    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos()
        .to_string();
    let vendor_id = format!("pg-race-v-{suffix}");
    let category_id = format!("pg-race-c-{suffix}");
    let model_code = format!("pg-race-m-{suffix}");
    let now = now_secs();
    let actor = "pg-race-test";

    vendor::create(
        &db,
        &Vendor {
            vendor_id: vendor_id.clone(),
            name: "PG Race Vendor".to_string(),
            aliases: Vec::new(),
            desc: None,
            extensions: Extensions::new(),
            created_at: now,
            updated_at: now,
        },
        actor,
    )
    .await
    .expect("create vendor");
    category::create(
        &db,
        &Category {
            category_id: category_id.clone(),
            parent_id: None,
            name: "PG Race Category".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: Extensions::new(),
            created_at: now,
            updated_at: now,
        },
        actor,
    )
    .await
    .expect("create category");
    model::create(
        &db,
        &DeviceModel {
            model_code: model_code.clone(),
            vendor_id: vendor_id.clone(),
            category_id: category_id.clone(),
            model_no: format!("RACE-{suffix}"),
            name: None,
            desc: None,
            identifiers: Vec::new(),
            aliases: Vec::new(),
            oem_equivalents: Vec::new(),
            doc_refs: Vec::new(),
            status: ModelStatus::Active,
            extensions: Extensions::new(),
            created_at: now,
            updated_at: now,
        },
        actor,
    )
    .await
    .expect("create model");

    let content = |unit: &str| VersionContent {
        params: Vec::new(),
        tags: vec![TagTemplate {
            name: "ua".to_string(),
            semantic: None,
            data_type: "f32".to_string(),
            unit: Some(unit.to_string()),
            rw: TagRw::R,
            addr_template: None,
            props: TagProps::default(),
            desc: None,
            extensions: Extensions::new(),
        }],
        comm_profiles: Vec::new(),
    };

    for _ in 0..30 {
        let created = version::create_next_draft(
            &db,
            ModelVersion {
                model_code: model_code.clone(),
                revision: 0,
                label: None,
                status: ModelVersionStatus::Draft,
                hardware_rev: None,
                firmware_range: None,
                compat: None,
                content: content("V"),
                content_hash: None,
                edit_version: 1,
                created_at: now,
                updated_at: now,
                published_at: None,
                retired_at: None,
            },
            actor,
        )
        .await
        .expect("create draft");
        let updated_content = content("kV");
        let updated = ModelVersion {
            content: updated_content.clone(),
            updated_at: now_secs(),
            ..created.clone()
        };
        let (edited, published) = tokio::join!(
            version::update_draft(&db, &updated, created.edit_version, actor),
            version::publish(&db, &model_code, created.revision, actor),
        );
        if published.is_ok() {
            let stored = version::get(&db, &model_code, created.revision)
                .await
                .expect("get version")
                .expect("published version");
            if let Ok(Some(_)) = edited {
                assert_eq!(
                    stored.content, updated_content,
                    "publish must not overwrite a concurrently committed draft edit"
                );
            }
        }
    }

    let projection_name = format!("pg-race-p-{suffix}");
    let created_projection = Projection {
        name: projection_name.clone(),
        version: 1,
        output_schema: 1,
        rules: ProjectionRules::default(),
        status: ProjectionStatus::Draft,
        content_hash: None,
        edit_version: 1,
        created_at: now,
        updated_at: now,
        published_at: None,
    };
    projection::create(&db, &created_projection, actor)
        .await
        .expect("create projection");
    let mut updated_projection = created_projection.clone();
    updated_projection.output_schema = 2;
    updated_projection.updated_at = now_secs();
    let (edited_projection, published_projection) = tokio::join!(
        projection::update_draft(
            &db,
            &updated_projection,
            created_projection.edit_version,
            actor
        ),
        projection::publish(&db, &projection_name, 1, actor),
    );
    if published_projection.is_ok() {
        let stored = projection::get(&db, &projection_name, 1)
            .await
            .expect("get projection")
            .expect("published projection");
        if let Ok(Some(_)) = edited_projection {
            assert_eq!(
                stored.output_schema, 2,
                "projection publish must not overwrite a concurrently committed draft edit"
            );
        }
        let expected_hash = device_model_platform::domain::content_hash(&serde_json::json!({
            "output_schema": stored.output_schema,
            "rules": stored.rules,
        }));
        assert_eq!(
            stored.content_hash.as_deref(),
            Some(expected_hash.as_str()),
            "published projection hash must match its stored rules"
        );
    }

    sqlx::query("DELETE FROM model_versions WHERE model_code = $1")
        .bind(&model_code)
        .execute(pool)
        .await
        .expect("cleanup versions");
    sqlx::query("DELETE FROM projections WHERE name = $1")
        .bind(&projection_name)
        .execute(pool)
        .await
        .expect("cleanup projection");
    sqlx::query("DELETE FROM device_models WHERE model_code = $1")
        .bind(&model_code)
        .execute(pool)
        .await
        .expect("cleanup model");
}
