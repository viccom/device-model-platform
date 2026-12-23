//! The CLI has a copy of the canonical JSON/hash implementation so it can stay
//! independent of the platform server crate. Lock both implementations together.

use serde_json::json;

#[test]
fn sync_hash_matches_platform_contract() {
    let value = json!({
        "model_id": "acme-dtz341@3",
        "vendor": "ACME",
        "category": "电表",
        "tags": [{"name": "ua", "unit": "V", "props": {"history": true}}],
        "extensions": {"x_scale": 0.1, "x_rank": 1}
    });

    assert_eq!(
        dmp_sync::canonical_json(&value),
        device_model_platform::projection::canonical_json(&value)
    );
    assert_eq!(
        dmp_sync::content_hash(&value),
        device_model_platform::projection::content_hash(&value)
    );
}
