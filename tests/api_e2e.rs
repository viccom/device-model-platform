mod common;

use axum::http::header::ETAG;
use axum::http::{Method, StatusCode};
use common::{category_payload, vendor_payload, TestApp, TOKEN};
use device_model_platform::store::audit;

#[tokio::test]
async fn health_and_ready_are_public() {
    let app = TestApp::new().await;

    let health = app
        .request_full(Method::GET, "/healthz", None, None, None)
        .await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!(health.body["status"], "ok");
    let first_request_id = health
        .headers
        .get("x-request-id")
        .expect("x-request-id")
        .to_str()
        .expect("request id string")
        .to_string();
    assert!(!first_request_id.is_empty());

    let second = app
        .request_full(Method::GET, "/healthz", None, None, None)
        .await;
    let second_request_id = second
        .headers
        .get("x-request-id")
        .expect("x-request-id")
        .to_str()
        .expect("request id string")
        .to_string();
    assert_ne!(first_request_id, second_request_id);

    let (ready, ready_body) = app.request(Method::GET, "/readyz", None, None).await;
    assert_eq!(ready, StatusCode::OK);
    assert_eq!(ready_body["status"], "ready");
}

#[tokio::test]
async fn api_rejects_missing_bearer_token() {
    let app = TestApp::new().await;
    let (status, body) = app
        .request(Method::GET, "/api/v1/vendors", None, None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "unauthorized");
}

#[tokio::test]
async fn metrics_endpoint_exposes_prometheus_text() {
    let app = TestApp::new().await;
    let (status, _) = app
        .request(Method::GET, "/api/v1/vendors", None, None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, headers, text) = app.get_text("/metrics").await;
    assert_eq!(status, StatusCode::OK);
    let content_type = headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(content_type.starts_with("text/plain"), "{content_type}");
    assert!(text.contains("device_model_platform_build_info"));
    assert!(text.contains("device_model_platform_http_requests_total"));
    assert!(text.contains("device_model_platform_http_4xx_total 1"));
    assert!(text.contains("device_model_platform_ready 1"));
}

#[tokio::test]
async fn vendor_category_model_crud_and_candidate_search_flow() {
    let app = TestApp::new().await;

    let (status, vendor) = app.post("/api/v1/vendors", vendor_payload()).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(vendor["vendor_id"], "acme");

    let (status, category) = app.post("/api/v1/categories", category_payload()).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(category["category_id"], "meter");

    let (status, model) = app
        .post(
            "/api/v1/models",
            serde_json::json!({
                "model_code": "acme-dtz341",
                "vendor_id": "acme",
                "category_id": "meter",
                "model_no": "DTZ341",
                "name": "三相电表",
                "desc": "旧描述",
                "identifiers": [{
                    "scheme": "gtin",
                    "issuer": "gs1",
                    "value": "6951234567890"
                }],
                "aliases": ["DTZ-341-A"],
                "extensions": { "x_rank": 1 }
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(model["model_code"], "acme-dtz341");
    assert_eq!(model["extensions"]["x_rank"], 1);

    let (status, by_identifier) = app
        .get("/api/v1/search?q=6951234567890&vendor_id=acme")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(by_identifier["status"], "unique");
    assert_eq!(by_identifier["candidates"][0]["matched_on"], "identifier");

    let (status, by_alias) = app.get("/api/v1/search?q=dtz-341-a").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(by_alias["status"], "unique");
    assert_eq!(by_alias["candidates"][0]["matched_on"], "alias");

    let (status, oem) = app
        .post(
            "/api/v1/models",
            serde_json::json!({
                "model_code": "acme-dtz341-oem",
                "vendor_id": "acme",
                "category_id": "meter",
                "model_no": "OEM-341",
                "name": "贴牌三相电表",
                "oem_equivalents": ["acme-dtz341"]
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(oem["model_code"], "acme-dtz341-oem");

    let (status, by_code) = app.get("/api/v1/search?q=ACME_DTZ341").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(by_code["status"], "ambiguous");
    assert_eq!(by_code["candidates"][0]["model_code"], "acme-dtz341");
    assert_eq!(by_code["candidates"][0]["matched_on"], "model_code");
    assert_eq!(
        by_code,
        serde_json::json!({
            "status": "ambiguous",
            "candidates": [
                {
                    "model_code": "acme-dtz341",
                    "vendor_id": "acme",
                    "vendor_name": "ACME",
                    "model_no": "DTZ341",
                    "name": "三相电表",
                    "status": "active",
                    "latest_published_revision": null,
                    "matched_on": "model_code",
                    "score": 1.0
                },
                {
                    "model_code": "acme-dtz341-oem",
                    "vendor_id": "acme",
                    "vendor_name": "ACME",
                    "model_no": "OEM-341",
                    "name": "贴牌三相电表",
                    "status": "active",
                    "latest_published_revision": null,
                    "matched_on": "oem",
                    "score": 0.8
                }
            ]
        })
    );

    let (status, by_name) = app.get("/api/v1/search?q=三相").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(by_name["status"], "ambiguous");
    assert_eq!(by_name["candidates"][0]["matched_on"], "name");

    let (status, limited) = app.get("/api/v1/search?q=三相&limit=1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(limited["status"], "ambiguous");
    assert_eq!(
        limited["candidates"].as_array().expect("candidates").len(),
        1
    );

    let (status, none) = app.get("/api/v1/search?q=does-not-exist").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(none["status"], "none");
    assert_eq!(none["candidates"], serde_json::json!([]));

    let (status, listed) = app
        .get("/api/v1/models?vendor_id=acme&category_id=meter&status=active")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["items"].as_array().expect("items").len(), 2);

    let fetched = app.get_full("/api/v1/models/acme-dtz341").await;
    assert_eq!(fetched.status, StatusCode::OK);
    let etag = fetched
        .headers
        .get(ETAG)
        .expect("model etag")
        .to_str()
        .expect("etag string")
        .to_string();
    let patched = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341",
            serde_json::json!({ "desc": null, "status": "deprecated" }),
            &etag,
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK);
    assert_eq!(patched.body["desc"], serde_json::Value::Null);
    assert_eq!(patched.body["status"], "deprecated");
    assert_eq!(patched.headers.get(ETAG).expect("new etag"), "\"2\"");

    let (status, conflict) = app.post("/api/v1/vendors", vendor_payload()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(conflict["error"]["code"], "conflict");

    let (status, invalid_reference) = app
        .post(
            "/api/v1/models",
            serde_json::json!({
                "model_code": "acme-missing-vendor",
                "vendor_id": "missing",
                "category_id": "meter",
                "model_no": "MV-1"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid_reference["error"]["code"], "validation_failed");

    let immutable_attempt = app
        .patch_if_match(
            "/api/v1/models/acme-dtz341",
            serde_json::json!({ "model_code": "changed" }),
            "\"2\"",
        )
        .await;
    assert_eq!(immutable_attempt.status, StatusCode::BAD_REQUEST);
    assert_eq!(immutable_attempt.body["error"]["code"], "validation_failed");

    let audit_count = audit::count(&app.db).await.expect("audit count");
    assert_eq!(audit_count, 5, "every successful write should be audited");
}

#[tokio::test]
async fn malformed_json_uses_platform_error_shape() {
    let app = TestApp::new().await;
    let (status, body) = app
        .request_raw(Method::POST, "/api/v1/vendors", "{", Some(TOKEN))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "validation_failed");
}
