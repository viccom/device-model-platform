//! Device-model-platform → rs-iot synchronization core.

use reqwest::{StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::Duration;

/// Bundle envelope schema understood by this synchronizer.
pub const SUPPORTED_BUNDLE_SCHEMA: u64 = 1;

/// Synchronization failure.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// The platform returned a bundle this synchronizer does not understand.
    #[error("invalid bundle: {0}")]
    InvalidBundle(String),
    /// The supplied configuration is invalid.
    #[error("invalid sync configuration: {0}")]
    Config(String),
    /// The remote service returned a non-success HTTP status.
    #[error("{stage} returned HTTP {status}: {body}")]
    Http {
        stage: &'static str,
        status: StatusCode,
        body: String,
    },
    /// The request could not be completed after all attempts.
    #[error("{stage} request failed after {attempts} attempt(s): {source}")]
    Transport {
        stage: &'static str,
        attempts: u32,
        #[source]
        source: reqwest::Error,
    },
    /// The remote service returned an unexpected JSON shape.
    #[error("{stage} returned an invalid response: {message}")]
    InvalidResponse {
        stage: &'static str,
        message: String,
    },
}

/// Configuration for one synchronization run.
#[derive(Clone)]
pub struct SyncConfig {
    pub platform_url: String,
    pub platform_token: String,
    pub projection: String,
    pub models: Option<String>,
    pub vendor: Option<String>,
    pub category: Option<String>,
    pub include_retired: bool,
    pub rsiot_url: String,
    pub rsiot_token: String,
    pub timeout: Duration,
    pub max_retries: u32,
    pub retry_base_delay: Duration,
}

/// Result of a successful synchronization run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SyncSummary {
    pub projection: String,
    pub fetched: usize,
    pub applied: Vec<String>,
    pub skipped: Vec<String>,
}

/// Fetch, validate, and apply one platform bundle.
pub async fn sync(config: &SyncConfig) -> Result<SyncSummary, SyncError> {
    validate_config(config)?;
    let client = reqwest::Client::builder()
        .timeout(config.timeout)
        .user_agent(format!("dmp-sync/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| SyncError::Config(format!("build HTTP client: {error}")))?;

    let mut platform_url = build_endpoint(&config.platform_url, "/api/v1/sync/bundle")?;
    {
        let mut query = platform_url.query_pairs_mut();
        query.append_pair("projection", config.projection.trim());
        if let Some(models) = non_empty(config.models.as_deref()) {
            query.append_pair("models", models);
        }
        if let Some(vendor) = non_empty(config.vendor.as_deref()) {
            query.append_pair("vendor", vendor);
        }
        if let Some(category) = non_empty(config.category.as_deref()) {
            query.append_pair("category", category);
        }
        if config.include_retired {
            query.append_pair("include_retired", "true");
        }
    }

    let platform_token = &config.platform_token;
    let bundle_bytes = send_with_retry(
        "platform",
        config.max_retries,
        config.retry_base_delay,
        || client.get(platform_url.clone()).bearer_auth(platform_token),
    )
    .await?;
    let bundle: Value = serde_json::from_slice(&bundle_bytes)
        .map_err(|error| SyncError::InvalidBundle(format!("parse bundle JSON: {error}")))?;
    let model_ids = validate_bundle(&bundle)?;
    let projection = bundle
        .get("projection")
        .and_then(Value::as_str)
        .ok_or_else(|| SyncError::InvalidBundle("bundle projection is missing".to_string()))?;
    if projection != config.projection.trim() {
        return Err(SyncError::InvalidBundle(format!(
            "bundle projection {projection:?} does not match requested projection {:?}",
            config.projection.trim()
        )));
    }

    let apply_url = build_endpoint(&config.rsiot_url, "/api/v1/sync/apply")?;
    let rsiot_token = &config.rsiot_token;
    let apply_bytes = send_with_retry(
        "rs-iot",
        config.max_retries,
        config.retry_base_delay,
        || {
            client
                .post(apply_url.clone())
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(bundle_bytes.clone())
                .bearer_auth(rsiot_token)
        },
    )
    .await?;
    let report: ApplyReport =
        serde_json::from_slice(&apply_bytes).map_err(|error| SyncError::InvalidResponse {
            stage: "rs-iot",
            message: format!("parse apply response: {error}"),
        })?;
    if !report.conflicts.is_empty() {
        return Err(SyncError::InvalidResponse {
            stage: "rs-iot",
            message: format!(
                "apply reported conflicts: {}",
                serde_json::to_string(&report.conflicts)
                    .unwrap_or_else(|_| "<unprintable>".to_string())
            ),
        });
    }
    let mut covered = std::collections::BTreeSet::new();
    for model_id in report.applied.iter().chain(report.skipped.iter()) {
        if !covered.insert(model_id.clone()) {
            return Err(SyncError::InvalidResponse {
                stage: "rs-iot",
                message: format!("apply report lists model {model_id} more than once"),
            });
        }
    }
    let expected: std::collections::BTreeSet<String> = model_ids.iter().cloned().collect();
    if covered != expected {
        let missing: Vec<&String> = expected.difference(&covered).collect();
        let unexpected: Vec<&String> = covered.difference(&expected).collect();
        return Err(SyncError::InvalidResponse {
            stage: "rs-iot",
            message: format!(
                "apply report does not cover the bundle models (missing: {missing:?}, unexpected: {unexpected:?})"
            ),
        });
    }

    Ok(SyncSummary {
        projection: projection.to_string(),
        fetched: model_ids.len(),
        applied: report.applied,
        skipped: report.skipped,
    })
}

#[derive(Debug, Deserialize)]
struct ApplyReport {
    #[serde(default)]
    applied: Vec<String>,
    #[serde(default)]
    skipped: Vec<String>,
    #[serde(default)]
    conflicts: Vec<Value>,
}

fn validate_config(config: &SyncConfig) -> Result<(), SyncError> {
    if config.platform_token.trim().is_empty() {
        return Err(SyncError::Config(
            "platform_token must not be empty".to_string(),
        ));
    }
    if config.rsiot_token.trim().is_empty() {
        return Err(SyncError::Config(
            "rsiot_token must not be empty".to_string(),
        ));
    }
    let (name, version) = config
        .projection
        .trim()
        .split_once('@')
        .ok_or_else(|| SyncError::Config("projection must be name@version".to_string()))?;
    if name.is_empty()
        || version
            .parse::<u64>()
            .ok()
            .filter(|version| *version > 0)
            .is_none()
    {
        return Err(SyncError::Config(
            "projection must be name@positive-version".to_string(),
        ));
    }
    Ok(())
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn build_endpoint(base: &str, path: &str) -> Result<Url, SyncError> {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(SyncError::Config("URL must not be empty".to_string()));
    }
    let url = Url::parse(&format!("{base}{path}"))
        .map_err(|error| SyncError::Config(format!("parse URL {base:?}: {error}")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(SyncError::Config(format!(
            "URL must be an absolute http(s) URL: {base:?}"
        )));
    }
    Ok(url)
}

async fn send_with_retry<F>(
    stage: &'static str,
    max_retries: u32,
    retry_base_delay: Duration,
    mut make_request: F,
) -> Result<Vec<u8>, SyncError>
where
    F: FnMut() -> reqwest::RequestBuilder,
{
    let max_attempts = max_retries.saturating_add(1);
    let mut attempt = 1;
    loop {
        match make_request().send().await {
            Ok(response) => {
                let status = response.status();
                match response.bytes().await {
                    Ok(bytes) => {
                        if status.is_success() {
                            return Ok(bytes.to_vec());
                        }
                        if is_retryable_status(status) && attempt < max_attempts {
                            wait_before_retry(attempt, retry_base_delay).await;
                            attempt = attempt.saturating_add(1);
                            continue;
                        }
                        return Err(SyncError::Http {
                            stage,
                            status,
                            body: response_body(&bytes),
                        });
                    }
                    Err(_source) if attempt < max_attempts => {
                        wait_before_retry(attempt, retry_base_delay).await;
                        attempt = attempt.saturating_add(1);
                    }
                    Err(source) => {
                        return Err(SyncError::Transport {
                            stage,
                            attempts: attempt,
                            source,
                        });
                    }
                }
            }
            Err(_source) if attempt < max_attempts => {
                wait_before_retry(attempt, retry_base_delay).await;
                attempt = attempt.saturating_add(1);
            }
            Err(source) => {
                return Err(SyncError::Transport {
                    stage,
                    attempts: attempt,
                    source,
                });
            }
        }
    }
}

fn is_retryable_status(status: StatusCode) -> bool {
    status == StatusCode::REQUEST_TIMEOUT
        || status == StatusCode::TOO_MANY_REQUESTS
        || status.is_server_error()
}

async fn wait_before_retry(attempt: u32, base_delay: Duration) {
    if base_delay.is_zero() {
        return;
    }
    let exponent = attempt.saturating_sub(1).min(10);
    let delay = base_delay.saturating_mul(1_u32 << exponent);
    tokio::time::sleep(delay).await;
}

fn response_body(bytes: &[u8]) -> String {
    let body = String::from_utf8_lossy(bytes);
    let mut output: String = body.chars().take(4096).collect();
    if body.chars().count() > 4096 {
        output.push('…');
    }
    output
}

/// Validate a platform bundle before it is sent to rs-iot.
/// 返回 bundle 中按声明顺序排列的 `model_id` 列表，供 apply 报告做集合比对。
pub fn validate_bundle(bundle: &Value) -> Result<Vec<String>, SyncError> {
    let object = bundle
        .as_object()
        .ok_or_else(|| SyncError::InvalidBundle("bundle must be a JSON object".to_string()))?;
    let schema = object
        .get("schema")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            SyncError::InvalidBundle("bundle schema is missing or not an integer".to_string())
        })?;
    if schema != SUPPORTED_BUNDLE_SCHEMA {
        return Err(SyncError::InvalidBundle(format!(
            "unsupported bundle schema {schema}; supported schema is {SUPPORTED_BUNDLE_SCHEMA}"
        )));
    }
    let models = object
        .get("models")
        .and_then(Value::as_array)
        .ok_or_else(|| SyncError::InvalidBundle("bundle models must be an array".to_string()))?;
    let bundle_projection = object
        .get("projection")
        .and_then(Value::as_str)
        .ok_or_else(|| SyncError::InvalidBundle("bundle projection is missing".to_string()))?;
    let mut model_ids = Vec::with_capacity(models.len());
    for model in models {
        verify_model_hash(model)?;
        verify_model_identity(model, bundle_projection)?;
        model_ids.push(
            model
                .get("model_id")
                .and_then(Value::as_str)
                .unwrap_or("<unknown>")
                .to_string(),
        );
    }
    Ok(model_ids)
}

/// Canonical JSON: object keys sorted, arrays kept in order, no extra whitespace.
pub fn canonical_json(value: &Value) -> String {
    let mut output = String::new();
    write_canonical(value, &mut output);
    output
}

fn write_canonical(value: &Value, output: &mut String) {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => output.push_str(&value.to_string()),
        Value::String(value) => {
            output.push_str(&serde_json::to_string(value).expect("string json"));
        }
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_canonical(item, output);
            }
            output.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            output.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(&serde_json::to_string(key).expect("key json"));
                output.push(':');
                write_canonical(&map[*key], output);
            }
            output.push('}');
        }
    }
}

/// Compute the platform content hash for a model JSON value (without provenance).
pub fn content_hash(value: &Value) -> String {
    let digest = Sha256::digest(canonical_json(value).as_bytes());
    let mut output = String::with_capacity(71);
    output.push_str("sha256:");
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn verify_model_hash(model: &Value) -> Result<(), SyncError> {
    let object = model
        .as_object()
        .ok_or_else(|| SyncError::InvalidBundle("each model must be a JSON object".to_string()))?;
    let model_id = object
        .get("model_id")
        .and_then(Value::as_str)
        .unwrap_or("<unknown>");
    let provenance = object
        .get("provenance")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            SyncError::InvalidBundle(format!("model {model_id} is missing provenance"))
        })?;
    let declared = provenance
        .get("content_hash")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            SyncError::InvalidBundle(format!(
                "model {model_id} provenance.content_hash is missing"
            ))
        })?;
    let mut without_provenance = object.clone();
    without_provenance.remove("provenance");
    let actual = content_hash(&Value::Object(without_provenance));
    if actual != declared {
        return Err(SyncError::InvalidBundle(format!(
            "model {model_id} content_hash mismatch: declared {declared}, computed {actual}"
        )));
    }
    Ok(())
}

fn verify_model_identity(model: &Value, bundle_projection: &str) -> Result<(), SyncError> {
    let object = model
        .as_object()
        .ok_or_else(|| SyncError::InvalidBundle("each model must be a JSON object".to_string()))?;
    let model_id = object
        .get("model_id")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            SyncError::InvalidBundle("model_id is missing or not a string".to_string())
        })?;
    let provenance = object
        .get("provenance")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            SyncError::InvalidBundle(format!("model {model_id} is missing provenance"))
        })?;
    let source_id = provenance
        .get("source_id")
        .and_then(Value::as_str)
        .filter(|source_id| !source_id.is_empty() && !source_id.contains('@'))
        .ok_or_else(|| {
            SyncError::InvalidBundle(format!(
                "model {model_id} provenance.source_id is missing or invalid"
            ))
        })?;
    let source_revision = provenance
        .get("source_revision")
        .and_then(Value::as_u64)
        .filter(|revision| *revision > 0)
        .ok_or_else(|| {
            SyncError::InvalidBundle(format!(
                "model {model_id} provenance.source_revision is missing or invalid"
            ))
        })?;
    let expected_id = format!("{source_id}@{source_revision}");
    if model_id != expected_id {
        return Err(SyncError::InvalidBundle(format!(
            "model_id {model_id:?} must equal provenance source_id@source_revision {expected_id:?}"
        )));
    }
    let provenance_projection = provenance
        .get("projection")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            SyncError::InvalidBundle(format!("model {model_id} provenance projection is missing"))
        })?;
    if provenance_projection != bundle_projection {
        return Err(SyncError::InvalidBundle(format!(
            "model {model_id} provenance projection {provenance_projection:?} does not match bundle projection {bundle_projection:?}"
        )));
    }
    Ok(())
}
