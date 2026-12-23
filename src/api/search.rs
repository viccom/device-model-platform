use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::dto::SearchQuery;
use crate::api::{page, ApiQuery, AppState};
use crate::domain::SearchResponse;
use crate::error::AppError;
use crate::store::search as store;

pub fn router() -> Router<AppState> {
    Router::new().route("/search", get(search))
}

async fn search(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<SearchQuery>,
) -> Result<Json<SearchResponse>, AppError> {
    let (limit, _) = page(query.limit, Some(0), 50)?;
    let response = store::search(
        &state.db,
        &query.q,
        query.vendor_id.as_deref(),
        query.category_id.as_deref(),
        limit,
    )
    .await?;
    Ok(Json(response))
}
