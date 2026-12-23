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
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub bind: String,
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
        if let Ok(value) = env::var("DMP_LOG") {
            if !value.trim().is_empty() {
                config.log.level = value;
            }
        }
        if config.auth.token.trim().is_empty() {
            return Err(AppError::Config("auth.token must not be empty".to_string()));
        }
        if config.db.url.trim().is_empty() {
            return Err(AppError::Config("db.url must not be empty".to_string()));
        }
        Ok(config)
    }
}
