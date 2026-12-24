use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use crate::domain::addr_validator::{
    resolve, validate_modbus_address, validate_opcua_address, validate_template,
};
use crate::domain::validate::{
    validate_data_type, validate_extensions, validate_name, validate_semantic_id, Extensions,
};
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ModelVersionStatus {
    #[default]
    Draft,
    Published,
    Retired,
}

impl ModelVersionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Retired => "retired",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "published" => Some(Self::Published),
            "retired" => Some(Self::Retired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compat {
    #[serde(default)]
    pub breaking: bool,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionParam {
    pub name: String,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub example: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TagRw {
    #[default]
    R,
    Rw,
}

impl TagRw {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::R => "r",
            Self::Rw => "rw",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TagProps {
    #[serde(default)]
    pub history: bool,
    #[serde(default)]
    pub deadband: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TagTemplate {
    pub name: String,
    #[serde(default)]
    pub semantic: Option<String>,
    pub data_type: String,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub rw: TagRw,
    #[serde(default)]
    pub addr_template: Option<String>,
    #[serde(default)]
    pub props: TagProps,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(flatten)]
    pub extensions: Extensions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialConfig {
    pub baud: u32,
    pub data_bits: u8,
    pub stop_bits: u8,
    pub parity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommProfile {
    pub profile_id: String,
    pub protocol: String,
    pub transport: String,
    #[serde(default)]
    pub serial: Option<SerialConfig>,
    #[serde(default)]
    pub addressing: BTreeMap<String, String>,
    #[serde(default)]
    pub defaults: BTreeMap<String, String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub desc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct VersionContent {
    #[serde(default)]
    pub params: Vec<VersionParam>,
    #[serde(default)]
    pub tags: Vec<TagTemplate>,
    #[serde(default)]
    pub comm_profiles: Vec<CommProfile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelVersion {
    pub model_code: String,
    pub revision: u64,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub status: ModelVersionStatus,
    #[serde(default)]
    pub hardware_rev: Option<String>,
    #[serde(default)]
    pub firmware_range: Option<String>,
    #[serde(default)]
    pub compat: Option<Compat>,
    pub content: VersionContent,
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default)]
    pub edit_version: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub published_at: Option<i64>,
    #[serde(default)]
    pub retired_at: Option<i64>,
}

impl VersionContent {
    pub fn validate(&self) -> Result<(), AppError> {
        let mut param_names = HashSet::new();
        for param in &self.params {
            validate_version_id("params.name", &param.name)?;
            if let Some(desc) = &param.desc {
                validate_name("params.desc", desc, 256)?;
            }
            if !param_names.insert(param.name.as_str()) {
                return Err(AppError::validation(
                    "params",
                    format!("duplicate parameter {:?}", param.name),
                ));
            }
        }
        let declared: BTreeSet<&str> = self
            .params
            .iter()
            .map(|param| param.name.as_str())
            .collect();

        let mut tag_names = HashSet::new();
        for tag in &self.tags {
            validate_version_id("tags.name", &tag.name)?;
            if !tag_names.insert(tag.name.as_str()) {
                return Err(AppError::validation(
                    "tags",
                    format!("duplicate tag {:?}", tag.name),
                ));
            }
            validate_data_type("tags.data_type", &tag.data_type)?;
            if let Some(semantic) = &tag.semantic {
                validate_semantic_id("tags.semantic", semantic)?;
            }
            if let Some(unit) = &tag.unit {
                validate_name("tags.unit", unit, 32)?;
            }
            if let Some(desc) = &tag.desc {
                validate_name("tags.desc", desc, 256)?;
            }
            validate_extensions(&tag.extensions)?;
            if let Some(template) = &tag.addr_template {
                if template.is_empty() {
                    return Err(AppError::validation(
                        "tags.addr_template",
                        "address template must not be empty; omit it for soft tags",
                    ));
                }
                validate_template("tags.addr_template", template, &declared)?;
            }
        }

        let mut profile_ids = HashSet::new();
        for profile in &self.comm_profiles {
            validate_version_id("comm_profiles.profile_id", &profile.profile_id)?;
            if !profile_ids.insert(profile.profile_id.as_str()) {
                return Err(AppError::validation(
                    "comm_profiles",
                    format!("duplicate comm profile {:?}", profile.profile_id),
                ));
            }
            if !PROTOCOLS.contains(&profile.protocol.as_str()) {
                return Err(AppError::validation(
                    "comm_profiles.protocol",
                    format!("unsupported protocol {:?}", profile.protocol),
                ));
            }
            if !["tcp", "rtu", "udp"].contains(&profile.transport.as_str()) {
                return Err(AppError::validation(
                    "comm_profiles.transport",
                    format!("unsupported transport {:?}", profile.transport),
                ));
            }
            if profile.transport == "rtu" && profile.serial.is_none() {
                return Err(AppError::validation(
                    "comm_profiles.serial",
                    "rtu transport requires serial settings",
                ));
            }
            for capability in &profile.capabilities {
                if !["read", "write", "subscribe"].contains(&capability.as_str()) {
                    return Err(AppError::validation(
                        "comm_profiles.capabilities",
                        format!("unsupported capability {capability:?}"),
                    ));
                }
            }
        }

        self.validate_protocol_addresses()
    }

    fn validate_protocol_addresses(&self) -> Result<(), AppError> {
        let mut sample_params = BTreeMap::new();
        for param in &self.params {
            sample_params.insert(
                param.name.clone(),
                param
                    .example
                    .clone()
                    .filter(|value| value.parse::<i64>().is_ok())
                    .unwrap_or_else(|| "100".to_string()),
            );
        }
        let has_opcua_profile = self
            .comm_profiles
            .iter()
            .any(|profile| profile.protocol == "opcua");
        let has_modbus_profile = self
            .comm_profiles
            .iter()
            .any(|profile| profile.protocol.starts_with("modbus"));
        let has_non_opcua_profile = self
            .comm_profiles
            .iter()
            .any(|profile| profile.protocol != "opcua");
        for tag in &self.tags {
            let Some(template) = &tag.addr_template else {
                continue;
            };
            let sample = resolve(template, &sample_params)
                .map_err(|error| AppError::validation("tags.addr_template", error.to_string()))?;
            let lower = template.to_ascii_lowercase();
            let is_modbus = lower.contains("holding:")
                || lower.contains("input:")
                || lower.contains("coil:")
                || lower.contains("discrete:");
            let is_opcua = lower.starts_with("ns=")
                || ["i=", "s=", "g=", "b="]
                    .iter()
                    .any(|prefix| lower.starts_with(prefix));
            // 纯 OPC UA 型号允许省略 `ns=` 前缀的裸 NodeId（历史兼容）；但一旦型号
            // 声明了其它协议，无冒号地址不再默认按 OPC UA 解释，避免把 s7/eip/fins
            // 等地址误送进 OPC UA 校验器。
            let is_bare_opcua_nodeid =
                has_opcua_profile && !has_non_opcua_profile && !sample.contains(':');
            if is_modbus {
                // 仅在型号声明了通讯档案时才做地址族交叉校验；comm_profiles 为空
                // 是合法的历史形态（rs-iot 运行时以 bind/app_config 为准），不强制补档案。
                if !self.comm_profiles.is_empty() && !has_modbus_profile {
                    return Err(AppError::validation(
                        "tags.addr_template",
                        "modbus address requires a modbus comm profile",
                    ));
                }
                validate_modbus_address(&sample)
                    .map_err(|error| AppError::validation("tags.addr_template", error))?;
            }
            if is_opcua && !self.comm_profiles.is_empty() && !has_opcua_profile {
                return Err(AppError::validation(
                    "tags.addr_template",
                    "OPC UA address requires an opcua comm profile",
                ));
            }
            if is_opcua || is_bare_opcua_nodeid {
                validate_opcua_address(&sample)
                    .map_err(|error| AppError::validation("tags.addr_template", error))?;
            }
        }
        Ok(())
    }
}

impl ModelVersion {
    /// 草稿允许暂存不完整内容，只校验元数据。
    pub fn validate_draft(&self) -> Result<(), AppError> {
        validate_name("label", self.label.as_deref().unwrap_or("x"), 128)?;
        if let Some(compat) = &self.compat {
            if compat.notes.chars().count() > 1024 {
                return Err(AppError::validation(
                    "compat.notes",
                    "length must be <= 1024 characters",
                ));
            }
        }
        Ok(())
    }

    /// 发布前强校验：元数据 + 完整 content。
    pub fn validate(&self) -> Result<(), AppError> {
        self.validate_draft()?;
        if self.revision == 0 {
            return Err(AppError::validation("revision", "must be >= 1"));
        }
        self.content.validate()
    }
}

pub(crate) fn validate_version_id(field: &str, value: &str) -> Result<(), AppError> {
    let valid = !value.is_empty()
        && !value
            .chars()
            .any(|character| character.is_whitespace() || ".{}*,".contains(character));
    if valid {
        Ok(())
    } else {
        Err(AppError::validation(
            field,
            "must be non-empty and contain no whitespace or . * { } ,",
        ))
    }
}

pub const PROTOCOLS: &[&str] = &[
    "modbus-tcp",
    "modbus-rtu",
    "opcua",
    "iec104",
    "iec101",
    "pmu",
    "s7",
    "s7ppi",
    "eip",
    "melsec",
    "fins",
    "dlms",
    "dlt645",
    "soft",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> VersionContent {
        VersionContent {
            params: vec![VersionParam {
                name: "base".to_string(),
                desc: None,
                required: true,
                example: Some("100".to_string()),
            }],
            tags: vec![TagTemplate {
                name: "ua".to_string(),
                semantic: Some("meter.voltage_a".to_string()),
                data_type: "f32".to_string(),
                unit: Some("V".to_string()),
                rw: TagRw::R,
                addr_template: Some("holding:{base}:f32".to_string()),
                props: TagProps {
                    history: true,
                    deadband: Some(0.5),
                },
                desc: None,
                extensions: Extensions::new(),
            }],
            comm_profiles: vec![CommProfile {
                profile_id: "mb-tcp".to_string(),
                protocol: "modbus-tcp".to_string(),
                transport: "tcp".to_string(),
                serial: None,
                addressing: BTreeMap::new(),
                defaults: BTreeMap::new(),
                capabilities: vec!["read".to_string()],
                desc: None,
            }],
        }
    }

    #[test]
    fn valid_content_passes() {
        assert!(content().validate().is_ok());
    }

    #[test]
    fn undeclared_placeholder_is_rejected() {
        let mut value = content();
        value.params.clear();
        assert!(value.validate().is_err());
    }

    #[test]
    fn rtu_requires_serial() {
        let mut value = content();
        value.comm_profiles[0].protocol = "modbus-rtu".to_string();
        value.comm_profiles[0].transport = "rtu".to_string();
        assert!(value.validate().is_err());
    }

    #[test]
    fn duplicate_tag_name_is_rejected() {
        let mut value = content();
        value.tags.push(value.tags[0].clone());
        assert!(value.validate().is_err());
    }

    #[test]
    fn mixed_protocol_model_accepts_non_opcua_address() {
        let mut value = content();
        value.comm_profiles.push(CommProfile {
            profile_id: "ua".to_string(),
            protocol: "opcua".to_string(),
            transport: "tcp".to_string(),
            serial: None,
            addressing: BTreeMap::new(),
            defaults: BTreeMap::new(),
            capabilities: vec!["read".to_string()],
            desc: None,
        });
        value.tags[0].addr_template = Some("s7:DB{base}.DBX0.0".to_string());

        assert!(
            value.validate().is_ok(),
            "an s7 address in a mixed-protocol model must not be validated as OPC UA"
        );
    }
}
