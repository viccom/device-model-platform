//! Prometheus 文本指标与轻量请求计数（无外部 metrics 依赖）。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;

#[derive(Debug)]
pub struct Metrics {
    started_at: Instant,
    requests_total: AtomicU64,
    in_flight: AtomicU64,
    status_4xx: AtomicU64,
    status_5xx: AtomicU64,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            started_at: Instant::now(),
            requests_total: AtomicU64::new(0),
            in_flight: AtomicU64::new(0),
            status_4xx: AtomicU64::new(0),
            status_5xx: AtomicU64::new(0),
        }
    }
}

impl Metrics {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn request_started(&self) {
        self.requests_total.fetch_add(1, Ordering::Relaxed);
        self.in_flight.fetch_add(1, Ordering::Relaxed);
    }

    fn request_finished(&self, status: StatusCode) {
        self.in_flight.fetch_sub(1, Ordering::Relaxed);
        if status.is_client_error() {
            self.status_4xx.fetch_add(1, Ordering::Relaxed);
        } else if status.is_server_error() {
            self.status_5xx.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// 渲染 Prometheus 文本格式。`ready` 来自 DB readiness 检查。
    pub fn render(&self, ready: bool) -> String {
        format!(
            "# HELP device_model_platform_build_info Build info.\n\
             # TYPE device_model_platform_build_info gauge\n\
             device_model_platform_build_info{{version=\"{version}\"}} 1\n\
             # HELP device_model_platform_uptime_seconds Process uptime in seconds.\n\
             # TYPE device_model_platform_uptime_seconds gauge\n\
             device_model_platform_uptime_seconds {uptime:.3}\n\
             # HELP device_model_platform_ready Readiness (1=ready).\n\
             # TYPE device_model_platform_ready gauge\n\
             device_model_platform_ready {ready}\n\
             # HELP device_model_platform_http_requests_total Total HTTP requests.\n\
             # TYPE device_model_platform_http_requests_total counter\n\
             device_model_platform_http_requests_total {total}\n\
             # HELP device_model_platform_http_requests_in_flight In-flight HTTP requests.\n\
             # TYPE device_model_platform_http_requests_in_flight gauge\n\
             device_model_platform_http_requests_in_flight {in_flight}\n\
             # HELP device_model_platform_http_4xx_total Total 4xx responses.\n\
             # TYPE device_model_platform_http_4xx_total counter\n\
             device_model_platform_http_4xx_total {status_4xx}\n\
             # HELP device_model_platform_http_5xx_total Total 5xx responses.\n\
             # TYPE device_model_platform_http_5xx_total counter\n\
             device_model_platform_http_5xx_total {status_5xx}\n",
            version = env!("CARGO_PKG_VERSION"),
            uptime = self.started_at.elapsed().as_secs_f64(),
            ready = u8::from(ready),
            total = self.requests_total.load(Ordering::Relaxed),
            in_flight = self.in_flight.load(Ordering::Relaxed),
            status_4xx = self.status_4xx.load(Ordering::Relaxed),
            status_5xx = self.status_5xx.load(Ordering::Relaxed),
        )
    }
}

pub async fn track(metrics: Arc<Metrics>, request: Request, next: Next) -> Response {
    metrics.request_started();
    let response = next.run(request).await;
    metrics.request_finished(response.status());
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_counts_requests_and_status_classes() {
        let metrics = Metrics::default();
        metrics.request_started();
        metrics.request_finished(StatusCode::OK);
        metrics.request_started();
        metrics.request_finished(StatusCode::UNAUTHORIZED);
        metrics.request_started();
        metrics.request_finished(StatusCode::INTERNAL_SERVER_ERROR);
        let text = metrics.render(true);
        assert!(text.contains("device_model_platform_http_requests_total 3"));
        assert!(text.contains("device_model_platform_http_requests_in_flight 0"));
        assert!(text.contains("device_model_platform_http_4xx_total 1"));
        assert!(text.contains("device_model_platform_http_5xx_total 1"));
        assert!(text.contains("device_model_platform_ready 1"));
    }
}
