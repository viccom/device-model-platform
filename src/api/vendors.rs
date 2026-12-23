use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{CreateVendorRequest, ListResponse, PatchVendorRequest, VendorListQuery};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{page, ApiJson, ApiQuery, AppState};
use crate::domain::{now_secs, Vendor};
use crate::error::AppError;
use crate::store::vendor as store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/vendors", get(list).post(create))
        .route("/vendors/{vendor_id}", get(get_one).patch(patch_one))
}

async fn list(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<VendorListQuery>,
) -> Result<Json<ListResponse<Vendor>>, AppError> {
    let (limit, offset) = page(query.limit, query.offset, 50)?;
    let items = store::list(&state.db, query.q.as_deref(), limit, offset).await?;
    Ok(Json(ListResponse::new(items, limit, offset)))
}

async fn create(
    State(state): State<AppState>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateVendorRequest>,
) -> Result<Response, AppError> {
    let vendor = payload.into_vendor(now_secs());
    vendor.validate()?;
    store::create(&state.db, &vendor, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, vendor, 1)
}

async fn get_one(
    State(state): State<AppState>,
    Path(vendor_id): Path<String>,
) -> Result<Response, AppError> {
    let (vendor, version) = store::get_versioned(&state.db, &vendor_id)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, vendor, version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path(vendor_id): Path<String>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchVendorRequest>,
) -> Result<Response, AppError> {
    let (mut vendor, current_version) = store::get_versioned(&state.db, &vendor_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    payload.apply_to(&mut vendor);
    vendor.updated_at = now_secs();
    vendor.validate()?;
    let new_version = store::update(&state.db, &vendor, current_version, &authed.user_id)
        .await?
        .ok_or(AppError::PreconditionFailed)?;
    with_etag(StatusCode::OK, vendor, new_version)
}
