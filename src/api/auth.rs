use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use sha2::{Digest, Sha256};

use crate::api::AppState;
use crate::domain::Role;
use crate::error::AppError;
use crate::store;

/// 已认证的调用方；由鉴权中间件注入 request extensions。
#[derive(Debug, Clone)]
pub struct AuthedUser {
    pub user_id: String,
    pub display_name: String,
    pub role: Role,
}

pub const BOOTSTRAP_USER_ID: &str = "bootstrap";

pub async fn require_auth(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(parse_bearer)
        .ok_or(AppError::Unauthorized)?;

    let authed = authenticate(&state, token).await?;
    authorize(&authed, request.method(), request.uri().path())?;
    request.extensions_mut().insert(authed);
    Ok(next.run(request).await)
}

async fn authenticate(state: &AppState, token: &str) -> Result<AuthedUser, AppError> {
    if constant_time_eq(token.as_bytes(), state.config.auth.token.as_bytes()) {
        return Ok(AuthedUser {
            user_id: BOOTSTRAP_USER_ID.to_string(),
            display_name: "Bootstrap Admin".to_string(),
            role: Role::Admin,
        });
    }
    let user = store::user::find_by_token_hash(&state.db, &token_hash(token))
        .await?
        .filter(|user| !user.disabled)
        .ok_or(AppError::Unauthorized)?;
    Ok(AuthedUser {
        user_id: user.user_id,
        display_name: user.display_name,
        role: user.role,
    })
}

fn authorize(user: &AuthedUser, method: &Method, path: &str) -> Result<(), AppError> {
    if user.role.allows(required_role(method, path)) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn required_role(method: &Method, path: &str) -> Role {
    let path = path.strip_prefix("/api/v1").unwrap_or(path);
    if path == "/users"
        || path.starts_with("/users/")
        || path == "/audit"
        || path.starts_with("/audit/")
    {
        Role::Admin
    } else if method == Method::GET || method == Method::HEAD {
        Role::Viewer
    } else if is_governance_action(path) {
        Role::Admin
    } else {
        Role::Editor
    }
}

/// 发布/退役是治理动作，只匹配已知的资源形态；不能用路径后缀判定，
/// 否则 id 恰好叫 `publish` / `retire` 的普通资源会被误拒。
fn is_governance_action(path: &str) -> bool {
    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    match segments.as_slice() {
        ["models", _, "versions", _, action] => matches!(*action, "publish" | "retire"),
        ["models", _, "business-profiles", _, action] => *action == "publish",
        ["projections", _, _, action] => *action == "publish",
        _ => false,
    }
}

/// 生成一次性 API Token（`dmp_` + 32 字节随机数 hex）。
pub fn generate_token() -> Result<String, AppError> {
    let mut bytes = [0_u8; 32];
    getrandom::getrandom(&mut bytes)
        .map_err(|error| AppError::Internal(format!("generate token: {error}")))?;
    Ok(format!("dmp_{}", hex(&bytes)))
}

/// 只存 sha256，明文不落库。
pub fn token_hash(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    format!("sha256:{}", hex(&digest))
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

fn parse_bearer(value: &str) -> Option<&str> {
    let (scheme, token) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    (!token.is_empty()).then_some(token)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bearer_is_case_insensitive() {
        assert_eq!(parse_bearer("bEaReR secret"), Some("secret"));
    }

    #[test]
    fn parse_bearer_rejects_other_schemes() {
        assert_eq!(parse_bearer("Basic secret"), None);
    }

    #[test]
    fn constant_time_eq_matches_exact_values() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secreT"));
        assert!(!constant_time_eq(b"secret", b"secret "));
    }

    #[test]
    fn required_role_matrix() {
        assert_eq!(required_role(&Method::GET, "/api/v1/vendors"), Role::Viewer);
        assert_eq!(
            required_role(&Method::POST, "/api/v1/vendors"),
            Role::Editor
        );
        assert_eq!(
            required_role(&Method::POST, "/api/v1/models/m/versions/1/publish"),
            Role::Admin
        );
        assert_eq!(
            required_role(&Method::POST, "/api/v1/models/m/versions/1/retire"),
            Role::Admin
        );
        assert_eq!(required_role(&Method::GET, "/api/v1/users"), Role::Admin);
    }

    #[test]
    fn governance_actions_are_matched_by_resource_shape() {
        for path in [
            "/api/v1/models/m/versions/1/publish",
            "/api/v1/models/m/versions/1/retire",
            "/api/v1/models/m/business-profiles/p/publish",
            "/api/v1/projections/rs-iot-edge/3/publish",
        ] {
            assert_eq!(
                required_role(&Method::POST, path),
                Role::Admin,
                "{path} must require admin"
            );
        }
    }

    #[test]
    fn regular_resources_named_publish_or_retire_are_plain_edits() {
        for path in [
            "/api/v1/vendors/publish",
            "/api/v1/vendors/retire",
            "/api/v1/categories/publish",
        ] {
            assert_eq!(
                required_role(&Method::PATCH, path),
                Role::Editor,
                "{path} must not be treated as a governance action"
            );
        }
    }
}
