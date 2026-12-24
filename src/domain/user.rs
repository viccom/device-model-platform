use serde::{Deserialize, Serialize};

use crate::domain::validate::{validate_name, validate_slug};
use crate::error::AppError;

/// RBAC 角色。顺序即权限层级：Viewer < Editor < Admin。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Editor,
    Admin,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Editor => "editor",
            Self::Admin => "admin",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "viewer" => Some(Self::Viewer),
            "editor" => Some(Self::Editor),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }

    /// 当前角色是否满足所需角色（Admin ⊃ Editor ⊃ Viewer）。
    pub fn allows(self, required: Self) -> bool {
        self as u8 >= required as u8
    }
}

/// 平台用户。`token_hash` 是 API Token 的 sha256，明文只在创建/轮换时返回一次。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub user_id: String,
    pub display_name: String,
    pub role: Role,
    pub token_hash: String,
    pub disabled: bool,
    /// 乐观锁版本；PATCH 必须携带匹配的 `If-Match`。
    #[serde(default = "default_edit_version")]
    pub edit_version: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

fn default_edit_version() -> i64 {
    1
}

impl User {
    pub fn validate(&self) -> Result<(), AppError> {
        validate_slug("user_id", &self.user_id)?;
        validate_name("display_name", &self.display_name, 128)?;
        if self.edit_version < 1 {
            return Err(AppError::validation("edit_version", "must be >= 1"));
        }
        if self.created_at < 0 || self.updated_at < 0 {
            return Err(AppError::validation(
                "timestamps",
                "timestamps must be non-negative",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_hierarchy_is_inclusive() {
        assert!(Role::Admin.allows(Role::Admin));
        assert!(Role::Admin.allows(Role::Editor));
        assert!(Role::Admin.allows(Role::Viewer));
        assert!(Role::Editor.allows(Role::Editor));
        assert!(Role::Editor.allows(Role::Viewer));
        assert!(!Role::Editor.allows(Role::Admin));
        assert!(Role::Viewer.allows(Role::Viewer));
        assert!(!Role::Viewer.allows(Role::Editor));
    }

    #[test]
    fn role_roundtrip() {
        for role in [Role::Viewer, Role::Editor, Role::Admin] {
            assert_eq!(Role::parse(role.as_str()), Some(role));
        }
        assert_eq!(Role::parse("owner"), None);
    }
}
