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
async fn publish_rejects_non_numeric_namespaced_opcua_nodeid() {
    let app = TestApp::new().await;
    setup(&app).await;

    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({
                "content": {
                    "params": [],
                    "tags": [{
                        "name": "bad",
                        "data_type": "u32",
                        "addr_template": "ns=2;i=abc"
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
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");
}

#[tokio::test]
async fn publish_rejects_address_family_without_matching_profile() {
    let app = TestApp::new().await;
    setup(&app).await;

    let cases = [
        (
            "holding:100:f32",
            serde_json::json!({"profile_id": "ua", "protocol": "opcua", "transport": "tcp"}),
            1,
        ),
        (
            "ns=2;s=Points/ua",
            serde_json::json!({"profile_id": "mb", "protocol": "modbus-tcp", "transport": "tcp"}),
            2,
        ),
    ];
    for (addr_template, profile, revision) in cases {
        let (status, _) = app
            .post(
                "/api/v1/models/acme-dtz341/versions",
                serde_json::json!({
                    "content": {
                        "params": [],
                        "tags": [{"name": "t", "data_type": "f32", "addr_template": addr_template}],
                        "comm_profiles": [profile]
                    }
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, rejected) = app
            .post(
                &format!("/api/v1/models/acme-dtz341/versions/{revision}/publish"),
                serde_json::json!({}),
            )
            .await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "address {addr_template:?} must require its protocol profile: {rejected}"
        );
        assert_eq!(rejected["error"]["code"], "validation_failed");
    }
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
    let (status, published) = app
        .post(
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let version_hash = published["content_hash"]
        .as_str()
        .expect("version content_hash")
        .to_string();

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

    let url = "/api/v1/sync/bundle?projection=rs-iot-edge@3&models=acme-dtz341@1";
    let (status, first) = app.get(url).await;
    assert_eq!(status, StatusCode::OK);
    let (status, second) = app.get(url).await;
    assert_eq!(status, StatusCode::OK);
    let bundle = &first;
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
    assert_eq!(
        bundle["models"][0]["provenance"]["source_url"],
        "https://platform.example/api/v1/models/acme-dtz341"
    );

    let strip_volatile = |mut value: serde_json::Value| {
        value
            .as_object_mut()
            .expect("envelope")
            .remove("generated_at");
        for model in value["models"].as_array_mut().expect("models") {
            let provenance = model["provenance"].as_object_mut().expect("provenance");
            provenance.remove("synced_at");
        }
        value
    };
    assert_eq!(
        strip_volatile(first.clone()),
        strip_volatile(second.clone()),
        "bundle must be byte-stable across calls"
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
    assert_eq!(
        hash, "sha256:c66e8c0315c8a6360cef0bf7f1041c6980722a395d72e7dcc7a769418a2758db",
        "golden hash changed; update intentionally with a contract review"
    );
    assert_ne!(
        hash, version_hash,
        "version content_hash (VersionContent snapshot) and provenance content_hash \
         (projection output) are different lineage and must never collide"
    );
}

#[tokio::test]
async fn concurrent_publish_has_exactly_one_winner() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let url = "/api/v1/models/acme-dtz341/versions/1/publish";
    let (first, second) = tokio::join!(
        app.post(url, serde_json::json!({})),
        app.post(url, serde_json::json!({}))
    );
    let statuses = [first.0, second.0];
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::OK)
            .count(),
        1,
        "exactly one publish must win: {statuses:?}"
    );
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::CONFLICT)
            .count(),
        1,
        "the loser must get 409: {statuses:?}"
    );
    let (status, version) = app.get("/api/v1/models/acme-dtz341/versions/1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(version["status"], "published");
    assert!(version["content_hash"]
        .as_str()
        .is_some_and(|hash| hash.starts_with("sha256:")));
}

#[tokio::test]
async fn draft_version_can_be_deleted_and_revision_is_reused() {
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
    let (status, second) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {second}");
    assert_eq!(second["revision"], 2);

    let deleted = app
        .request_full(
            axum::http::Method::DELETE,
            "/api/v1/models/acme-dtz341/versions/2",
            None,
            Some(common::TOKEN),
            Some("\"1\""),
        )
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "body: {}", deleted.body);
    assert_eq!(deleted.body["deleted"], true);
    let (status, _) = app.get("/api/v1/models/acme-dtz341/versions/2").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, recreated) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"content": content_payload()}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {recreated}");
    assert_eq!(
        recreated["revision"], 2,
        "an unpublished revision number may be reused after draft deletion"
    );
}

#[tokio::test]
async fn published_version_cannot_be_deleted() {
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

    let rejected = app
        .request_full(
            axum::http::Method::DELETE,
            "/api/v1/models/acme-dtz341/versions/1",
            None,
            Some(common::TOKEN),
            Some("\"2\""),
        )
        .await;
    assert_eq!(
        rejected.status,
        StatusCode::CONFLICT,
        "body: {}",
        rejected.body
    );
    assert_eq!(rejected.body["error"]["code"], "immutable");
    let (status, _) = app.get("/api/v1/models/acme-dtz341/versions/1").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn projection_draft_supports_get_patch_delete() {
    let app = TestApp::new().await;
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-draft",
                "version": 1,
                "output_schema": 1,
                "rules": {"include": {"tags": "all"}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let fetched = app.get_full("/api/v1/projections/edge-draft/1").await;
    assert_eq!(fetched.status, StatusCode::OK, "body: {}", fetched.body);
    assert_eq!(fetched.headers.get(ETAG).expect("etag"), "\"1\"");
    assert_eq!(fetched.body["rules"]["include"]["tags"], "all");

    let patched = app
        .patch_if_match(
            "/api/v1/projections/edge-draft/1",
            serde_json::json!({"rules": {"include": {"tags": ["ua"]}}}),
            "\"1\"",
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK, "body: {}", patched.body);
    assert_eq!(
        patched.body["rules"]["include"]["tags"],
        serde_json::json!(["ua"])
    );
    assert_eq!(patched.headers.get(ETAG).expect("etag"), "\"2\"");

    let deleted = app
        .request_full(
            axum::http::Method::DELETE,
            "/api/v1/projections/edge-draft/1",
            None,
            Some(common::TOKEN),
            Some("\"2\""),
        )
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "body: {}", deleted.body);
    let (status, _) = app.get("/api/v1/projections/edge-draft/1").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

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
    let immutable = app
        .request_full(
            axum::http::Method::DELETE,
            "/api/v1/projections/edge-live/1",
            None,
            Some(common::TOKEN),
            Some("\"1\""),
        )
        .await;
    assert_eq!(immutable.status, StatusCode::CONFLICT);
    assert_eq!(immutable.body["error"]["code"], "immutable");
}

#[tokio::test]
async fn publish_rejects_bare_opcua_nodeid_without_type_prefix() {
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
                        "addr_template": "Points/ua"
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
            "/api/v1/models/acme-dtz341/versions/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {rejected}");
    assert_eq!(rejected["error"]["code"], "validation_failed");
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
async fn bundle_keeps_deprecated_models_by_default() {
    let app = TestApp::new().await;
    setup(&app).await;
    let mut second = common::model_payload("acme-dtz342", "DTZ342");
    second["identifiers"] = serde_json::json!([]);
    let (status, body) = app.post("/api/v1/models", second).await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    for code in ["acme-dtz341", "acme-dtz342"] {
        let (status, _) = app
            .post(
                &format!("/api/v1/models/{code}/versions"),
                serde_json::json!({"content": content_payload()}),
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
            serde_json::json!({"name": "rs-iot-edge", "version": 1, "output_schema": 1}),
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

    let deprecated = app
        .patch_if_match(
            "/api/v1/models/acme-dtz342",
            serde_json::json!({"status": "deprecated"}),
            "\"1\"",
        )
        .await;
    assert_eq!(
        deprecated.status,
        StatusCode::OK,
        "body: {}",
        deprecated.body
    );

    let (status, bundle) = app
        .get("/api/v1/sync/bundle?projection=rs-iot-edge@1")
        .await;
    assert_eq!(status, StatusCode::OK);
    let ids: Vec<&str> = bundle["models"]
        .as_array()
        .expect("models")
        .iter()
        .map(|model| model["model_id"].as_str().expect("model_id"))
        .collect();
    assert_eq!(
        ids,
        vec!["acme-dtz341@1", "acme-dtz342@1"],
        "deprecated is a governance marker, not a bundle exclusion"
    );

    let (status, explicit) = app
        .get("/api/v1/sync/bundle?projection=rs-iot-edge@1&models=acme-dtz342@1")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(explicit["models"][0]["model_id"], "acme-dtz342@1");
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

/// `content_hash` 必须对**存储的原始 content_json** 复核，而不是先把 JSON 反序列化成
/// `VersionContent` 再重算。否则领域类型的 serde 形态一旦演进（新增/跳过字段），
/// 旧版本读回时 round-trip 变形，全部已发布版本会误报 `stored content hash mismatch`。
#[tokio::test]
async fn version_hash_is_verified_against_stored_json_not_round_trip() {
    let app = TestApp::new().await;
    setup(&app).await;

    // `future_field` 不在 VersionContent 的字段里；round-trip 会把它丢掉。
    let content_json = r#"{"params":[],"tags":[],"comm_profiles":[],"future_field":1}"#;
    let stored_value: serde_json::Value = serde_json::from_str(content_json).expect("json");
    let hash = device_model_platform::projection::content_hash(&stored_value);
    let now = device_model_platform::domain::now_secs();
    match &app.db {
        device_model_platform::store::Db::Sqlite(pool) => {
            sqlx::query(
                "INSERT INTO model_versions (model_code, revision, status, content_json, content_hash, edit_version, created_at, updated_at, published_at) \
                 VALUES ($1, 1, 'published', $2, $3, 1, $4, $4, $4)",
            )
            .bind("acme-dtz341")
            .bind(content_json)
            .bind(&hash)
            .bind(now)
            .execute(pool)
            .await
            .expect("insert legacy version");
        }
        device_model_platform::store::Db::Postgres(_) => {
            panic!("this regression runs on the sqlite test face")
        }
    }

    let version = device_model_platform::store::version::get(&app.db, "acme-dtz341", 1)
        .await
        .expect("stored version must be readable without round-trip drift")
        .expect("version");
    assert_eq!(version.content_hash.as_deref(), Some(hash.as_str()));
}

/// bundle 全量编译需要“每个型号一条最高已发布版本”，不能逐型号回查。
#[tokio::test]
async fn latest_published_all_returns_highest_published_per_model() {
    let app = TestApp::new().await;
    setup(&app).await;
    let (status, body) = app
        .post(
            "/api/v1/models",
            serde_json::json!({
                "model_code": "acme-other",
                "vendor_id": "acme",
                "category_id": "meter",
                "model_no": "OTHER",
                "aliases": [],
                "extensions": {}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    for model_code in ["acme-dtz341", "acme-other"] {
        for _ in 0..2 {
            let (status, body) = app
                .post(
                    &format!("/api/v1/models/{model_code}/versions"),
                    serde_json::json!({"content": content_payload()}),
                )
                .await;
            assert_eq!(status, StatusCode::CREATED, "body: {body}");
        }
        for revision in [1, 2] {
            let (status, body) = app
                .post(
                    &format!("/api/v1/models/{model_code}/versions/{revision}/publish"),
                    serde_json::json!({}),
                )
                .await;
            assert_eq!(status, StatusCode::OK, "body: {body}");
        }
    }

    let latest = device_model_platform::store::version::latest_published_all(&app.db)
        .await
        .expect("latest published");
    let revisions: std::collections::BTreeMap<String, u64> = latest
        .iter()
        .map(|version| (version.model_code.clone(), version.revision))
        .collect();
    assert_eq!(revisions.get("acme-dtz341"), Some(&2));
    assert_eq!(revisions.get("acme-other"), Some(&2));
    assert_eq!(latest.len(), 2, "one highest published version per model");
}

/// V2G-G7：`GET /api/v1/sync/catalog` 投影可见型号目录（供 rs-iot 市场页浏览）。
#[tokio::test]
async fn projection_catalog_lists_published_models() {
    let app = TestApp::new().await;
    setup(&app).await;

    // 发布型号版本。
    let (status, _) = app
        .post(
            "/api/v1/models/acme-dtz341/versions",
            serde_json::json!({"label": "2024 年款", "content": content_payload()}),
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

    // 草稿投影 → catalog 拒绝（只列已发布投影）。
    let (status, _) = app
        .post(
            "/api/v1/projections",
            serde_json::json!({
                "name": "edge-catalog", "version": 1, "output_schema": 1,
                "rules": {"include": {}}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, body) = app
        .get("/api/v1/sync/catalog?projection=edge-catalog@1")
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "草稿投影不可浏览: {body}");

    // 发布后可见。
    let (status, _) = app
        .post(
            "/api/v1/projections/edge-catalog/1/publish",
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = app
        .get("/api/v1/sync/catalog?projection=edge-catalog@1")
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["projection"], "edge-catalog@1");
    assert_eq!(body["schema"], 1);
    let items = body["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "只有一个已发布型号: {body}");
    let item = &items[0];
    assert_eq!(item["model_code"], "acme-dtz341");
    assert_eq!(item["model_id"], "acme-dtz341@1");
    assert_eq!(item["revision"], 1);
    assert_eq!(item["vendor"], "ACME");
    assert_eq!(item["category"], "电表");
    assert_eq!(item["points"], 2, "content.tags 点数");
    assert_eq!(body["items"][0]["model_no"], "DTZ341");

    // q 过滤（命中/未命中）。
    let (_, hit) = app
        .get("/api/v1/sync/catalog?projection=edge-catalog@1&q=DTZ")
        .await;
    assert_eq!(hit["items"].as_array().map(|a| a.len()), Some(1));
    let (_, miss) = app
        .get("/api/v1/sync/catalog?projection=edge-catalog@1&q=nope")
        .await;
    assert_eq!(miss["items"].as_array().map(|a| a.len()), Some(0));
}
