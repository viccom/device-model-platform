use axum::http::header::{ETAG, IF_MATCH};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IfMatch {
    Any,
    Versions(Vec<i64>),
}

pub(crate) fn parse_if_match(headers: &HeaderMap) -> Result<IfMatch, AppError> {
    let raw = headers
        .get(IF_MATCH)
        .ok_or(AppError::PreconditionFailed)?
        .to_str()
        .map_err(|_| AppError::PreconditionFailed)?
        .trim();
    if raw == "*" {
        return Ok(IfMatch::Any);
    }

    let mut versions = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(AppError::PreconditionFailed);
        }
        let value = part
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .unwrap_or(part);
        let version = value
            .parse::<i64>()
            .map_err(|_| AppError::PreconditionFailed)?;
        if version < 1 {
            return Err(AppError::PreconditionFailed);
        }
        versions.push(version);
    }
    if versions.is_empty() {
        return Err(AppError::PreconditionFailed);
    }
    Ok(IfMatch::Versions(versions))
}

pub(crate) fn check_if_match(precondition: &IfMatch, current_version: i64) -> Result<(), AppError> {
    match precondition {
        IfMatch::Any => Ok(()),
        IfMatch::Versions(versions) if versions.contains(&current_version) => Ok(()),
        _ => Err(AppError::PreconditionFailed),
    }
}

pub(crate) fn with_etag<T: Serialize>(
    status: StatusCode,
    body: T,
    version: i64,
) -> Result<Response, AppError> {
    let etag = HeaderValue::from_str(&format!("\"{version}\""))
        .map_err(|error| AppError::Internal(format!("invalid etag: {error}")))?;
    let mut response = (status, Json(body)).into_response();
    response.headers_mut().insert(ETAG, etag);
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(IF_MATCH, HeaderValue::from_static(value));
        headers
    }

    #[test]
    fn parse_if_match_accepts_quoted_and_raw_versions() {
        assert_eq!(
            parse_if_match(&headers("\"3\"")).expect("quoted"),
            IfMatch::Versions(vec![3])
        );
        assert_eq!(
            parse_if_match(&headers("4")).expect("raw"),
            IfMatch::Versions(vec![4])
        );
        assert_eq!(
            parse_if_match(&headers("\"1\", \"2\"")).expect("multiple"),
            IfMatch::Versions(vec![1, 2])
        );
    }

    #[test]
    fn parse_if_match_accepts_wildcard_and_rejects_weak_tags() {
        assert_eq!(
            parse_if_match(&headers("*")).expect("wildcard"),
            IfMatch::Any
        );
        assert!(parse_if_match(&headers("W/\"3\"")).is_err());
        assert!(parse_if_match(&HeaderMap::new()).is_err());
    }

    #[test]
    fn check_if_match_rejects_stale_version() {
        assert!(check_if_match(&IfMatch::Versions(vec![3]), 3).is_ok());
        assert!(check_if_match(&IfMatch::Versions(vec![2]), 3).is_err());
        assert!(check_if_match(&IfMatch::Any, 3).is_ok());
    }

    #[test]
    fn with_etag_sets_strong_etag_header() {
        let response =
            with_etag(StatusCode::OK, serde_json::json!({"ok": true}), 7).expect("response");
        assert_eq!(response.headers().get(ETAG).expect("etag"), "\"7\"");
    }
}
