use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{
    CreateDocumentRequest, DocumentListQuery, ListResponse, PatchDocumentRequest,
};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{page, ApiJson, ApiQuery, AppState};
use crate::domain::{now_secs, DocumentOwnerType};
use crate::error::AppError;
use crate::store::{document as store, model, vendor, version};

static DOC_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/documents", get(list).post(create))
        .route(
            "/documents/{doc_id}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
}

async fn list(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<DocumentListQuery>,
) -> Result<Json<ListResponse<crate::domain::Document>>, AppError> {
    let (limit, offset) = page(query.limit, query.offset, 50)?;
    let items = store::list(
        &state.db,
        query.owner_type.map(|owner_type| owner_type.as_str()),
        query.owner_id.as_deref(),
        query.doc_type.map(|doc_type| doc_type.as_str()),
        limit,
        offset,
    )
    .await?;
    Ok(Json(ListResponse::new(items, limit, offset)))
}

async fn create(
    State(state): State<AppState>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateDocumentRequest>,
) -> Result<Response, AppError> {
    let now = now_secs();
    let doc_id = payload
        .doc_id
        .clone()
        .unwrap_or_else(|| generate_doc_id(now));
    let document = payload.into_document(doc_id, now);
    document.validate()?;
    verify_owner(&state, document.owner_type, &document.owner_id).await?;
    store::create(&state.db, &document, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, document, 1)
}

async fn get_one(
    State(state): State<AppState>,
    Path(doc_id): Path<String>,
) -> Result<Response, AppError> {
    let (document, version) = store::get_versioned(&state.db, &doc_id)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, document, version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path(doc_id): Path<String>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchDocumentRequest>,
) -> Result<Response, AppError> {
    let (mut document, current_version) = store::get_versioned(&state.db, &doc_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    payload.apply_to(&mut document);
    document.updated_at = now_secs();
    document.validate()?;
    verify_owner(&state, document.owner_type, &document.owner_id).await?;
    let new_version = store::update(&state.db, &document, current_version, &authed.user_id)
        .await?
        .ok_or(AppError::PreconditionFailed)?;
    document.edit_version = new_version;
    with_etag(StatusCode::OK, document, new_version)
}

async fn delete_one(
    State(state): State<AppState>,
    Path(doc_id): Path<String>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (_, current_version) = store::get_versioned(&state.db, &doc_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    store::delete(&state.db, &doc_id, current_version, &authed.user_id).await?;
    Ok(Json(serde_json::json!({"doc_id": doc_id, "deleted": true})))
}

async fn verify_owner(
    state: &AppState,
    owner_type: DocumentOwnerType,
    owner_id: &str,
) -> Result<(), AppError> {
    match owner_type {
        DocumentOwnerType::Vendor => {
            if vendor::get(&state.db, owner_id).await?.is_none() {
                return Err(AppError::validation("owner_id", "vendor does not exist"));
            }
        }
        DocumentOwnerType::Model => {
            if model::get(&state.db, owner_id).await?.is_none() {
                return Err(AppError::validation("owner_id", "model does not exist"));
            }
        }
        DocumentOwnerType::Version => {
            let (model_code, revision) = owner_id
                .split_once('@')
                .ok_or_else(|| AppError::validation("owner_id", "expected model_code@revision"))?;
            let revision = revision
                .parse::<u64>()
                .map_err(|_| AppError::validation("owner_id", "revision must be an integer"))?;
            if version::get(&state.db, model_code, revision)
                .await?
                .is_none()
            {
                return Err(AppError::validation(
                    "owner_id",
                    "model version does not exist",
                ));
            }
        }
    }
    Ok(())
}

fn generate_doc_id(now: i64) -> String {
    let counter = DOC_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("doc-{now:x}-{nanos:x}-{counter:x}")
}
