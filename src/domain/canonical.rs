//! 规范化 JSON 与 content hash 口径（平台唯一权威定义）。
//!
//! 放在 domain 层：`store`（版本发布/读回校验）与 `projection`（bundle 编译）
//! 都要用，若留在 projection 会形成 `store → projection` 的反向依赖。

use serde_json::Value;
use sha2::{Digest, Sha256};

/// 规范化 JSON：对象键字典序、数组保持顺序、无多余空白。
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
            output.push_str(&serde_json::to_string(value).expect("string json"))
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

/// `content_hash = sha256(canonical_json(value))`，前缀 `sha256:`。
pub fn content_hash(value: &Value) -> String {
    let canonical = canonical_json(value);
    let digest = Sha256::digest(canonical.as_bytes());
    format!("sha256:{}", hex(&digest))
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_json_sorts_keys_and_preserves_arrays() {
        let value = json!({"b": 1, "a": [2, {"d": 4, "c": 3}]});
        assert_eq!(canonical_json(&value), r#"{"a":[2,{"c":3,"d":4}],"b":1}"#);
    }

    #[test]
    fn content_hash_is_deterministic() {
        let value = json!({"a": 1, "b": 2});
        assert_eq!(content_hash(&value), content_hash(&json!({"b": 2, "a": 1})));
        assert!(content_hash(&value).starts_with("sha256:"));
    }
}
