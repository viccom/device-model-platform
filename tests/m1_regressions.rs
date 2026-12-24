mod common;

use axum::http::header::ETAG;
use axum::http::StatusCode;
use common::{category_payload, model_payload, vendor_payload, TestApp, TestResponse};

fn etag(response: &TestResponse) -> String {
    response
        .headers
        .get(ETAG)
        .expect("etag header")
        .to_str()
        .expect("etag string")
        .to_string()
}

async fn create_base(app: &TestApp) {
    let (status, _) = app.post("/api/v1/vendors", vendor_payload()).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app.post("/api/v1/categories", category_payload()).await;
    assert_eq!(status, StatusCode::CREATED);
}

/// `identifiers` / `aliases` / `oem_equivalents` 的唯一权威是规范化子表；
/// 设备模型行上的同名 `*_json` 列已由迁移 0007 删除，结构上杜绝双写。
#[tokio::test]
async fn model_row_has_no_legacy_json_columns() {
    let app = TestApp::new().await;
    create_base(&app).await;
    let (status, body) = app
        .post(
            "/api/v1/models",
            serde_json::json!({
                "model_code": "acme-dup",
                "vendor_id": "acme",
                "category_id": "meter",
                "model_no": "DUP",
                "identifiers": [{"scheme": "gtin", "issuer": "gs1", "value": "6951234567890"}],
                "aliases": ["DUP-1"],
                "oem_equivalents": ["acme-dup-oem"],
                "extensions": {}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    match &app.db {
        device_model_platform::store::Db::Sqlite(pool) => {
            let columns: Vec<String> =
                sqlx::query_scalar("SELECT name FROM pragma_table_info('device_models')")
                    .fetch_all(pool)
                    .await
                    .expect("table info");
            for legacy in ["identifiers_json", "aliases_json", "oem_json"] {
                assert!(
                    !columns.iter().any(|column| column == legacy),
                    "legacy column {legacy} must be dropped"
                );
            }
        }
        device_model_platform::store::Db::Postgres(_) => {
            panic!("this regression runs on the sqlite test face")
        }
    }

    let model = device_model_platform::store::model::get(&app.db, "acme-dup")
        .await
        .expect("model")
        .expect("model exists");
    assert!(
        !model.identifiers.is_empty(),
        "child table stays authoritative"
    );
    assert!(!model.aliases.is_empty(), "child table stays authoritative");
}

/// bundle 编译要按 model 批量解析 vendor/category，不能逐型号回查。
#[tokio::test]
async fn vendor_and_category_batch_lookup_returns_only_existing() {
    let app = TestApp::new().await;
    create_base(&app).await;
    let (status, body) = app
        .post(
            "/api/v1/vendors",
            serde_json::json!({"vendor_id": "beta", "name": "Beta"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    let vendors = device_model_platform::store::vendor::get_by_ids(
        &app.db,
        &["acme".to_string(), "beta".to_string(), "ghost".to_string()],
    )
    .await
    .expect("vendors");
    assert_eq!(vendors.len(), 2);
    assert!(vendors.contains_key("acme"));
    assert!(vendors.contains_key("beta"));

    let categories = device_model_platform::store::category::get_by_ids(
        &app.db,
        &["meter".to_string(), "ghost".to_string()],
    )
    .await
    .expect("categories");
    assert_eq!(categories.len(), 1);
    assert!(categories.contains_key("meter"));
}

/// 批量 `IN (...)` 查询必须分块：略高于内部批大小（500）的 id 集合
/// 不能触发后端变量上限，且结果必须完整。
#[tokio::test]
async fn batch_lookups_chunk_large_id_sets() {
    use device_model_platform::domain::{
        now_secs, BusinessProfile, BusinessProfileStatus, Category, DeviceModel, Document,
        DocumentOwnerType, DocumentType, Extensions, ModelStatus, Vendor,
    };
    use device_model_platform::store::{business_profile, category, document, model, vendor};

    let app = TestApp::new().await;
    let now = now_secs();
    let actor = "bulk-test";
    let total = 505;

    let vendor_ids: Vec<String> = (0..total)
        .map(|index| format!("bulk-v-{index:04}"))
        .collect();
    let category_ids: Vec<String> = (0..total)
        .map(|index| format!("bulk-c-{index:04}"))
        .collect();
    let model_codes: Vec<String> = (0..total)
        .map(|index| format!("bulk-m-{index:04}"))
        .collect();

    for index in 0..total {
        vendor::create(
            &app.db,
            &Vendor {
                vendor_id: vendor_ids[index].clone(),
                name: format!("Bulk Vendor {index}"),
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
            &app.db,
            &Category {
                category_id: category_ids[index].clone(),
                parent_id: None,
                name: format!("Bulk Category {index}"),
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
            &app.db,
            &DeviceModel {
                model_code: model_codes[index].clone(),
                vendor_id: vendor_ids[index].clone(),
                category_id: category_ids[index].clone(),
                model_no: format!("BULK-{index:04}"),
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
        business_profile::create(
            &app.db,
            &BusinessProfile {
                model_code: model_codes[index].clone(),
                profile_id: "bulk".to_string(),
                name: "Bulk Profile".to_string(),
                select: Vec::new(),
                extend: Vec::new(),
                status: BusinessProfileStatus::Published,
                desc: None,
                edit_version: 1,
                created_at: now,
                updated_at: now,
                published_at: Some(now),
            },
            actor,
        )
        .await
        .expect("create profile");
        document::create(
            &app.db,
            &Document {
                doc_id: format!("bulk-doc-{index:04}"),
                owner_type: DocumentOwnerType::Vendor,
                owner_id: vendor_ids[index].clone(),
                doc_type: DocumentType::Manual,
                title: format!("Bulk Doc {index}"),
                version: None,
                lang: None,
                uri: "https://example.com/bulk.pdf".to_string(),
                checksum: None,
                notes: None,
                edit_version: 1,
                created_at: now,
                updated_at: now,
            },
            actor,
        )
        .await
        .expect("create document");
    }

    assert_eq!(
        vendor::get_by_ids(&app.db, &vendor_ids)
            .await
            .expect("vendors")
            .len(),
        total
    );
    assert_eq!(
        category::get_by_ids(&app.db, &category_ids)
            .await
            .expect("categories")
            .len(),
        total
    );
    assert_eq!(
        business_profile::list_published_by_model(&app.db, &model_codes)
            .await
            .expect("profiles")
            .len(),
        total
    );
    assert_eq!(
        document::list_by_owners(&app.db, &vendor_ids, &[], &[])
            .await
            .expect("documents")
            .len(),
        total
    );
}

async fn create_model(app: &TestApp, model_code: &str, model_no: &str, extra: serde_json::Value) {
    let mut payload = serde_json::json!({
        "model_code": model_code,
        "vendor_id": "acme",
        "category_id": "meter",
        "model_no": model_no
    });
    if let (Some(target), Some(extra)) = (payload.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            target.insert(key.clone(), value.clone());
        }
    }
    let (status, body) = app.post("/api/v1/models", payload).await;
    assert_eq!(status, StatusCode::CREATED, "create model failed: {body}");
}

#[tokio::test]
async fn vendor_model_no_exact_candidate_respects_vendor_filter() {
    let app = TestApp::new().await;
    let (status, _) = app.post("/api/v1/vendors", vendor_payload()).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/vendors",
            serde_json::json!({"vendor_id": "other", "name": "Other"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app.post("/api/v1/categories", category_payload()).await;
    assert_eq!(status, StatusCode::CREATED);

    for (model_code, vendor_id, model_no) in [
        ("acme-dtz341", "acme", "DTZ341"),
        ("acme-dtz341b", "acme", "DTZ341B"),
        ("other-dtz341", "other", "DTZ341"),
    ] {
        let (status, _) = app
            .post(
                "/api/v1/models",
                serde_json::json!({
                    "model_code": model_code,
                    "vendor_id": vendor_id,
                    "category_id": "meter",
                    "model_no": model_no
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, scoped) = app.get("/api/v1/search?q=DTZ341&vendor_id=acme").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(scoped["status"], "unique");
    assert_eq!(scoped["candidates"][0]["model_code"], "acme-dtz341");
    assert_eq!(scoped["candidates"][0]["matched_on"], "model_no");

    let (status, unscoped) = app.get("/api/v1/search?q=DTZ341").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unscoped["status"], "ambiguous");
    assert_eq!(
        unscoped["candidates"].as_array().expect("candidates").len(),
        2
    );
}

#[tokio::test]
async fn search_model_no_normalizes_separators() {
    let app = TestApp::new().await;
    create_base(&app).await;
    create_model(&app, "acme-dtz341", "DTZ-341", serde_json::json!({})).await;

    for (query, encoded) in [
        ("DTZ 341", "DTZ%20341"),
        ("dtz_341", "dtz_341"),
        ("DTZ-341", "DTZ-341"),
    ] {
        let (status, body) = app.get(&format!("/api/v1/search?q={encoded}")).await;
        assert_eq!(status, StatusCode::OK, "query {query:?}: {body}");
        assert_eq!(body["status"], "unique", "query {query:?}");
        assert_eq!(
            body["candidates"][0]["matched_on"], "model_no",
            "query {query:?} must match model_no, not the fuzzy fallback"
        );
        assert_eq!(body["candidates"][0]["score"], 0.96);
    }
}

#[tokio::test]
async fn model_list_batches_child_rows_by_model_code() {
    let app = TestApp::new().await;
    app.post("/api/v1/vendors", vendor_payload()).await;
    app.post("/api/v1/categories", category_payload()).await;

    for index in 0..12 {
        let mut payload = serde_json::json!({
            "model_code": format!("acme-m{index:02}"),
            "vendor_id": "acme",
            "category_id": "meter",
            "model_no": format!("MODEL-{index:02}"),
            "identifiers": [{
                "scheme": "industry",
                "issuer": "review",
                "value": format!("IDENT-{index:02}")
            }],
            "aliases": [format!("ALIAS-{index:02}")]
        });
        if index > 0 {
            payload["oem_equivalents"] = serde_json::json!([format!("acme-m{:02}", index - 1)]);
        }
        let (status, _) = app.post("/api/v1/models", payload).await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, body) = app.get("/api/v1/models?limit=50").await;
    assert_eq!(status, StatusCode::OK);
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 12);
    for (index, item) in items.iter().enumerate() {
        assert_eq!(item["model_code"], format!("acme-m{index:02}"));
        assert_eq!(item["identifiers"][0]["value"], format!("IDENT-{index:02}"));
        assert_eq!(item["aliases"][0], format!("ALIAS-{index:02}"));
        if index == 0 {
            assert_eq!(item["oem_equivalents"], serde_json::json!([]));
        } else {
            assert_eq!(
                item["oem_equivalents"][0],
                format!("acme-m{:02}", index - 1)
            );
        }
    }

    let (status, page) = app
        .get("/api/v1/models?vendor_id=acme&limit=5&offset=5")
        .await;
    assert_eq!(status, StatusCode::OK);
    let items = page["items"].as_array().expect("page items");
    assert_eq!(items.len(), 5);
    for (offset, item) in items.iter().enumerate() {
        let index = offset + 5;
        assert_eq!(item["model_code"], format!("acme-m{index:02}"));
        assert_eq!(item["identifiers"][0]["value"], format!("IDENT-{index:02}"));
        assert_eq!(item["aliases"][0], format!("ALIAS-{index:02}"));
    }
}

#[tokio::test]
async fn metadata_patch_requires_if_match_and_rotates_etag() {
    let app = TestApp::new().await;

    let vendor = app.post_full("/api/v1/vendors", vendor_payload()).await;
    assert_eq!(vendor.status, StatusCode::CREATED);
    assert_eq!(etag(&vendor), "\"1\"");
    let fetched = app.get_full("/api/v1/vendors/acme").await;
    assert_eq!(etag(&fetched), "\"1\"");
    let (status, body) = app
        .patch("/api/v1/vendors/acme", serde_json::json!({"name": "New"}))
        .await;
    assert_eq!(status, StatusCode::PRECONDITION_FAILED);
    assert_eq!(body["error"]["code"], "precondition_failed");
    let wrong = app
        .patch_if_match(
            "/api/v1/vendors/acme",
            serde_json::json!({"name": "Wrong"}),
            "\"99\"",
        )
        .await;
    assert_eq!(wrong.status, StatusCode::PRECONDITION_FAILED);
    let updated = app
        .patch_if_match(
            "/api/v1/vendors/acme",
            serde_json::json!({"name": "New"}),
            &etag(&vendor),
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.body["name"], "New");
    assert_eq!(etag(&updated), "\"2\"");
    let stale = app
        .patch_if_match(
            "/api/v1/vendors/acme",
            serde_json::json!({"desc": "stale"}),
            &etag(&vendor),
        )
        .await;
    assert_eq!(stale.status, StatusCode::PRECONDITION_FAILED);

    let category = app
        .post_full("/api/v1/categories", category_payload())
        .await;
    assert_eq!(category.status, StatusCode::CREATED);
    assert_eq!(etag(&category), "\"1\"");
    let category_updated = app
        .patch_if_match(
            "/api/v1/categories/meter",
            serde_json::json!({"name": "新电表"}),
            &etag(&category),
        )
        .await;
    assert_eq!(category_updated.status, StatusCode::OK);
    assert_eq!(etag(&category_updated), "\"2\"");
    let wildcard = app
        .patch_if_match(
            "/api/v1/categories/meter",
            serde_json::json!({"desc": "wildcard"}),
            "*",
        )
        .await;
    assert_eq!(wildcard.status, StatusCode::OK);
    assert_eq!(etag(&wildcard), "\"3\"");

    let model = app
        .post_full("/api/v1/models", model_payload("acme-dtz341", "DTZ341"))
        .await;
    assert_eq!(model.status, StatusCode::CREATED);
    assert_eq!(etag(&model), "\"1\"");
    let model_updated = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341",
            serde_json::json!({"status": "deprecated"}),
            &etag(&model),
        )
        .await;
    assert_eq!(model_updated.status, StatusCode::OK);
    assert_eq!(model_updated.body["status"], "deprecated");
    assert_eq!(etag(&model_updated), "\"2\"");
    let model_stale = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341",
            serde_json::json!({"desc": "stale"}),
            &etag(&model),
        )
        .await;
    assert_eq!(model_stale.status, StatusCode::PRECONDITION_FAILED);
}

#[tokio::test]
async fn fuzzy_lists_escape_wildcards_and_normalize_separators() {
    let app = TestApp::new().await;
    create_base(&app).await;
    create_model(&app, "acme-m1", "M1", serde_json::json!({})).await;
    create_model(&app, "acme-m2", "M2", serde_json::json!({})).await;

    let (status, models) = app.get("/api/v1/models?q=%25").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(models["items"], serde_json::json!([]));

    let (status, spaced) = app.get("/api/v1/models?q=M%201").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(spaced["items"].as_array().expect("items").len(), 1);
    assert_eq!(spaced["items"][0]["model_code"], "acme-m1");

    let (status, vendors) = app.get("/api/v1/vendors?q=ac%20me").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(vendors["items"].as_array().expect("items").len(), 1);

    let (status, wildcard_vendors) = app.get("/api/v1/vendors?q=%25").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(wildcard_vendors["items"], serde_json::json!([]));

    let (status, categories) = app.get("/api/v1/categories").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(categories["items"].as_array().expect("tree").len(), 1);

    let (status, search_percent) = app.get("/api/v1/search?q=%25").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(search_percent["status"], "none");

    let (status, search_spaced) = app.get("/api/v1/search?q=M%201").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(search_spaced["status"], "unique");
    assert_eq!(search_spaced["candidates"][0]["model_code"], "acme-m1");
}

#[tokio::test]
async fn alias_conflict_returns_ambiguous_candidates() {
    let app = TestApp::new().await;
    create_base(&app).await;
    create_model(
        &app,
        "acme-m1",
        "M1",
        serde_json::json!({"aliases": ["Shared Alias"]}),
    )
    .await;
    create_model(
        &app,
        "acme-m2",
        "M2",
        serde_json::json!({"aliases": ["shared_alias"]}),
    )
    .await;

    let (status, body) = app.get("/api/v1/search?q=shared-alias").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ambiguous");
    let candidates = body["candidates"].as_array().expect("candidates");
    assert_eq!(candidates.len(), 2);
    assert!(candidates
        .iter()
        .all(|candidate| candidate["matched_on"] == "alias"));
}

#[tokio::test]
async fn category_tree_nests_children_and_excludes_orphans() {
    let app = TestApp::new().await;
    let (status, _) = app
        .post(
            "/api/v1/categories",
            serde_json::json!({"category_id": "root", "name": "根品类"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/categories",
            serde_json::json!({
                "category_id": "meter",
                "parent_id": "root",
                "name": "电表"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/categories",
            serde_json::json!({
                "category_id": "three-phase",
                "parent_id": "meter",
                "name": "三相电表"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, tree) = app.get("/api/v1/categories").await;
    assert_eq!(status, StatusCode::OK);
    let roots = tree["items"].as_array().expect("roots");
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["category_id"], "root");
    assert_eq!(roots[0]["children"][0]["category_id"], "meter");
    assert_eq!(
        roots[0]["children"][0]["children"][0]["category_id"],
        "three-phase"
    );
}

#[tokio::test]
async fn category_parent_validation_rejects_cycles_and_deep_trees() {
    let app = TestApp::new().await;
    let (status, _) = app
        .post(
            "/api/v1/categories",
            serde_json::json!({"category_id": "c1", "name": "一级"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/categories",
            serde_json::json!({
                "category_id": "c2",
                "parent_id": "c1",
                "name": "二级"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let cycle = app
        .patch_if_match(
            "/api/v1/categories/c1",
            serde_json::json!({"parent_id": "c2"}),
            "\"1\"",
        )
        .await;
    assert_eq!(cycle.status, StatusCode::BAD_REQUEST);
    assert_eq!(cycle.body["error"]["code"], "validation_failed");

    let missing = app
        .post(
            "/api/v1/categories",
            serde_json::json!({
                "category_id": "c3",
                "parent_id": "missing",
                "name": "孤儿"
            }),
        )
        .await;
    assert_eq!(missing.0, StatusCode::BAD_REQUEST);

    let mut parent = "c2".to_string();
    for index in 3..=8 {
        let category_id = format!("c{index}");
        let (status, _) = app
            .post(
                "/api/v1/categories",
                serde_json::json!({
                    "category_id": category_id,
                    "parent_id": parent,
                    "name": format!("{index}级")
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        parent = category_id;
    }
    let too_deep = app
        .post(
            "/api/v1/categories",
            serde_json::json!({
                "category_id": "c11",
                "parent_id": parent,
                "name": "十一级"
            }),
        )
        .await;
    assert_eq!(too_deep.0, StatusCode::BAD_REQUEST);
    assert_eq!(too_deep.1["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn oem_expansion_batches_across_seeds() {
    let app = TestApp::new().await;
    create_base(&app).await;
    create_model(&app, "acme-base-a", "BASE-A", serde_json::json!({})).await;
    create_model(&app, "acme-base-b", "BASE-B", serde_json::json!({})).await;
    create_model(
        &app,
        "acme-oem-a",
        "OEM-A",
        serde_json::json!({"oem_equivalents": ["acme-base-a"]}),
    )
    .await;
    create_model(
        &app,
        "acme-oem-b",
        "OEM-B",
        serde_json::json!({"oem_equivalents": ["acme-base-b"]}),
    )
    .await;
    create_model(
        &app,
        "acme-common",
        "COMMON",
        serde_json::json!({"aliases": ["common"], "oem_equivalents": ["acme-base-a"]}),
    )
    .await;
    create_model(
        &app,
        "acme-common-b",
        "COMMON-B",
        serde_json::json!({"aliases": ["common"], "oem_equivalents": ["acme-base-b"]}),
    )
    .await;

    let (status, body) = app.get("/api/v1/search?q=common").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ambiguous");
    let codes: Vec<&str> = body["candidates"]
        .as_array()
        .expect("candidates")
        .iter()
        .map(|candidate| candidate["model_code"].as_str().expect("model_code"))
        .collect();
    assert!(codes.contains(&"acme-base-a"));
    assert!(codes.contains(&"acme-base-b"));
}
