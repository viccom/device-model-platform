//! `dmp-sync`：拉取平台 bundle、校验并应用到本地 rs-iot。

use std::process::ExitCode;
use std::time::Duration;

use anyhow::{ensure, Context};
use clap::Parser;
use dmp_sync::{sync, SyncConfig};

#[derive(Debug, Parser)]
#[command(
    name = "dmp-sync",
    version,
    about = "Pull a device-model-platform bundle, verify it, and apply it to rs-iot"
)]
struct Cli {
    /// Platform base URL, for example https://models.example.com
    #[arg(long, env = "DMP_SYNC_PLATFORM_URL")]
    platform_url: String,
    /// Platform Bearer token.
    #[arg(
        long,
        env = "DMP_SYNC_PLATFORM_TOKEN",
        value_name = "TOKEN",
        hide_env_values = true
    )]
    platform_token: String,
    /// Named projection to pull, for example rs-iot-edge@3.
    #[arg(long, env = "DMP_SYNC_PROJECTION", default_value = "rs-iot-edge@3")]
    projection: String,
    /// Optional comma-separated model selectors (model_code or model_code@revision).
    #[arg(long, env = "DMP_SYNC_MODELS")]
    models: Option<String>,
    /// Optional vendor filter.
    #[arg(long, env = "DMP_SYNC_VENDOR")]
    vendor: Option<String>,
    /// Optional category filter.
    #[arg(long, env = "DMP_SYNC_CATEGORY")]
    category: Option<String>,
    /// Include retired versions in the requested bundle.
    #[arg(long, env = "DMP_SYNC_INCLUDE_RETIRED")]
    include_retired: bool,
    /// Local rs-iot base URL.
    #[arg(
        long,
        env = "DMP_SYNC_RSIOT_URL",
        default_value = "http://127.0.0.1:8790"
    )]
    rsiot_url: String,
    /// Local rs-iot Bearer token / JWT.
    #[arg(
        long,
        env = "DMP_SYNC_RSIOT_TOKEN",
        value_name = "TOKEN",
        hide_env_values = true
    )]
    rsiot_token: String,
    /// Per-request timeout in seconds.
    #[arg(long, env = "DMP_SYNC_TIMEOUT_SECS", default_value_t = 30)]
    timeout_secs: u64,
    /// Retries after the initial attempt for transport errors, 408, 429, and 5xx.
    #[arg(long, env = "DMP_SYNC_RETRIES", default_value_t = 3)]
    retries: u32,
    /// Base exponential backoff in milliseconds (0 disables sleeping).
    #[arg(long, env = "DMP_SYNC_RETRY_BASE_MS", default_value_t = 250)]
    retry_base_ms: u64,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!(
                "{}",
                serde_json::json!({"status": "error", "error": format!("{error:#}")})
            );
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    ensure!(cli.timeout_secs > 0, "--timeout-secs must be >= 1");
    let config = SyncConfig {
        platform_url: cli.platform_url,
        platform_token: cli.platform_token,
        projection: cli.projection,
        models: cli.models,
        vendor: cli.vendor,
        category: cli.category,
        include_retired: cli.include_retired,
        rsiot_url: cli.rsiot_url,
        rsiot_token: cli.rsiot_token,
        timeout: Duration::from_secs(cli.timeout_secs),
        max_retries: cli.retries,
        retry_base_delay: Duration::from_millis(cli.retry_base_ms),
    };
    let summary = sync(&config).await.context("synchronize device models")?;
    println!("{}", serde_json::to_string(&summary)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_defaults_match_sync_contract() {
        let cli = Cli::try_parse_from([
            "dmp-sync",
            "--platform-url",
            "https://platform.example",
            "--platform-token",
            "platform",
            "--rsiot-token",
            "rsiot",
        ])
        .expect("parse arguments");
        assert_eq!(cli.projection, "rs-iot-edge@3");
        assert_eq!(cli.rsiot_url, "http://127.0.0.1:8790");
        assert_eq!(cli.timeout_secs, 30);
        assert_eq!(cli.retries, 3);
        assert_eq!(cli.retry_base_ms, 250);
        assert!(!cli.include_retired);
    }

    #[test]
    fn cli_requires_both_tokens() {
        let error = Cli::try_parse_from(["dmp-sync", "--platform-url", "https://platform.example"])
            .expect_err("tokens are required");
        assert!(error.to_string().contains("--platform-token"));
    }
}
