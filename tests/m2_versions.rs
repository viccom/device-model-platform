mod common;

use axum::http::header::ETAG;
use axum::http::StatusCode;
use common::{category_payload, model_payload, vendor_payload, TestApp};

fn content_payload() -> serde_json::Value {
    serde_json::json!({
        "params": [
            {"name": "base", "desc": "寄存器基址", "required": true, "example": "100"}
        ],
        "tags": [
            {
                "name": "ua",
                "semantic": "meter.voltage_a",
                "data_type": "f32",
                "unit": "V",
                "rw": "r",
                "addr_template": "holding:{base}:f32",
                "props": {"history": true, "deadband": 0.5},
                "desc": "A 相电压",
                "x_scale": 0.1
            },
            {
                "name": "energy_total",
                "semantic": "meter.energy_import",
                "data_type": "f64",
                "unit": "kWh",
                "rw": "r",
                "addr_template": "holding:{base}+10:u32",
                "props": {"history": true}
            }
        ],
        "comm_profiles": [
            {
                "profile_id": "mb-tcp",
                "protocol": "modbus-tcp",
                "transport": "tcp",
                "addressing": {"unit_id": "1"},
                "defaults": {"timeout_ms": "1000"},
                "capabilities": ["read", "write"]
            }
        ]
    })
}

async fn setup(app: &TestApp) {
    app.post("/api/v1/vendors", vendor_payload()).await;
    app.post("/api/v1/categories", category_payload()).await;
    let (status, _) = app
        .post("/api/v1/models", model_payload("acme-dtz341", "DTZ341"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn version_lifecycle_publish_immutable_and_retire() {
    let app = TestApp::new().await;
    setup(&app).await;

    let created = app
        .post_full(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"label": "2024 年款", "content": content_payload()}),
        )
        .await;
    assert_eq!(
        created.status,
        StatusCode::CREATED,
        "body: {}",
        created.body
    );
    assert_eq!(created.body["revision"], 1);
    assert_eq!(created.body["status"], "draft");
    assert_eq!(created.headers.get(ETAG).expect("etag"), "\"1\"");

    let (status, list) = app.get("/api/v1/models/acme-dtz341/versions").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["items"].as_array().expect("items").len(), 1);

    let updated = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341/versions/1",
            serde_json::json!({"label": "2025 年款"}),
            "\"1\"",
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.body["label"], "2025 年款");
    assert_eq!(updated.body["edit_version"], 2);
    assert_eq!(updated.headers.get(ETAG).expect("etag"), "\"2\"");

    let (status, published) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(published["status"], "published");
    let hash = published["content_hash"]
        .as_str()
        .expect("hash")
        .to_string();
    assert!(hash.starts_with("sha256:"));

    let immutable = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341/versions/1",
            serde_json::json!({"label": "blocked"}),
            "\"2\"",
        )
        .await;
    assert_eq!(immutable.status, StatusCode::CONFLICT);
    assert_eq!(immutable.body["error"]["code"], "immutable");

    let (status, retired) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/retire",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retired["status"], "retired");

    let (status, search_after_retire) = app.get("/api/v1/search?q=acme-dtz341").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        search_after_retire["candidates"][0]["latest_published_revision"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn publish_rejects_invalid_content_and_supports_from_revision() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({
                "content": {
                    "params": [],
                    "tags": [{
                        "name": "ua",
                        "data_type": "f32",
                        "addr_template": "holding:{base}:f32"
                    }]
                }
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, rejected) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected["error"]["code"], "validation_failed");

    let body = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341/versions/1",
            serde_json::json!({"content": content_payload()}),
            "\"1\"",
        )
        .await;
    assert_eq!(body.status, StatusCode::OK, "body: {}", body.body);
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, copied) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"label": "copy", "from_revision": 1}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {copied}");
    assert_eq!(copied["revision"], 2);
    assert_eq!(copied["content"]["tags"][0]["name"], "ua");
}

#[tokio::test]
async fn publish_validates_literal_modbus_and_opcua_addresses() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({
                "content": {
                    "params": [],
                    "tags": [{
                        "name": "ua",
                        "data_type": "f32",
                        "addr_template": "holding:65535:f64"
                    }],
                    "comm_profiles": [{
                        "profile_id": "mb-tcp",
                        "protocol": "modbus-tcp",
                        "transport": "tcp"
                    }]
                }
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, rejected) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected["error"]["code"], "validation_failed");

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({
                "content": {
                    "params": [],
                    "tags": [{
                        "name": "bad_ua",
                        "data_type": "f32",
                        "addr_template": "ns=x;s=Points/ua"
                    }],
                    "comm_profiles": [{
                        "profile_id": "ua",
                        "protocol": "opcua",
                        "transport": "tcp"
                    }]
                }
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, rejected) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/2/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn projection_bundle_is_deterministic_golden() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, body) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"label": "2024 年款", "content": content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");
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
            serde_json::json!({
                "name": "rs-iot-edge",
                "version": 3,
                "output_schema": 1,
                "rules": {"include": {}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/rs-iot-edge/3/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=rs-iot-edge@3&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bundle["schema"], 1);
    assert_eq!(bundle["projection"], "rs-iot-edge@3");
    assert_eq!(bundle["models"][0]["model_id"], "acme-dtz341@1");
    assert_eq!(bundle["models"][0]["vendor"], "ACME");
    assert_eq!(bundle["models"][0]["model_no"], "DTZ341");
    assert_eq!(bundle["models"][0]["category"], "电表");
    assert_eq!(bundle["models"][0]["params"], serde_json::json!(["base"]));
    assert_eq!(bundle["models"][0]["tags"][0]["addr"], "holding:{base}:f32");
    assert_eq!(bundle["models"][0]["tags"][0]["x_scale"], 0.1);
    assert_eq!(
        bundle["models"][0]["provenance"]["source_id"],
        "acme-dtz341"
    );
    assert_eq!(bundle["models"][0]["provenance"]["source_revision"], 1);
    assert_eq!(
        bundle["models"][0]["provenance"]["projection"],
        "rs-iot-edge@3"
    );

    let mut without_time = bundle.clone();
    without_time
        .as_object_mut()
        .expect("envelope")
        .remove("generated_at");
    without_time["models"][0]
        .as_object_mut()
        .expect("model")
        .remove("provenance");
    let hash = device_model_platform::projection::content_hash(&without_time["models"][0]);
    assert_eq!(bundle["models"][0]["provenance"]["content_hash"], hash);
}

#[tokio::test]
async fn projection_rules_filter_tags_extensions_and_comm_profiles() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content_payload()}),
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
            serde_json::json!({
                "name": "edge-lite",
                "version": 1,
                "output_schema": 1,
                "rules": {
                    "include": {
                        "tags": ["ua"],
                        "tag_fields": ["name", "data_type", "addr_template"],
                        "extensions": [],
                        "comm_profiles": []
                    }
                }
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-lite/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=edge-lite@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::OK);
    let tags = bundle["models"][0]["tags"].as_array().expect("tags");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0]["name"], "ua");
    assert!(tags[0].get("x_scale").is_none());
    assert!(tags[0].get("unit").is_none());
    assert_eq!(bundle["models"][0]["comm_profiles"], serde_json::json!([]));
}

#[tokio::test]
async fn bundle_respects_retired_versions_and_model_filters() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content_payload()}),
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
            serde_json::json!({
                "name": "rs-iot-edge",
                "version": 1,
                "output_schema": 1
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post(
            "/api/v1/projections/rs-iot-edge/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/retire",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=rs-iot-edge@1")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bundle["models"], serde_json::json!([]));

    let (status, explicit_retired) = app
        .get("/api/v1/sync/bundle?projection=rs-iot-edge@1&models=acme-dtz341@1&include_retired=true")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(explicit_retired["models"][0]["model_id"], "acme-dtz341@1");

    let (status, rejected) = app
        .get("/api/v1/sync/bundle?projection=rs-iot-edge@1&models=acme-dtz341@1")
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(rejected["error"]["code"], "immutable");
}

#[tokio::test]
async fn published_version_snapshot_is_not_changed_by_parallel_draft() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content_payload()}),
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

    let mut next = content_payload();
    next["tags"][0]["unit"] = serde_json::json!("kV");
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": next}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, list) = app.get("/api/v1/models/acme-dtz341/versions").await;
    assert_eq!(status, StatusCode::OK);
    let versions = list["items"].as_array().expect("versions");
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0]["status"], "published");
    assert_eq!(versions[1]["status"], "draft");
    assert_eq!(versions[0]["content"]["tags"][0]["unit"], "V");
    assert_eq!(versions[1]["content"]["tags"][0]["unit"], "kV");
}
