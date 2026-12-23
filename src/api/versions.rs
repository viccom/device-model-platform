use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{CreateVersionRequest, PatchVersionRequest, VersionListQuery};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{ApiJson, ApiQuery, AppState};
use crate::domain::{now_secs, ModelVersion, ModelVersionStatus};
use crate::error::AppError;
use crate::store::version as store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/models/{model_code}/versions", get(list).post(create))
        .route(
            "/models/{model_code}/versions/{revision}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
        .route(
            "/models/{model_code}/versions/{revision}/publish",
            post(publish),
        )
        .route(
            "/models/{model_code}/versions/{revision}/retire",
            post(retire),
        )
}

async fn list(
    State(state): State<AppState>,
    Path(model_code): Path<String>,
    ApiQuery(query): ApiQuery<VersionListQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    if !store::model_exists(&state.db, &model_code).await? {
        return Err(AppError::NotFound);
    }
    let mut items = store::list(&state.db, &model_code).await?;
    if let Some(status) = query.status.as_deref() {
        let status = ModelVersionStatus::parse(status)
            .ok_or_else(|| AppError::validation("status", "must be draft, published or retired"))?;
        items.retain(|version| version.status == status);
    }
    Ok(Json(serde_json::json!({"items": items})))
}

async fn create(
    State(state): State<AppState>,
    Path(model_code): Path<String>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateVersionRequest>,
) -> Result<Response, AppError> {
    if !store::model_exists(&state.db, &model_code).await? {
        return Err(AppError::NotFound);
    }
    let now = now_secs();
    if payload.from_revision.is_some() && payload.content.is_some() {
        return Err(AppError::validation(
            "content",
            "content and from_revision are mutually exclusive",
        ));
    }
    let content = if let Some(from_revision) = payload.from_revision {
        let source = store::get(&state.db, &model_code, from_revision)
            .await?
            .ok_or(AppError::NotFound)?;
        source.content
    } else {
        payload.content.unwrap_or_default()
    };
    let mut version = ModelVersion {
        model_code: model_code.clone(),
        revision: 0,
        label: payload.label,
        status: ModelVersionStatus::Draft,
        hardware_rev: payload.hardware_rev,
        firmware_range: payload.firmware_range,
        compat: payload.compat,
        content,
        content_hash: None,
        edit_version: 1,
        created_at: now,
        updated_at: now,
        published_at: None,
        retired_at: None,
    };
    version.validate_draft()?;
    version.revision = 1;
    let version = store::create_next_draft(&state.db, version, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, version, 1)
}

async fn get_one(
    State(state): State<AppState>,
    Path((model_code, revision)): Path<(String, u64)>,
) -> Result<Response, AppError> {
    let version = store::get(&state.db, &model_code, revision)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, version.clone(), version.edit_version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path((model_code, revision)): Path<(String, u64)>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchVersionRequest>,
) -> Result<Response, AppError> {
    let (mut version, current_version) = store::get(&state.db, &model_code, revision)
        .await?
        .map(|version| (version.clone(), version.edit_version))
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    if version.status != ModelVersionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft versions can be edited".to_string(),
        ));
    }
    payload.apply_to(&mut version);
    version.updated_at = now_secs();
    version.validate_draft()?;
    let new_version = store::update_draft(&state.db, &version, current_version, &authed.user_id)
        .await?
        .ok_or(AppError::PreconditionFailed)?;
    version.edit_version = new_version;
    with_etag(StatusCode::OK, version, new_version)
}

async fn publish(
    State(state): State<AppState>,
    Path((model_code, revision)): Path<(String, u64)>,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    let hash = store::publish(&state.db, &model_code, revision, &authed.user_id).await?;
    Ok(Json(serde_json::json!({
        "model_code": model_code,
        "revision": revision,
        "status": "published",
        "content_hash": hash,
    })))
}

async fn retire(
    State(state): State<AppState>,
    Path((model_code, revision)): Path<(String, u64)>,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    store::retire(&state.db, &model_code, revision, &authed.user_id).await?;
    Ok(Json(serde_json::json!({
        "model_code": model_code,
        "revision": revision,
        "status": "retired",
    })))
}

async fn delete_one(
    State(state): State<AppState>,
    Path((model_code, revision)): Path<(String, u64)>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (version, current_version) = store::get(&state.db, &model_code, revision)
        .await?
        .map(|version| (version.clone(), version.edit_version))
        .ok_or(AppError::NotFound)?;
    if version.status != ModelVersionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft versions can be deleted".to_string(),
        ));
    }
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    store::delete_draft(
        &state.db,
        &model_code,
        revision,
        version.edit_version,
        &authed.user_id,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "model_code": model_code,
        "revision": revision,
        "deleted": true,
    })))
}
