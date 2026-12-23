use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::validate::{
    validate_data_type, validate_extensions, validate_name, validate_semantic_id, validate_slug,
    Extensions,
};
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SemanticTag {
    pub semantic_id: String,
    pub name: String,
    #[serde(default)]
    pub data_type: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub desc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Category {
    pub category_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub semantic_tags: Vec<SemanticTag>,
    #[serde(default)]
    pub extensions: Extensions,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Category {
    pub fn validate(&self) -> Result<(), AppError> {
        validate_slug("category_id", &self.category_id)?;
        if let Some(parent_id) = &self.parent_id {
            validate_slug("parent_id", parent_id)?;
            if parent_id == &self.category_id {
                return Err(AppError::validation(
                    "parent_id",
                    "category cannot be its own parent",
                ));
            }
        }
        validate_name("name", &self.name, 128)?;
        validate_extensions(&self.extensions)?;

        let mut semantic_ids = HashSet::new();
        for tag in &self.semantic_tags {
            validate_semantic_id("semantic_tags.semantic_id", &tag.semantic_id)?;
            validate_name("semantic_tags.name", &tag.name, 128)?;
            if let Some(data_type) = &tag.data_type {
                validate_data_type("semantic_tags.data_type", data_type)?;
            }
            if let Some(unit) = &tag.unit {
                validate_name("semantic_tags.unit", unit, 32)?;
            }
            if !semantic_ids.insert(tag.semantic_id.clone()) {
                return Err(AppError::validation(
                    "semantic_tags",
                    format!("duplicate semantic id {:?}", tag.semantic_id),
                ));
            }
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

    fn category() -> Category {
        Category {
            category_id: "meter".to_string(),
            parent_id: None,
            name: "电表".to_string(),
            desc: None,
            semantic_tags: vec![SemanticTag {
                semantic_id: "meter.voltage_a".to_string(),
                name: "A 相电压".to_string(),
                data_type: Some("f32".to_string()),
                unit: Some("V".to_string()),
                desc: None,
            }],
            extensions: Extensions::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn valid_category_passes() {
        assert!(category().validate().is_ok());
    }

    #[test]
    fn self_parent_is_rejected() {
        let mut value = category();
        value.parent_id = Some("meter".to_string());
        assert!(value.validate().is_err());
    }

    #[test]
    fn duplicate_semantic_id_is_rejected() {
        let mut value = category();
        value.semantic_tags.push(value.semantic_tags[0].clone());
        assert!(value.validate().is_err());
    }
}
