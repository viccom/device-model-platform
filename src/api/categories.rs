use std::collections::BTreeMap;

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::auth::AuthedUser;
use crate::api::dto::{
    CategoryNode, CategoryTreeResponse, CreateCategoryRequest, PatchCategoryRequest,
};
use crate::api::precondition::{check_if_match, parse_if_match, with_etag};
use crate::api::{ApiJson, AppState};
use crate::domain::{now_secs, Category};
use crate::error::AppError;
use crate::store::category as store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/categories", get(list).post(create))
        .route("/categories/{category_id}", get(get_one).patch(patch_one))
}

async fn list(State(state): State<AppState>) -> Result<Json<CategoryTreeResponse>, AppError> {
    let categories = store::list_all(&state.db).await?;
    Ok(Json(CategoryTreeResponse {
        items: build_tree(categories)?,
    }))
}

async fn create(
    State(state): State<AppState>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateCategoryRequest>,
) -> Result<Response, AppError> {
    let category = payload.into_category(now_secs());
    category.validate()?;
    store::create(&state.db, &category, &authed.user_id).await?;
    with_etag(StatusCode::CREATED, category, 1)
}

async fn get_one(
    State(state): State<AppState>,
    Path(category_id): Path<String>,
) -> Result<Response, AppError> {
    let (category, version) = store::get_versioned(&state.db, &category_id)
        .await?
        .ok_or(AppError::NotFound)?;
    with_etag(StatusCode::OK, category, version)
}

async fn patch_one(
    State(state): State<AppState>,
    Path(category_id): Path<String>,
    headers: HeaderMap,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchCategoryRequest>,
) -> Result<Response, AppError> {
    let (mut category, current_version) = store::get_versioned(&state.db, &category_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let precondition = parse_if_match(&headers)?;
    check_if_match(&precondition, current_version)?;
    payload.apply_to(&mut category);
    category.updated_at = now_secs();
    category.validate()?;
    let new_version = store::update(&state.db, &category, current_version, &authed.user_id)
        .await?
        .ok_or(AppError::PreconditionFailed)?;
    with_etag(StatusCode::OK, category, new_version)
}

fn build_tree(categories: Vec<Category>) -> Result<Vec<CategoryNode>, AppError> {
    let total = categories.len();
    let mut children: BTreeMap<Option<String>, Vec<Category>> = BTreeMap::new();
    for category in categories {
        children
            .entry(category.parent_id.clone())
            .or_default()
            .push(category);
    }
    fn take_nodes(
        parent_id: Option<&str>,
        children: &mut BTreeMap<Option<String>, Vec<Category>>,
    ) -> Vec<CategoryNode> {
        children
            .remove(&parent_id.map(str::to_string))
            .unwrap_or_default()
            .into_iter()
            .map(|category| {
                let nested = take_nodes(Some(&category.category_id), children);
                CategoryNode {
                    category,
                    children: nested,
                }
            })
            .collect()
    }
    let nodes = take_nodes(None, &mut children);
    let remaining: usize = children.values().map(Vec::len).sum();
    if remaining > 0 {
        return Err(AppError::Internal(format!(
            "category tree is inconsistent: {remaining} of {total} nodes unreachable"
        )));
    }
    Ok(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_tree_rejects_orphan_nodes() {
        let orphan = Category {
            category_id: "orphan".to_string(),
            parent_id: Some("missing".to_string()),
            name: "孤儿".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: Default::default(),
            created_at: 1,
            updated_at: 1,
        };
        assert!(build_tree(vec![orphan]).is_err());
    }

    #[test]
    fn build_tree_handles_empty_and_nested_categories() {
        assert!(build_tree(Vec::new()).is_ok());

        let root = Category {
            category_id: "root".to_string(),
            parent_id: None,
            name: "根".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: Default::default(),
            created_at: 1,
            updated_at: 1,
        };
        let child = Category {
            category_id: "child".to_string(),
            parent_id: Some("root".to_string()),
            name: "子".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: Default::default(),
            created_at: 1,
            updated_at: 1,
        };
        let tree = build_tree(vec![root, child]).expect("tree");
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].children.len(), 1);
    }
}
