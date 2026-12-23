mod common;

use axum::http::header::ETAG;
use axum::http::StatusCode;
use common::{category_payload, model_payload, vendor_payload, TestApp};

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

    let (status, deleted) = app
        .request(
            axum::http::Method::DELETE,
            &format!("/api/v1/documents/{doc_id}"),
            None,
            Some(common::TOKEN),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "body: {deleted}");
    assert_eq!(deleted["deleted"], true);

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
                    "business_profiles": true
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
    assert_eq!(
        bundle["models"][0]["business_profiles"][0]["profile_id"],
        "billing"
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
                "rules": {"include": {"docs": true}}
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
    assert_eq!(
        bundle["models"][0]["documents"][0]["doc_id"],
        document["doc_id"]
    );
    assert_eq!(bundle["models"][0]["documents"][0]["owner_type"], "model");
}
