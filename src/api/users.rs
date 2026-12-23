//! 用户与 RBAC 管理 API（admin-only，由鉴权中间件按路径强制）。

use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};

use crate::api::auth::{generate_token, token_hash, AuthedUser};
use crate::api::dto::{
    CreateUserRequest, CreateUserResponse, PatchUserRequest, RotateTokenResponse, UserResponse,
};
use crate::api::{ApiJson, AppState};
use crate::domain::{now_secs, User};
use crate::error::AppError;
use crate::store::user as store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(me))
        .route("/users", get(list).post(create))
        .route("/users/{user_id}", axum::routing::patch(patch_one))
        .route("/users/{user_id}/token", axum::routing::post(rotate_token))
}

async fn me(Extension(authed): Extension<AuthedUser>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "user_id": authed.user_id,
        "display_name": authed.display_name,
        "role": authed.role,
    }))
}

async fn list(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    let users = store::list(&state.db).await?;
    let items: Vec<UserResponse> = users.iter().map(UserResponse::from).collect();
    Ok(Json(serde_json::json!({ "items": items })))
}

async fn create(
    State(state): State<AppState>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<CreateUserRequest>,
) -> Result<Response, AppError> {
    let token = generate_token()?;
    let now = now_secs();
    let user = User {
        user_id: payload.user_id,
        display_name: payload.display_name,
        role: payload.role,
        token_hash: token_hash(&token),
        disabled: false,
        created_at: now,
        updated_at: now,
    };
    user.validate()?;
    store::create(&state.db, &user, &authed.user_id).await?;
    let body = CreateUserResponse {
        user: UserResponse::from(&user),
        token,
    };
    Ok((StatusCode::CREATED, Json(body)).into_response())
}

async fn patch_one(
    State(state): State<AppState>,
    Path(user_id): Path<String>,
    Extension(authed): Extension<AuthedUser>,
    ApiJson(payload): ApiJson<PatchUserRequest>,
) -> Result<Json<UserResponse>, AppError> {
    let mut user = store::get(&state.db, &user_id)
        .await?
        .ok_or(AppError::NotFound)?;
    if let Some(display_name) = payload.display_name {
        user.display_name = display_name;
    }
    if let Some(role) = payload.role {
        if user.user_id == authed.user_id {
            return Err(AppError::validation(
                "role",
                "cannot change the current user's role",
            ));
        }
        user.role = role;
    }
    if let Some(disabled) = payload.disabled {
        if disabled && user.user_id == authed.user_id {
            return Err(AppError::validation(
                "disabled",
                "cannot disable the current user",
            ));
        }
        user.disabled = disabled;
    }
    user.updated_at = now_secs();
    user.validate()?;
    store::update(&state.db, &user, &authed.user_id).await?;
    Ok(Json(UserResponse::from(&user)))
}

async fn rotate_token(
    State(state): State<AppState>,
    Path(user_id): Path<String>,
    Extension(authed): Extension<AuthedUser>,
) -> Result<Json<RotateTokenResponse>, AppError> {
    store::get(&state.db, &user_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let token = generate_token()?;
    store::update_token(&state.db, &user_id, &token_hash(&token), &authed.user_id).await?;
    Ok(Json(RotateTokenResponse { user_id, token }))
}
