//! HTTP API：路由、鉴权、DTO 与健康检查。

mod audit;
mod auth;
mod business_profiles;
mod categories;
mod documents;
mod dto;
pub mod metrics;
mod models;
mod precondition;
mod projections;
mod request_id;
mod search;
mod sync;
mod users;
mod vendors;
mod versions;

use std::sync::Arc;

use axum::extract::{FromRequest, FromRequestParts, Request as AxumRequest, State};
use axum::http::{request::Parts, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde_json::json;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::{DefaultOnResponse, MakeSpan, TraceLayer};
use tracing::Level;

use crate::config::AppConfig;
use crate::error::AppError;
use crate::store::Db;

pub use dto::{
    CategoryNode, CategoryTreeResponse, CreateCategoryRequest, CreateModelRequest,
    CreateProjectionRequest, CreateVendorRequest, CreateVersionRequest, ListResponse,
    ModelListQuery, PatchCategoryRequest, PatchModelRequest, PatchVendorRequest,
    PatchVersionRequest, SearchQuery, VendorListQuery,
};

/// 请求处理共享状态。
#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub config: Arc<AppConfig>,
    pub metrics: Arc<metrics::Metrics>,
}

/// 构建完整路由。`/healthz` 与 `/readyz` 不鉴权；`/api/v1` 默认要求 Bearer Token，
/// **唯一例外**是 `GET /api/v1/sync/catalog` 与 `GET /api/v1/sync/bundle`（匿名只读消费面，
/// 见 `sync` 模块与本仓 `docs/decisions/2026-12-30-sync-anonymous-read.md`）。
///
/// 边界的机器保证（tests/sync_anonymous_e2e.rs 钉住）：
/// - `sync::router()` 只含 GET 路由——任何写端点、以及未来的「设备模型上传」必须挂在
///   protected 层（绑定用户身份），**禁止**加进 sync 模块；
/// - 未发布投影对匿名与登录同样不可读（状态判定在 handler 内，两层共用）。
pub fn router(state: AppState) -> Router {
    let request_metrics = state.metrics.clone();
    let protected = Router::new()
        .merge(vendors::router())
        .merge(audit::router())
        .merge(categories::router())
        .merge(models::router())
        .merge(versions::router())
        .merge(business_profiles::router())
        .merge(projections::router())
        .merge(documents::router())
        .merge(users::router())
        .merge(search::router())
        .route("/meta", get(meta))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth,
        ));

    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics_endpoint))
        // sync 匿名读面与 protected 并列挂在 /api/v1 下（route_layer 只作用于 protected 内路由）
        .nest("/api/v1", sync::router().merge(protected))
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(RequestSpan)
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(axum::middleware::from_fn(request_id::middleware))
        .layer(axum::middleware::from_fn(move |request, next| {
            metrics::track(request_metrics.clone(), request, next)
        }))
        .with_state(state)
}

#[derive(Clone, Copy)]
struct RequestSpan;

impl<B> MakeSpan<B> for RequestSpan {
    fn make_span(&mut self, request: &AxumRequest<B>) -> tracing::Span {
        let request_id = request
            .headers()
            .get("x-request-id")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("-");
        tracing::info_span!(
            "http.request",
            method = %request.method(),
            uri = %request.uri(),
            request_id
        )
    }
}

/// 平台元信息（viewer 及以上）：管理台据此生成到 iot-script-hub 的深链。
///
/// 放在受保护面而非公开面：本仓 `/api/v1` 全量鉴权，且不因一个 UI 便利
/// 新开匿名端点。`hub_base_url` 未配置时为 `null`，前端降级为纯文本。
async fn meta(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "platform_version": crate::CRATE_VERSION,
        "public_url": state.config.server.public_url,
        "integrations": {
            "hub_base_url": state.config.integrations.hub_base_url,
        },
    }))
}

async fn healthz() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn readyz(State(state): State<AppState>) -> Response {
    match state.db.ready().await {
        Ok(true) => (StatusCode::OK, Json(json!({ "status": "ready" }))).into_response(),
        Ok(false) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "not_ready", "reason": "migrations" })),
        )
            .into_response(),
        Err(error) => {
            tracing::warn!(%error, "readiness check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "not_ready", "reason": "database" })),
            )
                .into_response()
        }
    }
}

async fn metrics_endpoint(State(state): State<AppState>) -> Response {
    let ready = state.db.ready().await.unwrap_or(false);
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        state.metrics.render(ready),
    )
        .into_response()
}

/// JSON 提取器：把 axum 的纯文本拒绝统一成平台错误体。
pub struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(request: AxumRequest, state: &S) -> Result<Self, Self::Rejection> {
        let axum::Json(value) = axum::Json::<T>::from_request(request, state)
            .await
            .map_err(|rejection| AppError::validation("body", rejection.body_text()))?;
        Ok(Self(value))
    }
}

/// Query 提取器：与 [`ApiJson`] 一样返回统一错误体。
pub struct ApiQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let axum::extract::Query(value) =
            axum::extract::Query::<T>::from_request_parts(parts, state)
                .await
                .map_err(|rejection| AppError::validation("query", rejection.body_text()))?;
        Ok(Self(value))
    }
}

pub(crate) fn page(
    limit: Option<i64>,
    offset: Option<i64>,
    default_limit: i64,
) -> Result<(i64, i64), AppError> {
    let limit = limit.unwrap_or(default_limit);
    let offset = offset.unwrap_or(0);
    if !(1..=200).contains(&limit) {
        return Err(AppError::validation("limit", "must be in 1..=200"));
    }
    if offset < 0 {
        return Err(AppError::validation("offset", "must be >= 0"));
    }
    Ok((limit, offset))
}
