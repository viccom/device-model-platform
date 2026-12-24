use std::env;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::AppError;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub db: DbConfig,
    pub auth: AuthConfig,
    #[serde(default)]
    pub log: LogConfig,
    #[serde(default)]
    pub integrations: IntegrationsConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub bind: String,
    /// 对外基址（可选）：设置后 bundle provenance 附带
    /// `source_url = <public_url>/api/v1/models/<model_code>`。
    #[serde(default)]
    pub public_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DbConfig {
    pub url: String,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthConfig {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
    #[serde(default = "default_log_format")]
    pub format: String,
}

/// 兄弟服务基址：仅用于管理台深链互链，平台**不在服务端调用**它们
/// （跨仓集成 ADR：不建跨库外键、不做实时校验）。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IntegrationsConfig {
    /// iot-script-hub 对外基址：型号页据此生成「适用脚本」检索深链。
    /// 留空则前端不渲染外链。
    #[serde(default)]
    pub hub_base_url: Option<String>,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            format: default_log_format(),
        }
    }
}

fn default_max_connections() -> u32 {
    4
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_log_format() -> String {
    "text".to_string()
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self, AppError> {
        let text = fs::read_to_string(path).map_err(|error| {
            AppError::Config(format!("read config {}: {error}", path.display()))
        })?;
        let mut config: AppConfig = toml::from_str(&text).map_err(|error| {
            AppError::Config(format!("parse config {}: {error}", path.display()))
        })?;
        if let Ok(value) = env::var("DMP_DB_URL") {
            if !value.trim().is_empty() {
                config.db.url = value;
            }
        }
        if let Ok(value) = env::var("DMP_TOKEN") {
            if !value.trim().is_empty() {
                config.auth.token = value;
            }
        }
        if let Ok(value) = env::var("DMP_BIND") {
            if !value.trim().is_empty() {
                config.server.bind = value;
            }
        }
        if let Ok(value) = env::var("DMP_PUBLIC_URL") {
            if !value.trim().is_empty() {
                config.server.public_url = Some(value);
            }
        }
        if let Ok(value) = env::var("DMP_LOG") {
            if !value.trim().is_empty() {
                config.log.level = value;
            }
        }
        if let Ok(value) = env::var("DMP_HUB_URL") {
            if !value.trim().is_empty() {
                config.integrations.hub_base_url = Some(value);
            }
        }
        if config.auth.token.trim().is_empty() {
            return Err(AppError::Config("auth.token must not be empty".to_string()));
        }
        if config.db.url.trim().is_empty() {
            return Err(AppError::Config("db.url must not be empty".to_string()));
        }
        config.server.public_url =
            normalize_base_url("server.public_url", config.server.public_url.as_deref())?;
        config.integrations.hub_base_url = normalize_base_url(
            "integrations.hub_base_url",
            config.integrations.hub_base_url.as_deref(),
        )?;
        Ok(config)
    }
}

/// 规范化对外基址：裁掉首尾空白与末尾 `/`，空串归一为 `None`，只接受 http(s)。
///
/// 两个基址字段共用同一套判据：`server.public_url` 会进 bundle provenance，
/// `integrations.hub_base_url` 会进管理台外链，任一被污染都会外溢到消费方。
pub fn normalize_base_url(field: &str, value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let trimmed = raw.trim().trim_end_matches('/').to_string();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let lower = trimmed.to_ascii_lowercase();
    if trimmed
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
        || !(lower.starts_with("http://") || lower.starts_with("https://"))
    {
        return Err(AppError::Config(format!("{field} must be an http(s) URL")));
    }
    Ok(Some(trimmed))
}

#[cfg(test)]
mod tests {
    use super::normalize_base_url;

    #[test]
    fn normalize_trims_slash_and_blank_to_none() {
        assert_eq!(
            normalize_base_url("f", Some("  https://hub.example///  "))
                .unwrap()
                .as_deref(),
            Some("https://hub.example")
        );
        assert_eq!(normalize_base_url("f", Some("   ")).unwrap(), None);
        assert_eq!(normalize_base_url("f", Some("/")).unwrap(), None);
        assert_eq!(normalize_base_url("f", None).unwrap(), None);
    }

    #[test]
    fn normalize_rejects_non_http_and_control_chars() {
        // 外链会被渲染进 href，伪协议必须挡在配置层
        let error = normalize_base_url("integrations.hub_base_url", Some("javascript:alert(1)"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("integrations.hub_base_url"), "{error}");
        assert!(error.contains("http(s)"), "{error}");
        assert!(normalize_base_url("f", Some("http://a b")).is_err());
        assert!(normalize_base_url("f", Some("ftp://a")).is_err());
        assert!(normalize_base_url("f", Some("https://a\u{0}")).is_err());
    }
}
