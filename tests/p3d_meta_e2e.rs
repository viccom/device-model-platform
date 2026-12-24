//! 平台元信息契约（P3d 跨仓深链）：`GET /api/v1/meta` 暴露 iot-script-hub 基址。
//!
//! 这是管理台生成「适用脚本」外链的唯一来源——前端不硬编码兄弟服务地址，
//! 换部署域名只改配置。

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
async fn meta_requires_auth_and_is_not_public() {
    let app = TestApp::with_hub(Some("https://hub.example")).await;
    let (status, body) = app.request(Method::GET, "/api/v1/meta", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["error"]["code"], "unauthorized");
}

#[tokio::test]
async fn meta_exposes_hub_base_url_to_viewers() {
    let app = TestApp::with_hub(Some("https://hub.example/")).await;
    let viewer = create_user(&app, "viewer-meta", "viewer").await;

    let (status, body) = app
        .request(Method::GET, "/api/v1/meta", None, Some(&viewer))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["integrations"]["hub_base_url"], "https://hub.example");
    // 配置层裁掉末尾斜杠，前端可直接拼接路径段
    assert!(!body["integrations"]["hub_base_url"]
        .as_str()
        .unwrap()
        .ends_with('/'));
    assert_eq!(body["public_url"], "https://platform.example");
    assert_eq!(
        body["platform_version"],
        device_model_platform::CRATE_VERSION
    );
}

#[tokio::test]
async fn meta_reports_null_hub_when_unconfigured() {
    let app = TestApp::new().await;
    let (status, body) = app
        .request(Method::GET, "/api/v1/meta", None, Some(TOKEN))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body["integrations"]["hub_base_url"].is_null(),
        "未配置时必须显式 null，前端据此隐藏外链：{body}"
    );
}

#[tokio::test]
async fn meta_leaks_no_credentials() {
    let app = TestApp::with_hub(Some("https://hub.example")).await;
    let (status, body) = app
        .request(Method::GET, "/api/v1/meta", None, Some(TOKEN))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let text = body.to_string();
    assert!(!text.contains(TOKEN), "响应不得回显调用方 token");
    assert_eq!(
        body.as_object().expect("object").len(),
        3,
        "只暴露版本 / 自身基址 / 兄弟基址：{body}"
    );
}
