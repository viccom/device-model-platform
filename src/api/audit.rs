//! 审计查询面（admin-only，由鉴权中间件按路径强制）。

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::dto::AuditListQuery;
use crate::api::{page, ApiQuery, AppState};
use crate::error::AppError;
use crate::store::audit;

pub fn router() -> Router<AppState> {
    Router::new().route("/audit", get(list))
}

async fn list(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<AuditListQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (limit, offset) = page(query.limit, query.offset, 50)?;
    let items = audit::list(
        &state.db,
        query.entity_type.as_deref(),
        query.entity_id.as_deref(),
        query.action.as_deref(),
        limit,
        offset,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "items": items,
        "limit": limit,
        "offset": offset,
    })))
}
