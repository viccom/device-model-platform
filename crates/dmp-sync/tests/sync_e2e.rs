use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};
use tokio::net::TcpListener;

use dmp_sync::{sync, SyncConfig};

const MODEL_HASH: &str = "sha256:db0f10306717d707d64cc15c078220fa2f597847d30195bc80190c8653cdb66b";

fn valid_bundle() -> serde_json::Value {
    json!({
        "schema": 1,
        "projection": "rs-iot-edge@3",
        "generated_at": 1_734_835_200,
        "models": [{
            "model_id": "acme-dtz341@1",
            "vendor": "ACME",
            "model_no": "DTZ341",
            "category": "电表",
            "params": ["base"],
            "tags": [],
            "comm_profiles": [],
            "provenance": {
                "source": "platform",
                "source_id": "acme-dtz341",
                "source_version": "1",
                "source_revision": 1,
                "projection": "rs-iot-edge@3",
                "synced_at": 1_734_835_200,
                "content_hash": MODEL_HASH
            }
        }]
    })
}

#[derive(Clone, Default)]
struct MockState {
    inner: Arc<Mutex<MockInner>>,
}

#[derive(Default)]
struct MockInner {
    default_platform: Vec<u8>,
    default_apply: Vec<u8>,
    platform_replies: VecDeque<MockReply>,
    apply_replies: VecDeque<MockReply>,
    requests: Vec<RecordedRequest>,
}

#[derive(Clone)]
struct MockReply {
    status: StatusCode,
    body: Vec<u8>,
}

#[derive(Clone)]
struct RecordedRequest {
    method: String,
    path: String,
    query: Option<String>,
    authorization: Option<String>,
    body: Vec<u8>,
}

struct MockServer {
    base_url: String,
    state: MockState,
}

impl MockServer {
    async fn start(bundle: Value, apply: Value) -> Self {
        let state = MockState::default();
        {
            let mut inner = state.inner.lock().expect("mock state");
            inner.default_platform = serde_json::to_vec(&bundle).expect("platform json");
            inner.default_apply = serde_json::to_vec(&apply).expect("apply json");
        }
        let app = Router::new()
            .route("/api/v1/sync/bundle", get(mock_platform))
            .route("/api/v1/sync/apply", post(mock_apply))
            .with_state(state.clone());
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock server");
        let address = listener.local_addr().expect("mock address");
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("mock server");
        });
        Self {
            base_url: format!("http://{address}"),
            state,
        }
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.state
            .inner
            .lock()
            .expect("mock state")
            .requests
            .clone()
    }

    fn push_platform(&self, status: StatusCode, body: Value) {
        self.state
            .inner
            .lock()
            .expect("mock state")
            .platform_replies
            .push_back(MockReply {
                status,
                body: serde_json::to_vec(&body).expect("platform reply"),
            });
    }

    fn push_apply(&self, status: StatusCode, body: Value) {
        self.state
            .inner
            .lock()
            .expect("mock state")
            .apply_replies
            .push_back(MockReply {
                status,
                body: serde_json::to_vec(&body).expect("apply reply"),
            });
    }
}

async fn mock_platform(State(state): State<MockState>, headers: HeaderMap, uri: Uri) -> Response {
    let reply = {
        let mut inner = state.inner.lock().expect("mock state");
        record_request(&mut inner, "GET", &uri, &headers, &[]);
        inner.platform_replies.pop_front()
    };
    let reply = reply.unwrap_or_else(|| {
        let inner = state.inner.lock().expect("mock state");
        MockReply {
            status: StatusCode::OK,
            body: inner.default_platform.clone(),
        }
    });
    mock_response(reply)
}

async fn mock_apply(
    State(state): State<MockState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    let reply = {
        let mut inner = state.inner.lock().expect("mock state");
        record_request(&mut inner, "POST", &uri, &headers, &body);
        inner.apply_replies.pop_front()
    };
    let reply = reply.unwrap_or_else(|| {
        let inner = state.inner.lock().expect("mock state");
        MockReply {
            status: StatusCode::OK,
            body: inner.default_apply.clone(),
        }
    });
    mock_response(reply)
}

fn record_request(
    inner: &mut MockInner,
    method: &str,
    uri: &Uri,
    headers: &HeaderMap,
    body: &[u8],
) {
    inner.requests.push(RecordedRequest {
        method: method.to_string(),
        path: uri.path().to_string(),
        query: uri.query().map(str::to_string),
        authorization: headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string),
        body: body.to_vec(),
    });
}

fn mock_response(reply: MockReply) -> Response {
    Response::builder()
        .status(reply.status)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(reply.body))
        .expect("mock response")
}

fn test_config(server: &MockServer) -> SyncConfig {
    config_for(&server.base_url)
}

fn config_for(base_url: &str) -> SyncConfig {
    SyncConfig {
        platform_url: base_url.to_string(),
        platform_token: "platform-token".to_string(),
        projection: "rs-iot-edge@3".to_string(),
        models: Some("acme-dtz341@1".to_string()),
        vendor: None,
        category: None,
        include_retired: false,
        rsiot_url: base_url.to_string(),
        rsiot_token: "rsiot-token".to_string(),
        timeout: Duration::from_secs(5),
        max_retries: 0,
        retry_base_delay: Duration::ZERO,
    }
}

#[test]
fn rejects_unsupported_bundle_schema() {
    let bundle = json!({
        "schema": 2,
        "projection": "rs-iot-edge@3",
        "generated_at": 1,
        "models": []
    });

    let error = dmp_sync::validate_bundle(&bundle).expect_err("schema 2 must be rejected");
    assert!(
        error.to_string().contains("schema"),
        "unexpected error: {error}"
    );
}

#[test]
fn rejects_tampered_model_content_hash() {
    let mut bundle = valid_bundle();
    bundle["models"][0]["vendor"] = json!("Tampered Vendor");

    let error = dmp_sync::validate_bundle(&bundle).expect_err("tampered bundle must be rejected");
    assert!(
        error.to_string().contains("content_hash"),
        "unexpected error: {error}"
    );
}

#[tokio::test]
async fn sync_fetches_validates_and_applies_bundle() {
    let bundle = valid_bundle();
    let server = MockServer::start(
        bundle.clone(),
        json!({"applied": ["acme-dtz341@1"], "skipped": [], "conflicts": []}),
    )
    .await;

    let summary = sync(&test_config(&server)).await.expect("sync succeeds");
    assert_eq!(summary.projection, "rs-iot-edge@3");
    assert_eq!(summary.fetched, 1);
    assert_eq!(summary.applied, vec!["acme-dtz341@1"]);
    assert!(summary.skipped.is_empty());

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    let platform = &requests[0];
    assert_eq!(platform.method, "GET");
    assert_eq!(platform.path, "/api/v1/sync/bundle");
    assert_eq!(
        platform.authorization.as_deref(),
        Some("Bearer platform-token")
    );
    let query_url = reqwest::Url::parse(&format!(
        "http://mock?{}",
        platform.query.as_deref().expect("query")
    ))
    .expect("query url");
    let query: HashMap<String, String> = query_url.query_pairs().into_owned().collect();
    assert_eq!(
        query.get("projection").map(String::as_str),
        Some("rs-iot-edge@3")
    );
    assert_eq!(
        query.get("models").map(String::as_str),
        Some("acme-dtz341@1")
    );

    let apply = &requests[1];
    assert_eq!(apply.method, "POST");
    assert_eq!(apply.path, "/api/v1/sync/apply");
    assert_eq!(apply.authorization.as_deref(), Some("Bearer rsiot-token"));
    assert_eq!(
        apply.body,
        serde_json::to_vec(&bundle).expect("bundle bytes"),
        "the platform bundle must be forwarded byte-for-byte"
    );
    let applied_bundle: Value = serde_json::from_slice(&apply.body).expect("apply body");
    assert_eq!(applied_bundle, bundle);
}

#[tokio::test]
async fn sync_stops_before_apply_when_bundle_schema_is_unknown() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": [], "skipped": [], "conflicts": []}),
    )
    .await;
    server.push_platform(
        StatusCode::OK,
        json!({
            "schema": 2,
            "projection": "rs-iot-edge@3",
            "models": []
        }),
    );
    let mut config = test_config(&server);
    config.max_retries = 3;

    let error = sync(&config).await.expect_err("schema 2 must fail");
    assert!(error.to_string().contains("schema"), "unexpected: {error}");
    let requests = server.requests();
    assert_eq!(
        requests.len(),
        1,
        "invalid bundle must not be retried or applied"
    );
    assert_eq!(requests[0].path, "/api/v1/sync/bundle");
}

#[tokio::test]
async fn sync_stops_before_apply_when_model_hash_is_tampered() {
    let mut tampered = valid_bundle();
    tampered["models"][0]["vendor"] = json!("Tampered Vendor");
    let server = MockServer::start(
        tampered,
        json!({"applied": [], "skipped": [], "conflicts": []}),
    )
    .await;
    let mut config = test_config(&server);
    config.max_retries = 3;

    let error = sync(&config).await.expect_err("tampered hash must fail");
    assert!(
        error.to_string().contains("content_hash"),
        "unexpected: {error}"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "tampered bundle must not be applied");
}

#[tokio::test]
async fn sync_stops_before_apply_when_provenance_projection_mismatches_bundle() {
    let mut inconsistent = valid_bundle();
    inconsistent["models"][0]["provenance"]["projection"] = json!("other-projection@1");
    let server = MockServer::start(
        inconsistent,
        json!({"applied": [], "skipped": [], "conflicts": []}),
    )
    .await;

    let error = sync(&test_config(&server))
        .await
        .expect_err("provenance projection mismatch must fail");
    assert!(
        error.to_string().contains("provenance projection"),
        "unexpected: {error}"
    );
    let requests = server.requests();
    assert_eq!(
        requests.len(),
        1,
        "mismatched provenance must not be applied"
    );
}

#[tokio::test]
async fn sync_stops_before_apply_when_model_id_disagrees_with_provenance_revision() {
    let mut inconsistent = valid_bundle();
    inconsistent["models"][0]["provenance"]["source_revision"] = json!(2);
    let server = MockServer::start(
        inconsistent,
        json!({"applied": [], "skipped": [], "conflicts": []}),
    )
    .await;

    let error = sync(&test_config(&server))
        .await
        .expect_err("model_id/provenance mismatch must fail");
    assert!(
        error.to_string().contains("source_id@source_revision"),
        "unexpected: {error}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn sync_passes_through_idempotent_skipped_models() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": [], "skipped": ["acme-dtz341@1"], "conflicts": []}),
    )
    .await;

    let summary = sync(&test_config(&server)).await.expect("sync succeeds");
    assert!(summary.applied.is_empty());
    assert_eq!(summary.skipped, vec!["acme-dtz341@1"]);
}

#[tokio::test]
async fn sync_fails_when_rsiot_report_does_not_cover_fetched_models() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": [], "skipped": [], "conflicts": []}),
    )
    .await;

    let error = sync(&test_config(&server))
        .await
        .expect_err("an apply report that silently drops models must fail");
    assert!(
        error
            .to_string()
            .contains("does not cover the bundle models"),
        "unexpected: {error}"
    );
}

#[tokio::test]
async fn sync_fails_when_rsiot_report_repeats_a_model() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": ["acme-dtz341@1"], "skipped": ["acme-dtz341@1"], "conflicts": []}),
    )
    .await;

    let error = sync(&test_config(&server))
        .await
        .expect_err("a duplicated report entry must fail");
    assert!(
        error.to_string().contains("more than once"),
        "unexpected: {error}"
    );
}

#[tokio::test]
async fn sync_fails_when_rsiot_report_invents_a_model() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": ["other-model@1"], "skipped": [], "conflicts": []}),
    )
    .await;

    let error = sync(&test_config(&server))
        .await
        .expect_err("an invented model id must fail even when the count matches");
    assert!(
        error
            .to_string()
            .contains("unexpected: [\"other-model@1\"]"),
        "unexpected: {error}"
    );
}

#[tokio::test]
async fn sync_does_not_retry_rsiot_client_errors() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": [], "skipped": [], "conflicts": []}),
    )
    .await;
    server.push_apply(
        StatusCode::CONFLICT,
        json!({"error": {"code": "immutability_violation"}}),
    );
    let mut config = test_config(&server);
    config.max_retries = 3;

    let error = sync(&config).await.expect_err("409 must fail");
    assert!(
        error.to_string().contains("HTTP 409 Conflict"),
        "unexpected: {error}"
    );
    assert!(
        error.to_string().contains("immutability_violation"),
        "unexpected: {error}"
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 2, "4xx must not be retried");
    assert_eq!(requests[1].path, "/api/v1/sync/apply");
}

#[tokio::test]
async fn sync_retries_transient_rsiot_failures_three_times() {
    let server = MockServer::start(
        valid_bundle(),
        json!({"applied": ["acme-dtz341@1"], "skipped": [], "conflicts": []}),
    )
    .await;
    for _ in 0..3 {
        server.push_apply(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error": "temporarily unavailable"}),
        );
    }
    let mut config = test_config(&server);
    config.max_retries = 3;

    let summary = sync(&config).await.expect("fourth attempt succeeds");
    assert_eq!(summary.applied, vec!["acme-dtz341@1"]);
    let requests = server.requests();
    assert_eq!(requests.len(), 5, "one GET plus four POST attempts");
    assert!(requests[1..]
        .iter()
        .all(|request| request.path == "/api/v1/sync/apply"));
}

#[tokio::test]
async fn sync_retries_transport_errors_three_times() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind dropping server");
    let address = listener.local_addr().expect("dropping address");
    let accepted = Arc::new(AtomicUsize::new(0));
    let accepted_by_task = Arc::clone(&accepted);
    let server = tokio::spawn(async move {
        loop {
            let (socket, _) = listener.accept().await.expect("accept");
            accepted_by_task.fetch_add(1, Ordering::SeqCst);
            drop(socket);
        }
    });

    let mut config = config_for(&format!("http://{address}"));
    config.max_retries = 3;
    let error = sync(&config).await.expect_err("transport must fail");
    match error {
        dmp_sync::SyncError::Transport {
            stage, attempts, ..
        } => {
            assert_eq!(stage, "platform");
            assert_eq!(attempts, 4, "initial attempt plus three retries");
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 4);
    server.abort();
}
