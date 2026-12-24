use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProjectionRules {
    Wrapped(ProjectionRulesWrapped),
    Flat(ProjectionInclude),
}

impl ProjectionRules {
    pub fn include(&self) -> &ProjectionInclude {
        match self {
            Self::Wrapped(wrapped) => &wrapped.include,
            Self::Flat(include) => include,
        }
    }
}

/// `{"include": {...}}` 包装形态；与内层 `ProjectionInclude` 一样拒绝未知字段，
/// 避免把 flat/wrapped 写混时静默丢弃配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionRulesWrapped {
    pub include: ProjectionInclude,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionInclude {
    #[serde(default = "default_tags")]
    pub tags: TagSelection,
    #[serde(default = "default_tag_fields")]
    pub tag_fields: Vec<String>,
    #[serde(default = "default_extensions")]
    pub extensions: Vec<String>,
    #[serde(default = "default_comm_profiles")]
    pub comm_profiles: CommSelection,
    #[serde(default)]
    pub embed_business_profiles: bool,
    #[serde(default)]
    pub business_profile: Option<String>,
    #[serde(default)]
    pub embed_documents: bool,
}

impl Default for ProjectionInclude {
    fn default() -> Self {
        Self {
            tags: default_tags(),
            tag_fields: default_tag_fields(),
            extensions: default_extensions(),
            comm_profiles: default_comm_profiles(),
            embed_business_profiles: false,
            business_profile: None,
            embed_documents: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TagSelection {
    All(String),
    List(Vec<String>),
}

impl Default for TagSelection {
    fn default() -> Self {
        default_tags()
    }
}

impl TagSelection {
    pub fn is_all(&self) -> bool {
        matches!(self, Self::All(value) if value == "all")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CommSelection {
    All(String),
    List(Vec<String>),
}

impl Default for CommSelection {
    fn default() -> Self {
        default_comm_profiles()
    }
}

impl CommSelection {
    pub fn is_all(&self) -> bool {
        matches!(self, Self::All(value) if value == "all")
    }
}

fn default_tags() -> TagSelection {
    TagSelection::All("all".to_string())
}

fn default_tag_fields() -> Vec<String> {
    vec![
        "name".to_string(),
        "semantic".to_string(),
        "data_type".to_string(),
        "unit".to_string(),
        "rw".to_string(),
        "addr_template".to_string(),
        "props".to_string(),
        "desc".to_string(),
    ]
}

fn default_extensions() -> Vec<String> {
    vec!["x_*".to_string()]
}

fn default_comm_profiles() -> CommSelection {
    CommSelection::All("all".to_string())
}

impl Default for ProjectionRules {
    fn default() -> Self {
        Self::Wrapped(ProjectionRulesWrapped {
            include: ProjectionInclude::default(),
        })
    }
}

impl ProjectionRules {
    pub fn validate(&self) -> Result<(), AppError> {
        let include = self.include();
        if let TagSelection::All(value) = &include.tags {
            if value != "all" {
                return Err(AppError::validation(
                    "rules.tags",
                    "string form must be \"all\"",
                ));
            }
        }
        if let CommSelection::All(value) = &include.comm_profiles {
            if value != "all" {
                return Err(AppError::validation(
                    "rules.comm_profiles",
                    "string form must be \"all\"",
                ));
            }
        }
        let allowed = [
            "name",
            "semantic",
            "data_type",
            "unit",
            "rw",
            "addr_template",
            "props",
            "desc",
        ];
        let mut seen = HashSet::new();
        for field in &include.tag_fields {
            if !allowed.contains(&field.as_str()) {
                return Err(AppError::validation(
                    "rules.tag_fields",
                    format!("unsupported tag field {field:?}"),
                ));
            }
            if !seen.insert(field.as_str()) {
                return Err(AppError::validation(
                    "rules.tag_fields",
                    format!("duplicate tag field {field:?}"),
                ));
            }
        }
        for pattern in &include.extensions {
            if !valid_extension_selector(pattern) {
                return Err(AppError::validation(
                    "rules.extensions",
                    format!(
                        "extension selector {pattern:?} must be an exact x_ key or an x_ prefix glob such as x_scale or x_prefix*"
                    ),
                ));
            }
        }
        if let Some(profile) = &include.business_profile {
            crate::domain::validate::validate_slug("rules.business_profile", profile)?;
        }
        Ok(())
    }
}

/// 扩展选择器只接受两种形态：精确键 `x_name`，或前缀 glob `x_prefix*`。
/// 其余形态（`x_`、`x_*foo`、`*` 等）要么永不匹配，要么含义含混，直接拒绝。
fn valid_extension_selector(pattern: &str) -> bool {
    let Some(body) = pattern.strip_prefix("x_") else {
        return false;
    };
    let body = body.strip_suffix('*').unwrap_or(body);
    if body.is_empty() {
        pattern.ends_with('*')
    } else {
        body.chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projection {
    pub name: String,
    pub version: u64,
    pub output_schema: u32,
    pub rules: ProjectionRules,
    pub status: ProjectionStatus,
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default)]
    pub edit_version: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub published_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProjectionStatus {
    #[default]
    Draft,
    Published,
}

impl ProjectionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "published" => Some(Self::Published),
            _ => None,
        }
    }
}

impl Projection {
    pub fn validate(&self) -> Result<(), AppError> {
        crate::domain::validate::validate_slug("name", &self.name)?;
        if self.version == 0 {
            return Err(AppError::validation("version", "must be >= 1"));
        }
        if self.output_schema == 0 {
            return Err(AppError::validation("output_schema", "must be >= 1"));
        }
        self.rules.validate()
    }
}

#[cfg(test)]
mod projection_rules_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wrapped_rules_reject_unknown_top_level_fields() {
        assert!(
            serde_json::from_value::<ProjectionRules>(
                json!({"include": {"tags": "all"}, "bogus": 1})
            )
            .is_err(),
            "unknown top-level field must be rejected"
        );
    }

    #[test]
    fn wrapped_rules_accept_valid_payload() {
        let rules: ProjectionRules =
            serde_json::from_value(json!({"include": {"tags": "all"}})).expect("valid wrapped");
        assert_eq!(rules.include().tags, TagSelection::All("all".to_string()));
    }

    #[test]
    fn flat_rules_still_reject_unknown_fields() {
        assert!(
            serde_json::from_value::<ProjectionRules>(json!({"tags": "all", "bogus": 1})).is_err(),
            "unknown flat field must be rejected"
        );
    }

    #[test]
    fn extension_selectors_accept_exact_keys_and_prefix_globs() {
        for pattern in ["x_*", "x_scale", "x_prefix*"] {
            assert!(
                valid_extension_selector(pattern),
                "{pattern:?} must be accepted"
            );
        }
    }

    #[test]
    fn extension_selectors_reject_unmatchable_forms() {
        for pattern in ["x_", "x_*foo", "*", "scale", "x_scale**"] {
            assert!(
                !valid_extension_selector(pattern),
                "{pattern:?} must be rejected"
            );
        }
    }
}
