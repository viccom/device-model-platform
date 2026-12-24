use serde::{Deserialize, Serialize};

use crate::domain::validate::{validate_name, validate_slug};
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentOwnerType {
    Vendor,
    Model,
    Version,
}

impl DocumentOwnerType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vendor => "vendor",
            Self::Model => "model",
            Self::Version => "version",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "vendor" => Some(Self::Vendor),
            "model" => Some(Self::Model),
            "version" => Some(Self::Version),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    Datasheet,
    Manual,
    Wiring,
    Protocol,
    Certificate,
    Other,
}

impl DocumentType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Datasheet => "datasheet",
            Self::Manual => "manual",
            Self::Wiring => "wiring",
            Self::Protocol => "protocol",
            Self::Certificate => "certificate",
            Self::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "datasheet" => Some(Self::Datasheet),
            "manual" => Some(Self::Manual),
            "wiring" => Some(Self::Wiring),
            "protocol" => Some(Self::Protocol),
            "certificate" => Some(Self::Certificate),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    pub doc_id: String,
    pub owner_type: DocumentOwnerType,
    pub owner_id: String,
    pub doc_type: DocumentType,
    pub title: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    pub uri: String,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub edit_version: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Document {
    pub fn validate(&self) -> Result<(), AppError> {
        validate_doc_id(&self.doc_id)?;
        self.validate_owner()?;
        validate_name("title", &self.title, 256)?;
        if let Some(version) = &self.version {
            validate_name("version", version, 64)?;
        }
        if let Some(lang) = &self.lang {
            validate_lang(lang)?;
        }
        validate_uri(&self.uri)?;
        if let Some(checksum) = &self.checksum {
            validate_checksum(checksum)?;
        }
        if let Some(notes) = &self.notes {
            validate_name("notes", notes, 1024)?;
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
        Ok(())
    }

    fn validate_owner(&self) -> Result<(), AppError> {
        match self.owner_type {
            DocumentOwnerType::Vendor | DocumentOwnerType::Model => {
                validate_slug("owner_id", &self.owner_id)
            }
            DocumentOwnerType::Version => {
                let (model_code, revision_str) =
                    self.owner_id.split_once('@').ok_or_else(|| {
                        AppError::validation("owner_id", "expected model_code@revision")
                    })?;
                validate_slug("owner_id", model_code)?;
                let revision = revision_str
                    .parse::<u64>()
                    .map_err(|_| AppError::validation("owner_id", "revision must be an integer"))?;
                if revision == 0 {
                    return Err(AppError::validation("owner_id", "revision must be >= 1"));
                }
                if revision.to_string() != revision_str {
                    return Err(AppError::validation(
                        "owner_id",
                        "revision must be a canonical decimal integer",
                    ));
                }
                Ok(())
            }
        }
    }
}

fn validate_doc_id(value: &str) -> Result<(), AppError> {
    let valid = !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric())
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | ':' | '-')
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::validation(
            "doc_id",
            "must match ^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$",
        ))
    }
}

fn validate_lang(value: &str) -> Result<(), AppError> {
    let mut parts = value.split('-');
    let Some(first) = parts.next() else {
        return Err(AppError::validation("lang", "invalid language tag"));
    };
    if !(2..=8).contains(&first.len())
        || !first
            .chars()
            .all(|character| character.is_ascii_alphabetic())
    {
        return Err(AppError::validation("lang", "invalid language tag"));
    }
    for part in parts {
        if !(2..=8).contains(&part.len())
            || !part
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
        {
            return Err(AppError::validation("lang", "invalid language tag"));
        }
    }
    Ok(())
}

fn validate_uri(value: &str) -> Result<(), AppError> {
    if value.len() > 2048
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(AppError::validation("uri", "invalid URI"));
    }
    let lower = value.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(|| AppError::validation("uri", "must use http:// or https://"))?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    if host_end == 0 {
        return Err(AppError::validation("uri", "must include a host"));
    }
    if rest[..host_end].contains('@') {
        return Err(AppError::validation("uri", "must not include userinfo"));
    }
    Ok(())
}

fn validate_checksum(value: &str) -> Result<(), AppError> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return Err(AppError::validation("checksum", "must use sha256:<hex>"));
    };
    if hex.len() != 64 || !hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return Err(AppError::validation(
            "checksum",
            "sha256 digest must be 64 hex characters",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Document {
        Document {
            doc_id: "doc-1".to_string(),
            owner_type: DocumentOwnerType::Model,
            owner_id: "acme-dtz341".to_string(),
            doc_type: DocumentType::Manual,
            title: "手册".to_string(),
            version: Some("1.0".to_string()),
            lang: Some("zh-CN".to_string()),
            uri: "https://example.com/manual.pdf".to_string(),
            checksum: Some(format!("sha256:{}", "a".repeat(64))),
            notes: None,
            edit_version: 1,
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn valid_document_passes() {
        assert!(document().validate().is_ok());
    }

    #[test]
    fn non_http_uri_is_rejected() {
        let mut value = document();
        value.uri = "file:///tmp/manual.pdf".to_string();
        assert!(value.validate().is_err());
    }

    #[test]
    fn version_owner_requires_revision() {
        let mut value = document();
        value.owner_type = DocumentOwnerType::Version;
        value.owner_id = "acme-dtz341@1".to_string();
        assert!(value.validate().is_ok());
        value.owner_id = "acme-dtz341".to_string();
        assert!(value.validate().is_err());
    }

    #[test]
    fn version_owner_rejects_non_canonical_revision() {
        let mut value = document();
        value.owner_type = DocumentOwnerType::Version;
        for owner_id in ["acme-dtz341@01", "acme-dtz341@+1", "acme-dtz341@1 "] {
            value.owner_id = owner_id.to_string();
            assert!(
                value.validate().is_err(),
                "non-canonical revision {owner_id:?} must be rejected"
            );
        }
        value.owner_id = "acme-dtz341@1".to_string();
        assert!(value.validate().is_ok());
    }
}
