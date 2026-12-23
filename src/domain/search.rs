use serde::{Deserialize, Serialize};

use crate::domain::model::ModelStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchStatus {
    Unique,
    Ambiguous,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchedOn {
    ModelCode,
    ModelNo,
    Identifier,
    Alias,
    Oem,
    Name,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchCandidate {
    pub model_code: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub model_no: String,
    pub name: Option<String>,
    pub status: ModelStatus,
    pub latest_published_revision: Option<u64>,
    pub matched_on: MatchedOn,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub status: SearchStatus,
    pub candidates: Vec<SearchCandidate>,
}

impl SearchResponse {
    pub fn new(total: usize, candidates: Vec<SearchCandidate>) -> Self {
        let status = match total {
            0 => SearchStatus::None,
            1 => SearchStatus::Unique,
            _ => SearchStatus::Ambiguous,
        };
        Self { status, candidates }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_status_uses_total_before_truncation() {
        let candidate = SearchCandidate {
            model_code: "acme-m1".to_string(),
            vendor_id: "acme".to_string(),
            vendor_name: "ACME".to_string(),
            model_no: "M1".to_string(),
            name: Some("三相电表".to_string()),
            status: ModelStatus::Active,
            latest_published_revision: None,
            matched_on: MatchedOn::Name,
            score: 0.5,
        };
        let response = SearchResponse::new(3, vec![candidate]);
        assert_eq!(response.status, SearchStatus::Ambiguous);
        assert_eq!(response.candidates.len(), 1);
    }
}
