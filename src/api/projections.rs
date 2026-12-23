use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{CreateProjectionRequest, PatchProjectionRequest};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{ApiJson, AppState};
use crate::domain::{now_secs, Projection, ProjectionStatus};
use crate::error::AppError;
use crate::store::projection as store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/projections", get(list).post(create))
        .route(
            "/projections/{name}/{version}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
        .route("/projections/{name}/{version}/publish", post(publish))
}

async fn list(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    let items = store::list(&state.db).await?;
    Ok(Json(serde_json::json!({"items": items})))
}

async fn create(
    State(state): State<AppState>,
    Extension(authed): Extension<AuthedUser>,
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
    store::create(&state.db, &projection, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, projection, 1)
}

async fn publish(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, u64)>,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    let hash = store::publish(&state.db, &name, version, &authed.user_id).await?;
    Ok(Json(serde_json::json!({
        "name": name,
        "version": version,
        "status": "published",
        "content_hash": hash,
    })))
}

async fn get_one(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, u64)>,
) -> Result<Response, AppError> {
    let projection = store::get(&state.db, &name, version)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, projection.clone(), projection.edit_version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, u64)>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchProjectionRequest>,
) -> Result<Response, AppError> {
    let mut projection = store::get(&state.db, &name, version)
        .await?
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, projection.edit_version)?;
    if projection.status != ProjectionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft projections can be edited".to_string(),
        ));
    }
    payload.apply_to(&mut projection);
    projection.updated_at = now_secs();
    projection.validate()?;
    let new_version = store::update_draft(
        &state.db,
        &projection,
        projection.edit_version,
        &authed.user_id,
    )
    .await?
    .ok_or(AppError::PreconditionFailed)?;
    projection.edit_version = new_version;
    with_etag(StatusCode::OK, projection, new_version)
}

async fn delete_one(
    State(state): State<AppState>,
    Path((name, version)): Path<(String, u64)>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    let projection = store::get(&state.db, &name, version)
        .await?
        .ok_or(AppError::NotFound)?;
    if projection.status != ProjectionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft projections can be deleted".to_string(),
        ));
    }
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, projection.edit_version)?;
    store::delete_draft(
        &state.db,
        &name,
        version,
        projection.edit_version,
        &authed.user_id,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "name": name,
        "version": version,
        "deleted": true,
    })))
}
