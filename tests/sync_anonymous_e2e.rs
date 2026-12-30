//! 便携包消费链的匿名读契约（ADR 2026-12-30）：
//! `GET /api/v1/sync/catalog` 与 `GET /api/v1/sync/bundle` 无需 Bearer，让 rs-iot 桌面便携包
//! 「拿来即用」，不随 token 轮换失效。**边界固定**：
//! - 匿名只放行这两个 GET；任何写端点、以及除 sync 外的读端点（vendors/users/audit/projections…）
//!   仍要求鉴权——设备模型上传/平台内容修改永远在鉴权层内，且需绑定用户身份。
//! - sync 两个 handler 本身只有 GET 路由（无 post/put/patch/delete），匿名开不出写面。
//! - 未发布的投影对匿名同样不可读（不泄漏草案），行为与登录态一致。

mod common;

use axum::http::StatusCode;
use common::{category_payload, model_payload, vendor_payload, TestApp, TOKEN};
use serde_json::json;

use axum::http::Method;

/// 建一个厂商/品类/型号/已发布版本 + 已发布投影 `rs-iot-edge@3`。
async fn publish_projection(app: &TestApp) {
    app.post("/api/v1/vendors", vendor_payload()).await;
    app.post("/api/v1/categories", category_payload()).await;
    let (status, _) = app
        .post("/api/v1/models", model_payload("acme-dtz341", "DTZ341"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    app.post(
        "/api/v1/models/acme-dtz341/versions",
        json!({"content": {
            "params": [{"name": "base", "required": true, "example": "100"}],
            "tags": [{"name": "ua", "data_type": "f32", "unit": "V", "addr_template": "holding:{base}:f32"}],
            "comm_profiles": []
        }}),
    )
    .await;
    let (status, _) = app
        .post("/api/v1/models/acme-dtz341/versions/1/publish", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .post(
            "/api/v1/projections",
            json!({"name": "rs-iot-edge", "version": 3, "output_schema": 1, "rules": {"include": {}}}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = app
        .post("/api/v1/projections/rs-iot-edge/3/publish", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn anonymous_get_of_sync_faces_succeeds() {
    let app = TestApp::new().await;
    publish_projection(&app).await;

    let (status, body) = app
        .request(
            Method::GET,
            "/api/v1/sync/catalog?projection=rs-iot-edge%403",
            None,
            None, // 无 Authorization
        )
        .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "匿名 catalog 应 200，实得 {status}：{body}"
    );
    assert!(
        body["items"].as_array().is_some_and(|a| !a.is_empty()),
        "匿名 catalog 应返回已发布型号目录：{body}"
    );

    let (status, bundle) = app
        .request(
            Method::GET,
            "/api/v1/sync/bundle?projection=rs-iot-edge%403&models=acme-dtz341@1",
            None,
            None,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "匿名 bundle 应 200，实得 {status}：{bundle}"
    );
    assert_eq!(bundle["projection"], "rs-iot-edge@3");
    assert_eq!(bundle["models"][0]["model_id"], "acme-dtz341@1");
}

#[tokio::test]
async fn anonymous_write_and_non_sync_reads_still_require_auth() {
    let app = TestApp::new().await;
    publish_projection(&app).await;

    // 写端点匿名必须 401（不因公开读而松动）
    let (status, _) = app
        .request(
            Method::POST,
            "/api/v1/vendors",
            Some(json!({"vendor_id": "sneaky", "name": "Sneaky"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名写 vendors 必须 401");

    // sync 之外的读端点匿名仍 401
    for path in ["/api/v1/vendors", "/api/v1/users", "/api/v1/audit"] {
        let (status, _) = app.request(Method::GET, path, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名读 {path} 必须 401");
    }

    // 设备模型上传面（projections 写）匿名不可达——未来 rs-iot→DMP 上传必走绑定用户
    let (status, _) = app
        .request(
            Method::POST,
            "/api/v1/projections",
            Some(json!({"name": "x", "version": 1, "output_schema": 1, "rules": {"include": {}}})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名建投影必须 401");

    // sync 路径只注册 GET：匿名 POST 落到方法不匹配（405），handler 从不执行——
    // 公开面结构上没有写路由（405 而非 401：路由表层面就没有 POST /sync/*）。
    let (status, _) = app
        .request(
            Method::POST,
            "/api/v1/sync/catalog?projection=rs-iot-edge%403",
            Some(json!({})),
            None,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::METHOD_NOT_ALLOWED,
        "POST /sync/catalog 必须 405（无写路由）"
    );
}

#[tokio::test]
async fn anonymous_cannot_read_unpublished_projection() {
    let app = TestApp::new().await;
    app.post("/api/v1/vendors", vendor_payload()).await;
    app.post("/api/v1/categories", category_payload()).await;
    app.post("/api/v1/models", model_payload("acme-dtz341", "DTZ341"))
        .await;
    // 建但**不发布**投影
    let (status, _) = app
        .post(
            "/api/v1/projections",
            json!({"name": "edge-draft", "version": 1, "output_schema": 1, "rules": {"include": {}}}),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (anon_status, _) = app
        .request(
            Method::GET,
            "/api/v1/sync/catalog?projection=edge-draft@1",
            None,
            None,
        )
        .await;
    assert_ne!(
        anon_status,
        StatusCode::OK,
        "未发布投影对匿名也不可读到数据（与登录态一致，不泄漏草案）"
    );
    // 对照：登录态同样拿不到（anon_status 应与 authed_status 同码，都不是 200）
    let (authed_status, _) = app
        .request(
            Method::GET,
            "/api/v1/sync/catalog?projection=edge-draft@1",
            None,
            Some(TOKEN),
        )
        .await;
    assert_eq!(
        anon_status, authed_status,
        "匿名与登录对未发布投影的判定必须一致（都非 200）"
    );
}
