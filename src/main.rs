//! device-model-platform CLI。

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context};
use device_model_platform::api::{self, AppState};
use device_model_platform::config::{AppConfig, LogConfig};
use device_model_platform::store::Db;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    match command.as_deref() {
        None | Some("serve") => {
            let mut config_path = PathBuf::from(
                std::env::var("DMP_CONFIG").unwrap_or_else(|_| "config.toml".to_string()),
            );
            while let Some(arg) = args.next() {
                if arg == "--config" {
                    let path = args.next().context("--config requires a path")?;
                    config_path = PathBuf::from(path);
                } else {
                    bail!("unknown argument: {arg}");
                }
            }
            serve(config_path).await
        }
        Some("--version") | Some("-V") => {
            println!(
                "device-model-platform {}",
                device_model_platform::CRATE_VERSION
            );
            Ok(())
        }
        Some(other) => {
            bail!("unknown command: {other}; usage: device-model-platform [serve] [--config PATH]")
        }
    }
}

async fn serve(config_path: PathBuf) -> anyhow::Result<()> {
    let config = AppConfig::load(&config_path)?;
    init_tracing(&config.log);

    let db = Db::connect(&config.db.url, config.db.max_connections).await?;
    db.migrate().await?;

    let state = AppState {
        db,
        config: Arc::new(config.clone()),
        metrics: api::metrics::Metrics::new(),
    };
    let app = api::router(state);
    let listener = tokio::net::TcpListener::bind(&config.server.bind)
        .await
        .with_context(|| format!("bind {}", config.server.bind))?;
    tracing::info!(addr = %listener.local_addr()?, "device-model-platform listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("http server")?;
    Ok(())
}

fn init_tracing(log: &LogConfig) {
    let filter = EnvFilter::try_new(&log.level).unwrap_or_else(|_| EnvFilter::new("info"));
    if log.format == "json" {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to install Ctrl-C handler");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
