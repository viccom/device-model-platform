mod common;

use axum::http::{Method, StatusCode};
use common::{TestApp, TOKEN};
use serde_json::json;

async fn create_user(app: &TestApp, user_id: &str, role: &str) -> String {
    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/users",
            Some(json!({
                "user_id": user_id,
                "display_name": user_id,
                "role": role
            })),
            Some(TOKEN),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");
    body["token"].as_str().expect("one-time token").to_string()
}

#[tokio::test]
async fn viewer_can_read_but_cannot_write() {
    let app = TestApp::new().await;
    let viewer = create_user(&app, "viewer1", "viewer").await;

    let (status, _) = app
        .request(Method::GET, "/api/v1/vendors", None, Some(&viewer))
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/vendors",
            Some(json!({"vendor_id": "vendor1", "name": "Vendor One"})),
            Some(&viewer),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
    assert_eq!(body["error"]["code"], "forbidden");
}

#[tokio::test]
async fn viewer_cannot_access_user_management() {
    let app = TestApp::new().await;
    let viewer = create_user(&app, "viewer1", "viewer").await;

    let (status, _) = app
        .request(Method::GET, "/api/v1/users", None, Some(&viewer))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn viewer_cannot_read_audit() {
    let app = TestApp::new().await;
    let viewer = create_user(&app, "viewer1", "viewer").await;
    let (status, _) = app
        .request(Method::GET, "/api/v1/audit", None, Some(&viewer))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admin_can_filter_audit_by_entity() {
    let app = TestApp::new().await;
    let editor = create_user(&app, "editor1", "editor").await;
    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/vendors",
            Some(json!({"vendor_id": "vendor1", "name": "Vendor One"})),
            Some(&editor),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    let (status, body) = app
        .request(
            Method::GET,
            "/api/v1/audit?entity_type=vendor&entity_id=vendor1",
            None,
            Some(TOKEN),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    let items = body["items"].as_array().expect("audit items");
    assert!(!items.is_empty());
    assert_eq!(items[0]["actor"], "editor1");
    assert_eq!(items[0]["action"], "vendor.create");
}

#[tokio::test]
async fn editor_can_write_drafts_but_cannot_publish() {
    let app = TestApp::new().await;
    let editor = create_user(&app, "editor1", "editor").await;

    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/vendors",
            Some(json!({"vendor_id": "vendor1", "name": "Vendor One"})),
            Some(&editor),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/models/acme-dtz341/versions/1/publish",
            Some(json!({})),
            Some(&editor),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
}

#[tokio::test]
async fn admin_can_publish() {
    let app = TestApp::new().await;
    let (status, _) = app
        .request(
            Method::POST,
            "/api/v1/models/acme-dtz341/versions/1/publish",
            Some(json!({})),
            Some(TOKEN),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "admin passes authorization");
}

#[tokio::test]
async fn rotated_token_replaces_old_token() {
    let app = TestApp::new().await;
    let old_token = create_user(&app, "editor1", "editor").await;

    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/users/editor1/token",
            None,
            Some(TOKEN),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    let new_token = body["token"].as_str().expect("rotated token");

    let (status, _) = app
        .request(Method::GET, "/api/v1/vendors", None, Some(&old_token))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = app
        .request(Method::GET, "/api/v1/vendors", None, Some(new_token))
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn user_cannot_disable_self() {
    let app = TestApp::new().await;
    let admin = create_user(&app, "admin2", "admin").await;

    let (status, body) = app
        .request(
            Method::PATCH,
            "/api/v1/users/admin2",
            Some(json!({"disabled": true})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");
}

#[tokio::test]
async fn user_cannot_change_own_role() {
    let app = TestApp::new().await;
    let admin = create_user(&app, "admin2", "admin").await;

    let (status, body) = app
        .request(
            Method::PATCH,
            "/api/v1/users/admin2",
            Some(json!({"role": "viewer"})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");
}

#[tokio::test]
async fn audit_records_authenticated_user_id() {
    let app = TestApp::new().await;
    let editor = create_user(&app, "editor1", "editor").await;
    let (status, body) = app
        .request(
            Method::POST,
            "/api/v1/vendors",
            Some(json!({"vendor_id": "vendor1", "name": "Vendor One"})),
            Some(&editor),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "body: {body}");

    match &app.db {
        device_model_platform::store::Db::Sqlite(pool) => {
            let row: (String,) = sqlx::query_as(
                "SELECT actor FROM audit_log WHERE action = 'vendor.create' ORDER BY id DESC LIMIT 1",
            )
            .fetch_one(pool)
            .await
            .expect("audit row");
            assert_eq!(row.0, "editor1");
        }
        device_model_platform::store::Db::Postgres(_) => {
            panic!("this regression runs on the sqlite test face")
        }
    }
}

#[tokio::test]
async fn me_returns_authenticated_identity_and_role() {
    let app = TestApp::new().await;

    let (status, body) = app
        .request(Method::GET, "/api/v1/me", None, Some(TOKEN))
        .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["user_id"], "bootstrap");
    assert_eq!(body["role"], "admin");
    assert!(body["display_name"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));

    let viewer = create_user(&app, "viewer1", "viewer").await;
    let (status, body) = app
        .request(Method::GET, "/api/v1/me", None, Some(&viewer))
        .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["user_id"], "viewer1");
    assert_eq!(body["role"], "viewer");
    assert_eq!(body["display_name"], "viewer1");
}
