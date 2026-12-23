//! 请求 ID：外层中间件生成/透传 `x-request-id`，写入 trace span 与响应头。

use axum::extract::Request;
use axum::http::{header, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use tracing::Instrument;

pub async fn middleware(mut request: Request, next: Next) -> Response {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .filter(|value| is_valid(value))
        .map(str::to_string)
        .unwrap_or_else(generate);
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        request.headers_mut().insert("x-request-id", value);
    }

    let span = tracing::info_span!("request", request_id = %request_id);
    let mut response = next.run(request).instrument(span).await;
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response
            .headers_mut()
            .insert(header::HeaderName::from_static("x-request-id"), value);
    }
    response
}

fn generate() -> String {
    let mut bytes = [0_u8; 16];
    // 随机源失败时退回时间戳，不能因为可观测性 ID 让请求失败。
    if getrandom::getrandom(&mut bytes).is_err() {
        return format!(
            "req_{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        );
    }
    let mut output = String::with_capacity(4 + bytes.len() * 2);
    output.push_str("req_");
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

fn is_valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_id_validation() {
        assert!(is_valid("req_abc-123"));
        assert!(!is_valid(""));
        assert!(!is_valid("bad id"));
        assert!(!is_valid(&"a".repeat(129)));
    }
}
