use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::validate::{
    normalize_key, validate_extensions, validate_name, validate_slug, Extensions,
};
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Vendor {
    pub vendor_id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub extensions: Extensions,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Vendor {
    pub fn validate(&self) -> Result<(), AppError> {
        validate_slug("vendor_id", &self.vendor_id)?;
        validate_name("name", &self.name, 128)?;
        validate_extensions(&self.extensions)?;

        let mut aliases = HashSet::new();
        for alias in &self.aliases {
            validate_name("aliases", alias, 128)?;
            let normalized = normalize_key(alias);
            if normalized.is_empty() {
                return Err(AppError::validation("aliases", "alias must not be empty"));
            }
            if !aliases.insert(normalized) {
                return Err(AppError::validation(
                    "aliases",
                    format!("duplicate alias {alias:?}"),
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

    fn vendor() -> Vendor {
        Vendor {
            vendor_id: "acme".to_string(),
            name: "ACME".to_string(),
            aliases: vec!["ACME Corp".to_string()],
            desc: None,
            extensions: Extensions::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn valid_vendor_passes() {
        assert!(vendor().validate().is_ok());
    }

    #[test]
    fn duplicate_normalized_alias_is_rejected() {
        let mut value = vendor();
        value.aliases.push("acme_corp".to_string());
        assert!(value.validate().is_err());
    }

    #[test]
    fn invalid_vendor_id_is_rejected() {
        let mut value = vendor();
        value.vendor_id = "ACME".to_string();
        assert!(value.validate().is_err());
    }
}
