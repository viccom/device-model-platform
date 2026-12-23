use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::validate::{
    validate_data_type, validate_extensions, validate_name, validate_semantic_id, validate_slug,
    Extensions,
};
use crate::domain::version::{validate_version_id, TagTemplate};
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BusinessProfileStatus {
    #[default]
    Draft,
    Published,
}

impl BusinessProfileStatus {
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

/// 业务子集选择器 V1 使用字符串表达：
/// - `*`：全量；
/// - `tag:<name>`：按点位名精确选择；
/// - `semantic:<id>`：按语义点精确选择；
/// - 无前缀字符串：兼容简写，按点位名精确选择。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusinessSelector<'a> {
    All,
    Tag(&'a str),
    Semantic(&'a str),
}

pub fn parse_selector(value: &str) -> Result<BusinessSelector<'_>, AppError> {
    let value = value.trim();
    if value == "*" {
        return Ok(BusinessSelector::All);
    }
    if let Some(tag) = value.strip_prefix("tag:") {
        validate_version_id("select", tag)?;
        return Ok(BusinessSelector::Tag(tag));
    }
    if let Some(semantic) = value.strip_prefix("semantic:") {
        validate_semantic_id("select", semantic)?;
        return Ok(BusinessSelector::Semantic(semantic));
    }
    validate_version_id("select", value)?;
    Ok(BusinessSelector::Tag(value))
}

fn selector_key(value: &str) -> Result<String, AppError> {
    Ok(match parse_selector(value)? {
        BusinessSelector::All => "*".to_string(),
        BusinessSelector::Tag(tag) => format!("tag:{tag}"),
        BusinessSelector::Semantic(semantic) => format!("semantic:{semantic}"),
    })
}

pub fn selector_matches(value: &str, tag: &TagTemplate) -> bool {
    match parse_selector(value) {
        Ok(BusinessSelector::All) => true,
        Ok(BusinessSelector::Tag(name)) => tag.name == name,
        Ok(BusinessSelector::Semantic(semantic)) => tag.semantic.as_deref() == Some(semantic),
        Err(_) => false,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessField {
    pub name: String,
    pub data_type: String,
    #[serde(default)]
    pub semantic: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(flatten)]
    pub extensions: Extensions,
}

impl BusinessField {
    fn validate(&self) -> Result<(), AppError> {
        validate_version_id("extend.name", &self.name)?;
        validate_data_type("extend.data_type", &self.data_type)?;
        if let Some(semantic) = &self.semantic {
            validate_semantic_id("extend.semantic", semantic)?;
        }
        if let Some(unit) = &self.unit {
            validate_name("extend.unit", unit, 32)?;
        }
        if let Some(desc) = &self.desc {
            validate_name("extend.desc", desc, 256)?;
        }
        validate_extensions(&self.extensions)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProfile {
    pub model_code: String,
    pub profile_id: String,
    pub name: String,
    #[serde(default)]
    pub select: Vec<String>,
    #[serde(default)]
    pub extend: Vec<BusinessField>,
    #[serde(default)]
    pub status: BusinessProfileStatus,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub edit_version: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub published_at: Option<i64>,
}

impl BusinessProfile {
    pub fn validate(&self) -> Result<(), AppError> {
        validate_slug("model_code", &self.model_code)?;
        validate_slug("profile_id", &self.profile_id)?;
        validate_name("name", &self.name, 128)?;
        if let Some(desc) = &self.desc {
            validate_name("desc", desc, 1024)?;
        }
        if self.edit_version < 1 {
            return Err(AppError::validation("edit_version", "must be >= 1"));
        }
        if self.created_at < 0 || self.updated_at < 0 {
            return Err(AppError::validation(
                "timestamps",
                "timestamps must be non-negative",
            ));
        }

        let has_wildcard = self.select.iter().any(|selector| selector.trim() == "*");
        if has_wildcard && self.select.len() > 1 {
            return Err(AppError::validation(
                "select",
                "wildcard selector must be used alone",
            ));
        }
        let mut selectors = HashSet::new();
        for selector in &self.select {
            let key = selector_key(selector)?;
            if !selectors.insert(key) {
                return Err(AppError::validation(
                    "select",
                    format!("duplicate selector {selector:?}"),
                ));
            }
        }

        let mut field_names = HashSet::new();
        let mut field_semantics = HashSet::new();
        for field in &self.extend {
            field.validate()?;
            if !field_names.insert(field.name.as_str()) {
                return Err(AppError::validation(
                    "extend",
                    format!("duplicate business field {:?}", field.name),
                ));
            }
            if let Some(semantic) = &field.semantic {
                if !field_semantics.insert(semantic.as_str()) {
                    return Err(AppError::validation(
                        "extend",
                        format!("duplicate business semantic {semantic:?}"),
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::version::{TagProps, TagRw};

    fn profile() -> BusinessProfile {
        BusinessProfile {
            model_code: "acme-dtz341".to_string(),
            profile_id: "billing".to_string(),
            name: "计费子集".to_string(),
            select: vec![
                "tag:ua".to_string(),
                "semantic:meter.energy_import".to_string(),
            ],
            extend: vec![BusinessField {
                name: "tariff".to_string(),
                data_type: "string".to_string(),
                semantic: None,
                unit: None,
                required: false,
                desc: None,
                extensions: Extensions::new(),
            }],
            status: BusinessProfileStatus::Draft,
            desc: None,
            edit_version: 1,
            created_at: 1,
            updated_at: 1,
            published_at: None,
        }
    }

    fn tag() -> TagTemplate {
        TagTemplate {
            name: "ua".to_string(),
            semantic: Some("meter.voltage_a".to_string()),
            data_type: "f32".to_string(),
            unit: None,
            rw: TagRw::R,
            addr_template: None,
            props: TagProps::default(),
            desc: None,
            extensions: Extensions::new(),
        }
    }

    #[test]
    fn valid_profile_passes() {
        assert!(profile().validate().is_ok());
    }

    #[test]
    fn wildcard_must_be_alone() {
        let mut value = profile();
        value.select = vec!["*".to_string(), "tag:ua".to_string()];
        assert!(value.validate().is_err());
    }

    #[test]
    fn duplicate_business_field_is_rejected() {
        let mut value = profile();
        value.extend.push(value.extend[0].clone());
        assert!(value.validate().is_err());
    }

    #[test]
    fn selector_matches_tag_and_semantic() {
        let value = tag();
        assert!(selector_matches("tag:ua", &value));
        assert!(selector_matches("ua", &value));
        assert!(selector_matches("semantic:meter.voltage_a", &value));
        assert!(!selector_matches("semantic:meter.voltage_b", &value));
    }
}
