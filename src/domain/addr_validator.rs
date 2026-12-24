//! 地址模板语法与协议校验（纯函数）。

use std::collections::{BTreeMap, BTreeSet};

use crate::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddrTemplateError {
    Malformed(String),
    MissingParam(String),
}

impl std::fmt::Display for AddrTemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(reason) => write!(f, "地址模板格式非法：{reason}"),
            Self::MissingParam(name) => write!(f, "地址模板引用了未声明的参数 {{{name}}}"),
        }
    }
}

impl std::error::Error for AddrTemplateError {}

/// 提取占位符并校验括号、空名、嵌套与 `+N` 偏移语法。
pub fn parse_placeholders(template: &str) -> Result<Vec<String>, AddrTemplateError> {
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| AddrTemplateError::Malformed("占位符未闭合（缺少 '}'）".into()))?;
        let name = &after[..close];
        if name.is_empty() {
            return Err(AddrTemplateError::Malformed("占位符名为空".into()));
        }
        if name.contains('{') {
            return Err(AddrTemplateError::Malformed("占位符嵌套 '{'".into()));
        }
        names.push(name.to_string());
        let tail = &after[close + 1..];
        validate_offset_suffix(tail)?;
        rest = tail;
    }
    if rest.contains('{') {
        return Err(AddrTemplateError::Malformed("占位符未闭合".into()));
    }
    Ok(names)
}

fn validate_offset_suffix(tail: &str) -> Result<(), AddrTemplateError> {
    let bytes = tail.as_bytes();
    if bytes.first() != Some(&b'+') {
        return Ok(());
    }
    let mut end = 1;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 1 {
        return Ok(());
    }
    tail[1..end]
        .parse::<i64>()
        .map_err(|_| AddrTemplateError::Malformed("偏移量超出整数范围".into()))?;
    Ok(())
}

pub fn validate_template(
    field: &str,
    template: &str,
    declared_params: &BTreeSet<&str>,
) -> Result<Vec<String>, AppError> {
    let names = parse_placeholders(template)
        .map_err(|error| AppError::validation(field, error.to_string()))?;
    for name in &names {
        if !declared_params.contains(name.as_str()) {
            return Err(AppError::validation(
                field,
                format!("address template references undeclared param {{{name}}}"),
            ));
        }
    }
    Ok(names)
}

/// 替换模板占位符并应用 `+N` 偏移（与 rs-iot `model::addr` 同口径）。
pub fn resolve(
    template: &str,
    params: &BTreeMap<String, String>,
) -> Result<String, AddrTemplateError> {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        output.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| AddrTemplateError::Malformed("占位符未闭合（缺少 '}'）".into()))?;
        let name = &after[..close];
        if name.is_empty() {
            return Err(AddrTemplateError::Malformed("占位符名为空".into()));
        }
        if name.contains('{') {
            return Err(AddrTemplateError::Malformed("占位符嵌套 '{'".into()));
        }
        let value = params
            .get(name)
            .ok_or_else(|| AddrTemplateError::MissingParam(name.to_string()))?;
        let tail = &after[close + 1..];
        if let Some(digits) = offset_digits(tail) {
            let offset = digits
                .parse::<i64>()
                .map_err(|_| AddrTemplateError::Malformed("偏移量超出整数范围".into()))?;
            let base = value.parse::<i64>().map_err(|_| {
                AddrTemplateError::Malformed(format!("参数 {{{name}}} 非整数，不能施加 +N 偏移"))
            })?;
            let summed = base
                .checked_add(offset)
                .ok_or_else(|| AddrTemplateError::Malformed("偏移结果溢出整数范围".into()))?;
            output.push_str(&summed.to_string());
            rest = &tail[1 + digits.len()..];
        } else {
            output.push_str(value);
            rest = tail;
        }
    }
    output.push_str(rest);
    Ok(output)
}

fn offset_digits(tail: &str) -> Option<&str> {
    let bytes = tail.as_bytes();
    if bytes.first() != Some(&b'+') {
        return None;
    }
    let mut end = 1;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    (end > 1).then_some(&tail[1..end])
}

/// Modbus 地址校验：`<func>:<addr>:<type>[:<byte_order>][:<bit>]`。
pub fn validate_modbus_address(addr: &str) -> Result<(), String> {
    let parts: Vec<&str> = addr.split(':').collect();
    let func = match parts
        .first()
        .copied()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "coil" | "coils" | "fc01" => "coil",
        "discrete" | "discretes" | "discrete_input" | "fc02" => "discrete",
        "holding" | "holdings" | "fc03" => "holding",
        "input" | "inputs" | "fc04" => "input",
        other => return Err(format!("unsupported modbus func '{other}'")),
    };
    let address = parts
        .get(1)
        .ok_or_else(|| "missing modbus address".to_string())?
        .parse::<u16>()
        .map_err(|_| "modbus address must be 0..=65535".to_string())?;
    let data_type = parts
        .get(2)
        .ok_or_else(|| "missing modbus data type".to_string())?
        .to_ascii_lowercase();
    let width = match data_type.as_str() {
        "bool" | "bit" | "i16" | "u16" | "int16" | "uint16" => 1_u32,
        "i32" | "u32" | "f32" | "int32" | "uint32" | "float" | "float32" => 2,
        "f64" | "double" | "float64" => 4,
        other => return Err(format!("unsupported modbus data type '{other}'")),
    };
    match func {
        "coil" | "discrete" if data_type != "bool" => {
            return Err("coil/discrete only accepts bool".to_string());
        }
        "coil" | "discrete" if parts.len() > 3 => {
            return Err("coil/discrete does not accept byte order or bit segments".to_string());
        }
        "holding" | "input" if data_type == "bool" => {
            return Err("holding/input must use bit, not bool".to_string());
        }
        "holding" | "input" if data_type == "bit" => {
            let bit = parts
                .get(3)
                .ok_or_else(|| "bit requires bit number 0..=15".to_string())?
                .parse::<u8>()
                .map_err(|_| "invalid bit number".to_string())?;
            if bit > 15 {
                return Err("bit must be 0..=15".to_string());
            }
            if parts.len() > 4 {
                return Err("bit address has too many segments".to_string());
            }
        }
        "holding" | "input" if matches!(data_type.as_str(), "i16" | "u16" | "int16" | "uint16") => {
            if parts.len() > 3 {
                return Err("16-bit type does not accept byte order".to_string());
            }
        }
        "holding" | "input" => {
            if let Some(order) = parts.get(3) {
                match order.to_ascii_uppercase().as_str() {
                    "ABCD" | "BE" | "BIG" | "CDAB" | "SWAP" | "WORDSWAP" | "BADC" | "BYTESWAP"
                    | "DCBA" | "LE" | "LITTLE" => {}
                    other => return Err(format!("unsupported byte order '{other}'")),
                }
            }
            if parts.len() > 4 {
                return Err("modbus address has too many segments".to_string());
            }
        }
        _ => {}
    }
    let last = u32::from(address) + width - 1;
    if last > u32::from(u16::MAX) {
        return Err(format!(
            "modbus address range overflow: {address}+{width}-1"
        ));
    }
    Ok(())
}

/// OPC UA NodeId 基础校验：支持 `ns=<n>;<type>=<id>` 或裸 NodeId。
pub fn validate_opcua_address(addr: &str) -> Result<(), String> {
    if addr.trim().is_empty() {
        return Err("OPC UA address must not be empty".to_string());
    }
    if let Some(rest) = addr.strip_prefix("ns=") {
        let (ns, node) = rest
            .split_once(';')
            .ok_or_else(|| "OPC UA address must be ns=<n>;<type>=<id>".to_string())?;
        if ns.parse::<u16>().is_err() {
            return Err("OPC UA namespace must be 0..=65535".to_string());
        }
        return validate_node_identifier(node);
    }
    if !addr.contains('=') {
        return Err("OPC UA address must be ns=<n>;<type>=<id> or <type>=<id>".to_string());
    }
    validate_node_identifier(addr)
}

/// 校验 `i=|s=|g=|b=` 标识符段；带/不带 namespace 的 NodeId 共用同一口径。
fn validate_node_identifier(node: &str) -> Result<(), String> {
    let Some((kind, id)) = node.split_once('=') else {
        return Err("OPC UA node id must start with i=, s=, g= or b=".to_string());
    };
    match kind {
        "i" => id
            .parse::<u32>()
            .map(|_| ())
            .map_err(|_| "OPC UA numeric node id must be a u32".to_string()),
        "s" | "g" | "b" if !id.trim().is_empty() => Ok(()),
        "s" | "g" | "b" => Err("OPC UA node id must not be empty".to_string()),
        other => Err(format!("unsupported OPC UA node id type {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_validate_and_extract() {
        assert_eq!(
            parse_placeholders("holding:{base}+10:f32").expect("placeholders"),
            vec!["base".to_string()]
        );
        assert!(parse_placeholders("holding:{base").is_err());
        assert!(parse_placeholders("{}").is_err());
    }

    #[test]
    fn resolve_matches_rs_iot_offset_semantics() {
        let mut params = BTreeMap::new();
        params.insert("base".to_string(), "100".to_string());
        assert_eq!(
            resolve("holding:{base}+2:f32", &params).expect("resolve"),
            "holding:102:f32"
        );
        assert!(resolve("holding:{base}+2:f32", &BTreeMap::new()).is_err());
    }

    #[test]
    fn modbus_and_opcua_validators_reject_bad_shapes() {
        assert!(validate_modbus_address("holding:100:f32").is_ok());
        assert!(validate_modbus_address("holding:65535:f64").is_err());
        assert!(validate_modbus_address("holding:100:bool").is_err());
        assert!(validate_opcua_address("ns=2;s=Points/ua").is_ok());
        assert!(validate_opcua_address("ns=x;s=Points/ua").is_err());
    }

    #[test]
    fn opcua_bare_nodeid_requires_type_prefix() {
        assert!(validate_opcua_address("i=123").is_ok());
        assert!(validate_opcua_address("s=Points/ua").is_ok());
        assert!(validate_opcua_address("b=AQID").is_ok());
        assert!(validate_opcua_address("Points/ua").is_err());
        assert!(validate_opcua_address("i=abc").is_err());
        assert!(validate_opcua_address("s=").is_err());
    }

    #[test]
    fn opcua_namespaced_numeric_nodeid_must_be_u32() {
        assert!(validate_opcua_address("ns=2;i=123").is_ok());
        assert!(validate_opcua_address("ns=2;i=abc").is_err());
        assert!(validate_opcua_address("ns=2;i=").is_err());
    }

    #[test]
    fn opcua_namespaced_string_nodeid_must_not_be_blank() {
        assert!(validate_opcua_address("ns=2;s=Points/ua").is_ok());
        assert!(validate_opcua_address("ns=2;s=").is_err());
        assert!(validate_opcua_address("ns=2;s=   ").is_err());
        assert!(validate_opcua_address("ns=2;g=00000000-0000-0000-0000-000000000000").is_ok());
        assert!(validate_opcua_address("ns=2;g=").is_err());
    }
}
