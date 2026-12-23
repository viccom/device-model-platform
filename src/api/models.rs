use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{CreateModelRequest, ListResponse, ModelListQuery, PatchModelRequest};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{page, ApiJson, ApiQuery, AppState};
use crate::domain::{now_secs, DeviceModel, ModelStatus};
use crate::error::AppError;
use crate::store::{category, model as store, vendor};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/models", get(list).post(create))
        .route("/models/{model_code}", get(get_one).patch(patch_one))
}

async fn list(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<ModelListQuery>,
) -> Result<Json<ListResponse<DeviceModel>>, AppError> {
    let (limit, offset) = page(query.limit, query.offset, 50)?;
    let status = query.status.as_deref().map(parse_status).transpose()?;
    let items = store::list(
        &state.db,
        query.vendor_id.as_deref(),
        query.category_id.as_deref(),
        status,
        query.q.as_deref(),
        limit,
        offset,
    )
    .await?;
    Ok(Json(ListResponse::new(items, limit, offset)))
}

async fn create(
    State(state): State<AppState>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateModelRequest>,
) -> Result<Response, AppError> {
    let model = payload.into_model(now_secs());
    model.validate()?;
    verify_references(&state, &model).await?;
    store::create(&state.db, &model, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, model, 1)
}

async fn get_one(
    State(state): State<AppState>,
    Path(model_code): Path<String>,
) -> Result<Response, AppError> {
    let (model, version) = store::get_versioned(&state.db, &model_code)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, model, version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path(model_code): Path<String>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchModelRequest>,
) -> Result<Response, AppError> {
    let (mut model, current_version) = store::get_versioned(&state.db, &model_code)
        .await?
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    payload.apply_to(&mut model);
    model.model_code = model_code;
    model.updated_at = now_secs();
    model.validate()?;
    verify_references(&state, &model).await?;
    let new_version = store::update(&state.db, &model, current_version, &authed.user_id)
        .await?
        .ok_or(AppError::PreconditionFailed)?;
    with_etag(StatusCode::OK, model, new_version)
}

fn parse_status(value: &str) -> Result<&str, AppError> {
    ModelStatus::parse(value)
        .map(|status| status.as_str())
        .ok_or_else(|| AppError::validation("status", "must be active or deprecated"))
}

async fn verify_references(state: &AppState, model: &DeviceModel) -> Result<(), AppError> {
    if vendor::get(&state.db, &model.vendor_id).await?.is_none() {
        return Err(AppError::validation("vendor_id", "vendor does not exist"));
    }
    if category::get(&state.db, &model.category_id)
        .await?
        .is_none()
    {
        return Err(AppError::validation(
            "category_id",
            "category does not exist",
        ));
    }
    Ok(())
}
