mod common;

use axum::http::header::ETAG;
use axum::http::StatusCode;
use common::{category_payload, model_payload, vendor_payload, TestApp};
use device_model_platform::store::Db;

const SHA256: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn setup(app: &TestApp) {
    app.post("/api/v1/vendors", vendor_payload()).await;
    app.post("/api/v1/categories", category_payload()).await;
    let (status, body) = app
        .post("/api/v1/models", model_payload("acme-dtz341", "DTZ341"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");
}

fn business_profile_payload() -> serde_json::Value {
    serde_json::json!({
        "profile_id": "billing",
        "name": "计费子集",
        "select": ["semantic:meter.energy_import", "tag:ua"],
        "extend": [{
            "name": "tariff",
            "data_type": "string",
            "desc": "费率编号"
        }],
        "desc": "计费应用只关心电能与费率"
    })
}

fn version_content_payload() -> serde_json::Value {
    serde_json::json!({
        "params": [{"name": "base", "required": true, "example": "100"}],
        "tags": [
            {
                "name": "ua",
                "semantic": "meter.voltage_a",
                "data_type": "f32",
                "unit": "V",
                "addr_template": "holding:{base}:f32"
            },
            {
                "name": "energy_total",
                "semantic": "meter.energy_import",
                "data_type": "f64",
                "unit": "kWh",
                "addr_template": "holding:{base}+10:u32"
            }
        ],
        "comm_profiles": []
    })
}

#[tokio::test]
async fn business_profile_lifecycle_is_draft_then_immutable() {
    let app = TestApp::new().await;
    setup(&app).await;

    let created = app
        .post_full(
            "/api/v1/models/acme-dtz341/business-profiles",
            business_profile_payload(),
        )
        .await;
    assert_eq!(
        created.status,
        StatusCode::CREATED,
        "body: {}",
        created.body
    );
    assert_eq!(created.body["profile_id"], "billing");
    assert_eq!(created.body["status"], "draft");
    assert_eq!(created.body["select"][0], "semantic:meter.energy_import");
    assert_eq!(created.body["extend"][0]["name"], "tariff");
    assert_eq!(created.headers.get(ETAG).expect("etag"), "\"1\"");

    let (status, listed) = app
        .get("/api/v1/models/acme-dtz341/business-profiles")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["items"].as_array().expect("items").len(), 1);

    let updated = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341/business-profiles/billing",
            serde_json::json!({"name": "计费业务子集"}),
            "\"1\"",
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK, "body: {}", updated.body);
    assert_eq!(updated.body["name"], "计费业务子集");
    assert_eq!(updated.headers.get(ETAG).expect("etag"), "\"2\"");

    let (status, published) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles/billing/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "body: {published}");
    assert_eq!(published["status"], "published");

    let immutable = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341/business-profiles/billing",
            serde_json::json!({"name": "blocked"}),
            "\"2\"",
        )
        .await;
    assert_eq!(immutable.status, StatusCode::CONFLICT);
    assert_eq!(immutable.body["error"]["code"], "immutable");
}

#[tokio::test]
async fn business_profile_rejects_invalid_selectors_and_extensions() {
    let app = TestApp::new().await;
    setup(&app).await;

    let wildcard_mix = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({
                "profile_id": "bad-wildcard",
                "name": "bad",
                "select": ["*", "tag:ua"]
            }),
        )
        .await;
    assert_eq!(wildcard_mix.0, StatusCode::BAD_REQUEST);
    assert_eq!(wildcard_mix.1["error"]["code"], "validation_failed");

    let duplicate_field = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({
                "profile_id": "bad-field",
                "name": "bad",
                "extend": [
                    {"name": "tariff", "data_type": "string"},
                    {"name": "tariff", "data_type": "string"}
                ]
            }),
        )
        .await;
    assert_eq!(duplicate_field.0, StatusCode::BAD_REQUEST);
    assert_eq!(duplicate_field.1["error"]["code"], "validation_failed");

    let missing_model = app
        .post(
            "/api/v1/models/missing-model/business-profiles",
            business_profile_payload(),
        )
        .await;
    assert_eq!(missing_model.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn documents_register_update_list_and_delete() {
    let app = TestApp::new().await;
    setup(&app).await;

    let created = app
        .post_full(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "DTZ341 用户手册",
                "version": "1.2",
                "lang": "zh-CN",
                "uri": "https://example.com/dtz341-manual.pdf",
                "checksum": SHA256,
                "notes": "外链资料"
            }),
        )
        .await;
    assert_eq!(
        created.status,
        StatusCode::CREATED,
        "body: {}",
        created.body
    );
    let doc_id = created.body["doc_id"].as_str().expect("doc id").to_string();
    assert!(doc_id.starts_with("doc-"), "doc_id: {doc_id}");
    assert_eq!(created.body["owner_type"], "model");
    assert_eq!(created.headers.get(ETAG).expect("etag"), "\"1\"");

    let (status, listed) = app
        .get("/api/v1/documents?owner_type=model&owner_id=acme-dtz341")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["items"].as_array().expect("items").len(), 1);
    assert_eq!(listed["items"][0]["doc_id"], doc_id);

    let updated = app
        .patch_if_match(
            &format!("/api/v1/documents/{doc_id}"),
            serde_json::json!({"title": "DTZ341 用户手册（修订）"}),
            "\"1\"",
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK, "body: {}", updated.body);
    assert_eq!(updated.body["title"], "DTZ341 用户手册（修订）");
    assert_eq!(updated.headers.get(ETAG).expect("etag"), "\"2\"");

    let deleted = app
        .request_full(
            axum::http::Method::DELETE,
            &format!("/api/v1/documents/{doc_id}"),
            None,
            Some(common::TOKEN),
            Some("\"2\""),
        )
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "body: {}", deleted.body);
    assert_eq!(deleted.body["deleted"], true);

    let (status, _) = app.get(&format!("/api/v1/documents/{doc_id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn documents_reject_bad_uri_checksum_and_owner() {
    let app = TestApp::new().await;
    setup(&app).await;

    let bad_uri = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "bad",
                "uri": "file:///tmp/manual.pdf"
            }),
        )
        .await;
    assert_eq!(bad_uri.0, StatusCode::BAD_REQUEST);
    assert_eq!(bad_uri.1["error"]["code"], "validation_failed");

    let bad_checksum = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "bad",
                "uri": "https://example.com/manual.pdf",
                "checksum": "md5:1234"
            }),
        )
        .await;
    assert_eq!(bad_checksum.0, StatusCode::BAD_REQUEST);
    assert_eq!(bad_checksum.1["error"]["code"], "validation_failed");

    let missing_owner = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "missing-model",
                "doc_type": "manual",
                "title": "bad",
                "uri": "https://example.com/manual.pdf"
            }),
        )
        .await;
    assert_eq!(missing_owner.0, StatusCode::BAD_REQUEST);
    assert_eq!(missing_owner.1["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn bundle_applies_business_profile_selector_and_extensions() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, version) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {version}");
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let mut profile_payload = business_profile_payload();
    profile_payload["select"] = serde_json::json!(["tag:ua"]);
    let (status, profile) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            profile_payload,
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {profile}");
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles/billing/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, projection) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-billing",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {
                    "business_profile": "billing",
                    "embed_business_profiles": true
                }}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {projection}");
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-billing/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=edge-billing@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::OK, "body: {bundle}");
    let tags = bundle["models"][0]["tags"].as_array().expect("tags");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0]["name"], "ua");
    assert_eq!(bundle["models"][0]["business_fields"][0]["name"], "tariff");
    assert!(bundle["models"][0].get("business_profiles").is_none());
    assert_eq!(
        bundle["attachments"]["acme-dtz341@1"]["business_profiles"][0]["profile_id"],
        "billing"
    );
    assert!(
        bundle["attachments"]["acme-dtz341@1"]["business_profiles"][0]
            .get("edit_version")
            .is_none()
    );
}

#[tokio::test]
async fn bundle_rejects_missing_profile_selector_match() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({
                "profile_id": "broken",
                "name": "broken",
                "select": ["tag:not-present"]
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles/broken/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-broken",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"business_profile": "broken"}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-broken/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, rejected) = app
        .get("/api/v1/sync/bundle?projection=edge-broken@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn bundle_includes_documents_only_when_projection_requests_them() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, document) = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "手册",
                "uri": "https://example.com/manual.pdf"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {document}");

    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-docs",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"embed_documents": true}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-docs/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=edge-docs@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::OK, "body: {bundle}");
    assert!(bundle["models"][0].get("documents").is_none());
    assert_eq!(
        bundle["attachments"]["acme-dtz341@1"]["documents"][0]["doc_id"],
        document["doc_id"]
    );
    assert_eq!(
        bundle["attachments"]["acme-dtz341@1"]["documents"][0]["owner_type"],
        "model"
    );
}

#[tokio::test]
async fn bundle_model_hash_ignores_document_edits() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, document) = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "v1",
                "uri": "https://example.com/m.pdf"
            }),
        )
        .await;
    let doc_id = document["doc_id"].as_str().expect("doc id").to_string();
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-docs",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"embed_documents": true}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-docs/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let url = "/api/v1/sync/bundle?projection=edge-docs@1&models=acme-dtz341@1";
    let (status, first) = app.get(url).await;
    assert_eq!(status, StatusCode::OK);
    let edited = app
        .request_full(
            axum::http::Method::PATCH,
            &format!("/api/v1/documents/{doc_id}"),
            Some(serde_json::json!({"title": "v2"})),
            Some(common::TOKEN),
            Some("\"1\""),
        )
        .await;
    assert_eq!(edited.status, StatusCode::OK, "body: {}", edited.body);
    let (status, second) = app.get(url).await;
    assert_eq!(status, StatusCode::OK);

    let hash_before = first["models"][0]["provenance"]["content_hash"].clone();
    let hash_after = second["models"][0]["provenance"]["content_hash"].clone();
    assert_eq!(hash_before, hash_after, "model hash must be immutable");
    assert_eq!(
        second["attachments"]["acme-dtz341@1"]["documents"][0]["title"],
        "v2"
    );
}

#[tokio::test]
async fn business_profile_prunes_params_to_selected_tags() {
    let app = TestApp::new().await;
    setup(&app).await;
    let mut content = version_content_payload();
    content["params"] = serde_json::json!([
        {"name": "base", "required": true, "example": "100"},
        {"name": "unused", "required": false}
    ]);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({
                "profile_id": "only-ua",
                "name": "only ua",
                "select": ["tag:ua"]
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles/only-ua/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-prune",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"business_profile": "only-ua"}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-prune/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=edge-prune@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::OK, "body: {bundle}");
    assert_eq!(bundle["models"][0]["params"], serde_json::json!(["base"]));
    assert_eq!(
        bundle["models"][0]["tags"].as_array().expect("tags").len(),
        1
    );
}

#[tokio::test]
async fn full_catalog_bundle_reports_all_models_missing_profile() {
    let app = TestApp::new().await;
    setup(&app).await;
    let mut second_model = model_payload("acme-dtz342", "DTZ342");
    second_model["identifiers"] = serde_json::json!([]);
    let (status, _) = app.post("/api/v1/models", second_model).await;
    assert_eq!(status, StatusCode::CREATED);
    for code in ["acme-dtz341", "acme-dtz342"] {
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/versions"),
                serde_json::json!({"content": version_content_payload()}),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/versions/1/publish"),
                serde_json::json!({}),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-missing",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"business_profile": "billing"}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-missing/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, rejected) = app
        .get("/api/v1/sync/bundle?projection=edge-missing@1")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    let message = rejected["error"]["message"].as_str().expect("message");
    assert!(message.contains("acme-dtz341"), "message: {message}");
    assert!(message.contains("acme-dtz342"), "message: {message}");
}

#[tokio::test]
async fn business_field_conflicting_with_base_tag_is_rejected_at_compile() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({
                "profile_id": "conflict",
                "name": "conflict",
                "select": ["tag:ua"],
                "extend": [{"name": "ua", "data_type": "string"}]
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles/conflict/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-conflict",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"business_profile": "conflict"}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-conflict/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, rejected) = app
        .get("/api/v1/sync/bundle?projection=edge-conflict@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");
    assert_eq!(
        rejected["error"]["details"][0]["path"],
        "business_profile.extend"
    );
}

#[tokio::test]
async fn draft_business_profile_can_be_deleted_but_published_cannot() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({"profile_id": "tmp", "name": "tmp"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let no_etag = app
        .request(
            axum::http::Method::DELETE,
            "/api/v1/models/acme-dtz341/business-profiles/tmp",
            None,
            Some(common::TOKEN),
        )
        .await;
    assert_eq!(no_etag.0, StatusCode::PRECONDITION_FAILED);

    let deleted = app
        .request_full(
            axum::http::Method::DELETE,
            "/api/v1/models/acme-dtz341/business-profiles/tmp",
            None,
            Some(common::TOKEN),
            Some("\"1\""),
        )
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "body: {}", deleted.body);
    assert_eq!(deleted.body["deleted"], true);
    let (status, _) = app
        .get("/api/v1/models/acme-dtz341/business-profiles/tmp")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            business_profile_payload(),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles/billing/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let immutable = app
        .request_full(
            axum::http::Method::DELETE,
            "/api/v1/models/acme-dtz341/business-profiles/billing",
            None,
            Some(common::TOKEN),
            Some("\"1\""),
        )
        .await;
    assert_eq!(immutable.status, StatusCode::CONFLICT);
    assert_eq!(immutable.body["error"]["code"], "immutable");
}

#[tokio::test]
async fn document_delete_requires_matching_if_match() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, document) = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "手册",
                "uri": "https://example.com/manual.pdf"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {document}");
    let doc_id = document["doc_id"].as_str().expect("doc id");
    let url = format!("/api/v1/documents/{doc_id}");

    let no_etag = app
        .request(axum::http::Method::DELETE, &url, None, Some(common::TOKEN))
        .await;
    assert_eq!(no_etag.0, StatusCode::PRECONDITION_FAILED);
    let stale = app
        .request_full(
            axum::http::Method::DELETE,
            &url,
            None,
            Some(common::TOKEN),
            Some("\"9\""),
        )
        .await;
    assert_eq!(stale.status, StatusCode::PRECONDITION_FAILED);
    let deleted = app
        .request_full(
            axum::http::Method::DELETE,
            &url,
            None,
            Some(common::TOKEN),
            Some("\"1\""),
        )
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "body: {}", deleted.body);
    let (status, _) = app.get(&url).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn documents_reject_unsafe_doc_id_and_uri_without_host() {
    let app = TestApp::new().await;
    setup(&app).await;

    let slash = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "doc_id": "a/b",
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "bad",
                "uri": "https://example.com/m.pdf"
            }),
        )
        .await;
    assert_eq!(slash.0, StatusCode::BAD_REQUEST, "body: {}", slash.1);
    assert_eq!(slash.1["error"]["code"], "validation_failed");

    let empty_host = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "bad",
                "uri": "https://"
            }),
        )
        .await;
    assert_eq!(
        empty_host.0,
        StatusCode::BAD_REQUEST,
        "body: {}",
        empty_host.1
    );

    let userinfo = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "bad",
                "uri": "https://user:pass@example.com/m.pdf"
            }),
        )
        .await;
    assert_eq!(userinfo.0, StatusCode::BAD_REQUEST, "body: {}", userinfo.1);
}

#[tokio::test]
async fn projection_rules_reject_unknown_keys() {
    let app = TestApp::new().await;
    let (status, rejected) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-typo",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"embed_documentsz": true}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn projection_rules_reject_unknown_top_level_fields() {
    let app = TestApp::new().await;
    let (status, rejected) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-mixed",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"tags": "all"}, "bogus": 1}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn put_is_not_allowed_for_partial_resources() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, document) = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "model",
                "owner_id": "acme-dtz341",
                "doc_type": "manual",
                "title": "手册",
                "uri": "https://example.com/manual.pdf"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let doc_id = document["doc_id"].as_str().expect("doc id");
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/business-profiles",
            serde_json::json!({"profile_id": "tmp", "name": "tmp"}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    for url in [
        "/api/v1/models/acme-dtz341/versions/1".to_string(),
        format!("/api/v1/documents/{doc_id}"),
        "/api/v1/models/acme-dtz341/business-profiles/tmp".to_string(),
    ] {
        let (status, _) = app
            .request(
                axum::http::Method::PUT,
                &url,
                Some(serde_json::json!({})),
                Some(common::TOKEN),
            )
            .await;
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "url: {url}");
    }
}

#[tokio::test]
async fn explicit_models_conflicting_with_filters_are_rejected() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({"name": "edge-filter", "version": 1, "output_schema": 1}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-filter/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, rejected) = app
        .get("/api/v1/sync/bundle?projection=edge-filter@1&models=acme-dtz341@1&vendor=other")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn doc_refs_are_rejected_as_deprecated() {
    let app = TestApp::new().await;
    app.post("/api/v1/vendors", vendor_payload()).await;
    app.post("/api/v1/categories", category_payload()).await;
    let mut payload = model_payload("acme-dtz341", "DTZ341");
    payload["doc_refs"] = serde_json::json!(["doc-1"]);
    let (status, rejected) = app.post("/api/v1/models", payload).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    let message = rejected["error"]["message"].as_str().expect("message");
    assert!(message.contains("deprecated"), "message: {message}");
}

#[tokio::test]
async fn version_document_owner_requires_canonical_revision() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, rejected) = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "version",
                "owner_id": "acme-dtz341@01",
                "doc_type": "manual",
                "title": "non-canonical",
                "uri": "https://example.com/manual.pdf"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");

    let (status, accepted) = app
        .post(
            "/api/v1/documents",
            serde_json::json!({
                "owner_type": "version",
                "owner_id": "acme-dtz341@1",
                "doc_type": "manual",
                "title": "canonical",
                "uri": "https://example.com/manual.pdf"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {accepted}");
}

#[tokio::test]
async fn sqlite_schema_has_tag_index_fk_and_check_constraints() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let Db::Sqlite(pool) = &app.db else {
        panic!("sqlite test db");
    };

    let foreign_keys: Vec<(String,)> =
        sqlx::query_as("SELECT \"table\" FROM pragma_foreign_key_list('tag_index')")
            .fetch_all(pool)
            .await
            .expect("foreign keys");
    assert!(
        foreign_keys
            .iter()
            .any(|(table,)| table == "model_versions"),
        "tag_index must reference model_versions"
    );

    let invalid_owner = sqlx::query(
        "INSERT INTO documents (doc_id, owner_type, owner_id, doc_type, title, uri, created_at, updated_at) VALUES ('x', 'bogus', 'm', 'manual', 't', 'https://e.com/x', 1, 1)",
    )
    .execute(pool)
    .await;
    assert!(invalid_owner.is_err(), "owner_type must be CHECKed");

    let invalid_doc_type = sqlx::query(
        "INSERT INTO documents (doc_id, owner_type, owner_id, doc_type, title, uri, created_at, updated_at) VALUES ('x', 'model', 'm', 'bogus', 't', 'https://e.com/x', 1, 1)",
    )
    .execute(pool)
    .await;
    assert!(invalid_doc_type.is_err(), "doc_type must be CHECKed");

    let invalid_profile_status = sqlx::query(
        "INSERT INTO business_profiles (model_code, profile_id, name, status, created_at, updated_at) VALUES ('acme-dtz341', 'x', 'x', 'bogus', 1, 1)",
    )
    .execute(pool)
    .await;
    assert!(
        invalid_profile_status.is_err(),
        "profile status must be CHECKed"
    );

    let invalid_version_status = sqlx::query(
        "INSERT INTO model_versions (model_code, revision, status, content_json, created_at, updated_at) VALUES ('acme-dtz341', 99, 'bogus', '{}', 1, 1)",
    )
    .execute(pool)
    .await;
    assert!(
        invalid_version_status.is_err(),
        "version status must be CHECKed"
    );

    let invalid_projection_status = sqlx::query(
        "INSERT INTO projections (name, version, output_schema, rules_json, status, created_at, updated_at) VALUES ('x', 1, 1, '{}', 'bogus', 1, 1)",
    )
    .execute(pool)
    .await;
    assert!(
        invalid_projection_status.is_err(),
        "projection status must be CHECKed"
    );

    let indexed: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tag_index")
        .fetch_one(pool)
        .await
        .expect("tag count");
    assert_eq!(indexed, 2);
    sqlx::query("DELETE FROM model_versions WHERE model_code = 'acme-dtz341' AND revision = 1")
        .execute(pool)
        .await
        .expect("delete version");
    let indexed: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tag_index")
        .fetch_one(pool)
        .await
        .expect("tag count");
    assert_eq!(indexed, 0, "tag_index must cascade on version delete");
}

#[tokio::test]
async fn corrupted_published_content_fails_closed() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": version_content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let Db::Sqlite(pool) = &app.db else {
        panic!("sqlite test db");
    };
    sqlx::query(
        "UPDATE model_versions SET content_json = '{}' WHERE model_code = 'acme-dtz341' AND revision = 1",
    )
    .execute(pool)
    .await
    .expect("corrupt content");

    let (status, rejected) = app.get("/api/v1/models/acme-dtz341/versions/1").await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "body: {rejected}"
    );
    assert_eq!(rejected["error"]["code"], "internal");
}

#[tokio::test]
async fn corrupted_published_projection_fails_closed() {
    let app = TestApp::new().await;
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({"name": "edge-live", "version": 1, "output_schema": 1}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-live/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let Db::Sqlite(pool) = &app.db else {
        panic!("sqlite test db");
    };
    sqlx::query(
        "UPDATE projections SET rules_json = '{\"include\":{\"tags\":[]}}' WHERE name = 'edge-live' AND version = 1",
    )
    .execute(pool)
    .await
    .expect("corrupt rules");

    let (status, rejected) = app.get("/api/v1/projections/edge-live/1").await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "body: {rejected}"
    );
    assert_eq!(rejected["error"]["code"], "internal");
}

#[tokio::test]
async fn batched_attachments_are_scoped_per_model_and_deterministic() {
    let app = TestApp::new().await;
    setup(&app).await;
    let mut second_model = model_payload("acme-dtz342", "DTZ342");
    second_model["identifiers"] = serde_json::json!([]);
    let (status, _) = app.post("/api/v1/models", second_model).await;
    assert_eq!(status, StatusCode::CREATED);

    for (code, profile_id) in [("acme-dtz341", "billing"), ("acme-dtz342", "metering")] {
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/versions"),
                serde_json::json!({"content": version_content_payload()}),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/versions/1/publish"),
                serde_json::json!({}),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/business-profiles"),
                serde_json::json!({
                    "profile_id": profile_id,
                    "name": profile_id,
                    "select": ["*"]
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/business-profiles/{profile_id}/publish"),
                serde_json::json!({}),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = app
            .post(
                "/api/v1/documents",
                serde_json::json!({
                    "owner_type": "model",
                    "owner_id": code,
                    "doc_type": "manual",
                    "title": code,
                    "uri": "https://example.com/manual.pdf"
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-all",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {
                    "embed_business_profiles": true,
                    "embed_documents": true
                }}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-all/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let url = "/api/v1/sync/bundle?projection=edge-all@1&models=acme-dtz341@1,acme-dtz342@1";
    let (status, first) = app.get(url).await;
    assert_eq!(status, StatusCode::OK);
    let (status, second) = app.get(url).await;
    assert_eq!(status, StatusCode::OK);

    let strip_volatile = |mut value: serde_json::Value| {
        value
            .as_object_mut()
            .expect("envelope")
            .remove("generated_at");
        for model in value["models"].as_array_mut().expect("models") {
            model["provenance"]
                .as_object_mut()
                .expect("provenance")
                .remove("synced_at");
        }
        value
    };
    assert_eq!(
        strip_volatile(first.clone()),
        strip_volatile(second.clone()),
        "attachments must be deterministic"
    );
    assert_eq!(
        first["attachments"]["acme-dtz341@1"]["business_profiles"][0]["profile_id"],
        "billing"
    );
    assert_eq!(
        first["attachments"]["acme-dtz342@1"]["business_profiles"][0]["profile_id"],
        "metering"
    );
    assert_eq!(
        first["attachments"]["acme-dtz341@1"]["documents"][0]["title"],
        "acme-dtz341"
    );
    assert_eq!(
        first["attachments"]["acme-dtz342@1"]["documents"][0]["title"],
        "acme-dtz342"
    );
}
