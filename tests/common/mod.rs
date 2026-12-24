#![allow(dead_code)]

use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use device_model_platform::api::{router, AppState};
use device_model_platform::config::{
    normalize_base_url, AppConfig, AuthConfig, DbConfig, IntegrationsConfig, LogConfig,
    ServerConfig,
};
use device_model_platform::store::Db;
use http_body_util::BodyExt;
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

pub const TOKEN: &str = "test-token";

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

pub struct TestApp {
    app: Router,
    pub db: Db,
    _temp: TempDir,
}

impl TestApp {
    pub async fn new() -> Self {
        Self::with_hub(None).await
    }

    /// 变体：配置 `integrations.hub_base_url`（管理台深链到 iot-script-hub）。
    pub async fn with_hub(hub_base_url: Option<&str>) -> Self {
        let temp = tempfile::tempdir().expect("tempdir");
        let db_url = format!("sqlite:{}", temp.path().join("platform.db").display());
        let db = Db::connect(&db_url, 2).await.expect("connect sqlite");
        db.migrate().await.expect("migrate sqlite");
        let config = AppConfig {
            server: ServerConfig {
                bind: "127.0.0.1:0".to_string(),
                public_url: Some("https://platform.example".to_string()),
            },
            db: DbConfig {
                url: db_url,
                max_connections: 2,
            },
            auth: AuthConfig {
                token: TOKEN.to_string(),
            },
            log: LogConfig::default(),
            integrations: IntegrationsConfig {
                // 与 AppConfig::load 同一判据：夹具不该绕过真实配置路径
                hub_base_url: normalize_base_url("integrations.hub_base_url", hub_base_url)
                    .expect("test hub url"),
            },
        };
        let app = router(AppState {
            db: db.clone(),
            config: std::sync::Arc::new(config),
            metrics: device_model_platform::api::metrics::Metrics::new(),
        });
        Self {
            app,
            db,
            _temp: temp,
        }
    }

    pub async fn request(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        let response = self.request_full(method, uri, body, token, None).await;
        (response.status, response.body)
    }

    pub async fn request_full(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
        token: Option<&str>,
        if_match: Option<&str>,
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(if_match) = if_match {
            builder = builder.header(header::IF_MATCH, if_match);
        }
        let body = body.map_or_else(Body::empty, |value| Body::from(value.to_string()));
        let response = self
            .app
            .clone()
            .oneshot(builder.body(body).expect("request"))
            .await
            .expect("response");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).expect("json response")
        };
        TestResponse {
            status,
            headers,
            body: value,
        }
    }

    pub async fn request_raw(
        &self,
        method: Method,
        uri: &str,
        body: &str,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let response = self
            .app
            .clone()
            .oneshot(builder.body(Body::from(body.to_string())).expect("request"))
            .await
            .expect("response");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let value = serde_json::from_slice(&bytes).expect("json response");
        (status, value)
    }

    pub async fn get(&self, uri: &str) -> (StatusCode, Value) {
        self.request(Method::GET, uri, None, Some(TOKEN)).await
    }

    pub async fn get_full(&self, uri: &str) -> TestResponse {
        self.request_full(Method::GET, uri, None, Some(TOKEN), None)
            .await
    }

    pub async fn post(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.request(Method::POST, uri, Some(body), Some(TOKEN))
            .await
    }

    pub async fn post_full(&self, uri: &str, body: Value) -> TestResponse {
        self.request_full(Method::POST, uri, Some(body), Some(TOKEN), None)
            .await
    }

    pub async fn patch(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.request(Method::PATCH, uri, Some(body), Some(TOKEN))
            .await
    }

    pub async fn patch_if_match(&self, uri: &str, body: Value, etag: &str) -> TestResponse {
        self.request_full(Method::PATCH, uri, Some(body), Some(TOKEN), Some(etag))
            .await
    }

    pub async fn get_text(&self, uri: &str) -> (StatusCode, HeaderMap, String) {
        let request = Request::builder()
            .method(Method::GET)
            .uri(uri)
            .body(Body::empty())
            .expect("request");
        let response = self.app.clone().oneshot(request).await.expect("response");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        (
            status,
            headers,
            String::from_utf8_lossy(&bytes).into_owned(),
        )
    }
}

pub fn vendor_payload() -> Value {
    serde_json::json!({
        "vendor_id": "acme",
        "name": "ACME",
        "aliases": ["ACME Corp"],
        "desc": "测试厂商",
        "extensions": { "x_region": "cn" }
    })
}

pub fn category_payload() -> Value {
    serde_json::json!({
        "category_id": "meter",
        "name": "电表",
        "semantic_tags": [{
            "semantic_id": "meter.voltage_a",
            "name": "A 相电压",
            "data_type": "f32",
            "unit": "V"
        }]
    })
}

pub fn model_payload(model_code: &str, model_no: &str) -> Value {
    serde_json::json!({
        "model_code": model_code,
        "vendor_id": "acme",
        "category_id": "meter",
        "model_no": model_no,
        "name": "三相电表",
        "desc": "旧描述",
        "identifiers": [{
            "scheme": "gtin",
            "issuer": "gs1",
            "value": "6951234567890"
        }],
        "aliases": ["DTZ-341"],
        "extensions": { "x_rank": 1 }
    })
}
