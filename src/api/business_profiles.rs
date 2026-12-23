use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{
    BusinessProfileListQuery, CreateBusinessProfileRequest, PatchBusinessProfileRequest,
};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{ApiJson, ApiQuery, AppState};
use crate::domain::{now_secs, BusinessProfileStatus};
use crate::error::AppError;
use crate::store::{business_profile as store, version};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/models/{model_code}/business-profiles",
            get(list).post(create),
        )
        .route(
            "/models/{model_code}/business-profiles/{profile_id}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
        .route(
            "/models/{model_code}/business-profiles/{profile_id}/publish",
            post(publish),
        )
}

async fn list(
    State(state): State<AppState>,
    Path(model_code): Path<String>,
    ApiQuery(query): ApiQuery<BusinessProfileListQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    ensure_model(&state, &model_code).await?;
    let status = query
        .status
        .as_deref()
        .map(|value| {
            BusinessProfileStatus::parse(value)
                .map(|status| status.as_str())
                .ok_or_else(|| AppError::validation("status", "must be draft or published"))
        })
        .transpose()?;
    let items = store::list(&state.db, &model_code, status).await?;
    Ok(Json(serde_json::json!({"items": items})))
}

async fn create(
    State(state): State<AppState>,
    Path(model_code): Path<String>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateBusinessProfileRequest>,
) -> Result<Response, AppError> {
    ensure_model(&state, &model_code).await?;
    let profile = payload.into_profile(&model_code, now_secs());
    profile.validate()?;
    store::create(&state.db, &profile, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, profile, 1)
}

async fn get_one(
    State(state): State<AppState>,
    Path((model_code, profile_id)): Path<(String, String)>,
) -> Result<Response, AppError> {
    ensure_model(&state, &model_code).await?;
    let (profile, version) = store::get_versioned(&state.db, &model_code, &profile_id)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, profile, version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path((model_code, profile_id)): Path<(String, String)>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchBusinessProfileRequest>,
) -> Result<Response, AppError> {
    let (mut profile, current_version) = store::get_versioned(&state.db, &model_code, &profile_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if profile.status != BusinessProfileStatus::Draft {
        return Err(AppError::Immutable(
            "only draft business profiles can be edited".to_string(),
        ));
    }
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    payload.apply_to(&mut profile);
    profile.updated_at = now_secs();
    profile.validate()?;
    let new_version = store::update_draft(&state.db, &profile, current_version, &authed.user_id)
        .await?
        .ok_or(AppError::PreconditionFailed)?;
    profile.edit_version = new_version;
    with_etag(StatusCode::OK, profile, new_version)
}

async fn publish(
    State(state): State<AppState>,
    Path((model_code, profile_id)): Path<(String, String)>,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    ensure_model(&state, &model_code).await?;
    store::publish(&state.db, &model_code, &profile_id, &authed.user_id).await?;
    Ok(Json(serde_json::json!({
        "model_code": model_code,
        "profile_id": profile_id,
        "status": "published",
    })))
}

async fn ensure_model(state: &AppState, model_code: &str) -> Result<(), AppError> {
    if !version::model_exists(&state.db, model_code).await? {
        return Err(AppError::NotFound);
    }
    Ok(())
}

async fn delete_one(
    State(state): State<AppState>,
    Path((model_code, profile_id)): Path<(String, String)>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (profile, current_version) = store::get_versioned(&state.db, &model_code, &profile_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if profile.status != BusinessProfileStatus::Draft {
        return Err(AppError::Immutable(
            "only draft business profiles can be deleted".to_string(),
        ));
    }
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    store::delete_draft(
        &state.db,
        &model_code,
        &profile_id,
        current_version,
        &authed.user_id,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "model_code": model_code,
        "profile_id": profile_id,
        "deleted": true,
    })))
}
