use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::error::AppError;

pub type Extensions = BTreeMap<String, Value>;

pub const DATA_TYPES: &[&str] = &[
    "bool",
    "i16",
    "u16",
    "i32",
    "u32",
    "i64",
    "u64",
    "f32",
    "f64",
    "string",
    "bytes",
    "timestamp",
];

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

pub fn validate_slug(field: &str, value: &str) -> Result<(), AppError> {
    let valid = (2..=64).contains(&value.len())
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_lowercase())
        && value.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::validation(
            field,
            "must match ^[a-z][a-z0-9-]{1,63}$",
        ))
    }
}

pub fn validate_name(field: &str, value: &str, max_chars: usize) -> Result<(), AppError> {
    let length = value.trim().chars().count();
    if length == 0 || length > max_chars {
        return Err(AppError::validation(
            field,
            format!("length must be 1..={max_chars} characters"),
        ));
    }
    Ok(())
}

pub fn validate_non_empty(field: &str, value: &str, max_chars: usize) -> Result<(), AppError> {
    validate_name(field, value, max_chars)
}

pub fn validate_extensions(extensions: &Extensions) -> Result<(), AppError> {
    for key in extensions.keys() {
        let Some(rest) = key.strip_prefix("x_") else {
            return Err(AppError::validation(
                "extensions",
                format!("key {key:?} must start with x_"),
            ));
        };
        if rest.is_empty()
            || !rest
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            return Err(AppError::validation(
                "extensions",
                format!("key {key:?} must match ^x_[A-Za-z0-9_]+$"),
            ));
        }
    }
    Ok(())
}

pub fn validate_semantic_id(field: &str, value: &str) -> Result<(), AppError> {
    let segments: Vec<&str> = value.split('.').collect();
    if segments.len() < 2
        || segments.iter().any(|segment| {
            segment.is_empty()
                || !segment
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_lowercase())
                || !segment.chars().all(|character| {
                    character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
                })
        })
    {
        return Err(AppError::validation(
            field,
            "must be dot-separated lowercase identifiers (e.g. meter.voltage_a)",
        ));
    }
    Ok(())
}

pub fn validate_data_type(field: &str, value: &str) -> Result<(), AppError> {
    if DATA_TYPES.contains(&value) {
        Ok(())
    } else {
        Err(AppError::validation(
            field,
            format!("unsupported data type {value:?}"),
        ))
    }
}

pub fn normalize_key(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut last_separator = true;
    for character in input.trim().chars() {
        let character = if character.is_ascii() {
            character.to_ascii_lowercase()
        } else {
            character
        };
        if character.is_whitespace() || character == '_' || character == '-' {
            if !last_separator {
                output.push('-');
                last_separator = true;
            }
        } else {
            output.push(character);
            last_separator = false;
        }
    }
    while output.ends_with('-') {
        output.pop();
    }
    output
}

/// 模糊检索用归一化：ASCII 小写折叠并忽略空格、`_`、`-`。
pub fn compact_key(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for character in input.trim().chars() {
        let character = if character.is_ascii() {
            character.to_ascii_lowercase()
        } else {
            character
        };
        if character == ' ' || matches!(character, '_' | '-') {
            continue;
        }
        output.push(character);
    }
    output
}

/// 转义 LIKE 通配符；调用方需配合 `ESCAPE '!'` 使用。
pub fn escape_like(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for character in input.chars() {
        if matches!(character, '!' | '%' | '_') {
            output.push('!');
        }
        output.push(character);
    }
    output
}

pub fn like_contains(input: &str) -> String {
    format!("%{}%", escape_like(&compact_key(input)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slug_accepts_expected_shapes() {
        assert!(validate_slug("id", "acme").is_ok());
        assert!(validate_slug("id", "acme-dtz341").is_ok());
        assert!(validate_slug("id", "a1").is_ok());
    }

    #[test]
    fn slug_rejects_invalid_shapes() {
        for value in ["", "A", "acme_dtz", "acme.dtz", "acme dtz", "a"] {
            assert!(validate_slug("id", value).is_err(), "{value:?}");
        }
    }

    #[test]
    fn normalize_key_folds_case_and_separators() {
        assert_eq!(normalize_key("  DTZ_341  "), "dtz-341");
        assert_eq!(normalize_key("ACME -- Meter"), "acme-meter");
        assert_eq!(normalize_key("三相 电表"), "三相-电表");
    }

    #[test]
    fn compact_key_ignores_separators_and_case() {
        assert_eq!(compact_key("  DTZ_341  "), "dtz341");
        assert_eq!(compact_key("DTZ 341"), "dtz341");
        assert_eq!(compact_key("ACME -- Meter"), "acmemeter");
        assert_eq!(compact_key("三相 电表"), "三相电表");
    }

    #[test]
    fn like_contains_escapes_wildcards() {
        assert_eq!(like_contains("%"), "%!%%");
        assert_eq!(like_contains("a_b"), "%ab%");
        assert_eq!(like_contains("a!b"), "%a!!b%");
    }

    #[test]
    fn extensions_require_x_prefix() {
        let mut extensions = Extensions::new();
        extensions.insert("x_scale".to_string(), json!(0.1));
        assert!(validate_extensions(&extensions).is_ok());

        extensions.insert("scale".to_string(), json!(0.1));
        assert!(validate_extensions(&extensions).is_err());
    }
}
