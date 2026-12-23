use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::validate::{
    normalize_key, validate_extensions, validate_name, validate_slug, Extensions,
};
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentifierScheme {
    VendorModel,
    Gtin,
    Industry,
    Legacy,
}

impl IdentifierScheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VendorModel => "vendor_model",
            Self::Gtin => "gtin",
            Self::Industry => "industry",
            Self::Legacy => "legacy",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelIdentifier {
    pub scheme: IdentifierScheme,
    pub issuer: String,
    pub value: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ModelStatus {
    #[default]
    Active,
    Deprecated,
}

impl ModelStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Deprecated => "deprecated",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "deprecated" => Some(Self::Deprecated),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceModel {
    pub model_code: String,
    pub vendor_id: String,
    pub category_id: String,
    pub model_no: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub identifiers: Vec<ModelIdentifier>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub oem_equivalents: Vec<String>,
    #[serde(default)]
    pub doc_refs: Vec<String>,
    #[serde(default)]
    pub status: ModelStatus,
    #[serde(default)]
    pub extensions: Extensions,
    pub created_at: i64,
    pub updated_at: i64,
}

impl DeviceModel {
    pub fn validate(&self) -> Result<(), AppError> {
        validate_slug("model_code", &self.model_code)?;
        validate_slug("vendor_id", &self.vendor_id)?;
        validate_slug("category_id", &self.category_id)?;
        validate_name("model_no", &self.model_no, 128)?;
        if let Some(name) = &self.name {
            validate_name("name", name, 128)?;
        }
        validate_extensions(&self.extensions)?;

        let mut identifiers = HashSet::new();
        for identifier in &self.identifiers {
            validate_name("identifiers.issuer", &identifier.issuer, 64)?;
            validate_name("identifiers.value", &identifier.value, 128)?;
            if let Some(note) = &identifier.note {
                validate_name("identifiers.note", note, 256)?;
            }
            if identifier.scheme == IdentifierScheme::Gtin
                && (identifier.value.len() < 8
                    || identifier.value.len() > 14
                    || !identifier.value.chars().all(|c| c.is_ascii_digit()))
            {
                return Err(AppError::validation(
                    "identifiers.value",
                    "GTIN must be 8..=14 digits",
                ));
            }
            let key = format!(
                "{}:{}:{}",
                identifier.scheme.as_str(),
                identifier.issuer,
                normalize_key(&identifier.value)
            );
            if !identifiers.insert(key) {
                return Err(AppError::validation("identifiers", "duplicate identifier"));
            }
        }

        let mut aliases = HashSet::new();
        for alias in &self.aliases {
            validate_name("aliases", alias, 128)?;
            let normalized = normalize_key(alias);
            if normalized.is_empty() || !aliases.insert(normalized) {
                return Err(AppError::validation(
                    "aliases",
                    format!("duplicate alias {alias:?}"),
                ));
            }
        }

        let mut equivalents = HashSet::new();
        for equivalent in &self.oem_equivalents {
            validate_slug("oem_equivalents", equivalent)?;
            if equivalent == &self.model_code {
                return Err(AppError::validation(
                    "oem_equivalents",
                    "model cannot be equivalent to itself",
                ));
            }
            if !equivalents.insert(equivalent.clone()) {
                return Err(AppError::validation(
                    "oem_equivalents",
                    format!("duplicate OEM equivalent {equivalent:?}"),
                ));
            }
        }

        let mut docs = HashSet::new();
        for doc in &self.doc_refs {
            validate_name("doc_refs", doc, 128)?;
            if !docs.insert(doc.clone()) {
                return Err(AppError::validation(
                    "doc_refs",
                    format!("duplicate document reference {doc:?}"),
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

    fn model() -> DeviceModel {
        DeviceModel {
            model_code: "acme-dtz341".to_string(),
            vendor_id: "acme".to_string(),
            category_id: "meter".to_string(),
            model_no: "DTZ341".to_string(),
            name: Some("三相电表".to_string()),
            desc: None,
            identifiers: vec![ModelIdentifier {
                scheme: IdentifierScheme::Gtin,
                issuer: "gs1".to_string(),
                value: "1234567890123".to_string(),
                note: None,
            }],
            aliases: vec!["DTZ-341".to_string()],
            oem_equivalents: vec!["acme-dtz341-oem".to_string()],
            doc_refs: Vec::new(),
            status: ModelStatus::Active,
            extensions: Extensions::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn valid_model_passes() {
        assert!(model().validate().is_ok());
    }

    #[test]
    fn invalid_gtin_is_rejected() {
        let mut value = model();
        value.identifiers[0].value = "not-a-gtin".to_string();
        assert!(value.validate().is_err());
    }

    #[test]
    fn duplicate_normalized_alias_is_rejected() {
        let mut value = model();
        value.aliases.push("dtz_341".to_string());
        assert!(value.validate().is_err());
    }

    #[test]
    fn self_oem_equivalent_is_rejected() {
        let mut value = model();
        value.oem_equivalents = vec![value.model_code.clone()];
        assert!(value.validate().is_err());
    }
}
