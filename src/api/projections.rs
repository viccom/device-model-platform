use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::api::dto::CreateProjectionRequest;
use crate::api::precondition::with_etag;
use crate::api::{ApiJson, AppState, ACTOR};
use crate::domain::{now_secs, Projection, ProjectionStatus};
use crate::error::AppError;
use crate::store::projection as store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/projections", get(list).post(create))
        .route("/projections/{name}/{version}/publish", post(publish))
}

async fn list(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    let items = store::list(&state.db).await?;
    Ok(Json(serde_json::json!({"items": items})))
}

async fn create(
    State(state): State<AppState>,
    ApiJson(payload): ApiJson<CreateProjectionRequest>,
) -> Result<Response, AppError> {
    let now = now_secs();
    let projection = Projection {
        name: payload.name,
        version: payload.version,
        output_schema: payload.output_schema,
        rules: payload.rules,
        status: ProjectionStatus::Draft,
        content_hash: None,
        edit_version: 1,
        created_at: now,
        updated_at: now,
        published_at: None,
    };
    projection.validate()?;
    store::create(&state.db, &projection, ACTOR).await?;
    with_etag(StatusCode::CREATED, projection, 1)
}

async fn publish(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, u64)>,
) -> Result<Json<serde_json::Value>, AppError> {
    let hash = store::publish(&state.db, &name, version, ACTOR).await?;
    Ok(Json(serde_json::json!({
        "name": name,
        "version": version,
        "status": "published",
        "content_hash": hash,
    })))
}
