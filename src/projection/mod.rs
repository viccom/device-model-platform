//! 投影求值、规范化 JSON、content_hash 与 bundle 编译。

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::domain::{
    parse_placeholders, selector_matches, BusinessProfile, BusinessProfileStatus, Category,
    CommProfile, DeviceModel, Document, DocumentOwnerType, ModelVersion, Projection,
    ProjectionRules, TagSelection, TagTemplate, Vendor,
};
use crate::error::AppError;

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

/// 投影编译时按需加载的可选上下文。默认空上下文保持 M2 行为不变。
#[derive(Debug, Clone, Default)]
pub struct ProjectionContext {
    pub business_profile: Option<BusinessProfile>,
    pub business_profiles: Vec<BusinessProfile>,
    pub documents: Vec<Document>,
}

/// 不参与 `content_hash` 的附加信息：资料可变、profile 列表可增长，
/// 因此只能作为 envelope 级 sidecar 下发，不能进入不可变模型 JSON。
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModelAttachments {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub business_profiles: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<Value>,
}

impl ModelAttachments {
    pub fn is_empty(&self) -> bool {
        self.business_profiles.is_empty() && self.documents.is_empty()
    }
}

/// 编译一个版本为 rs-iot 形态的模型（不含 provenance）。
pub fn compile_model(
    model: &DeviceModel,
    vendor: &Vendor,
    category: &Category,
    version: &ModelVersion,
    projection: &Projection,
) -> Result<(Value, String), AppError> {
    let (value, hash, _) = compile_model_with_context(
        model,
        vendor,
        category,
        version,
        projection,
        &ProjectionContext::default(),
    )?;
    Ok((value, hash))
}

/// 编译一个版本，并可选应用 BusinessProfile 与附加文档。
pub fn compile_model_with_context(
    model: &DeviceModel,
    vendor: &Vendor,
    category: &Category,
    version: &ModelVersion,
    projection: &Projection,
    context: &ProjectionContext,
) -> Result<(Value, String, ModelAttachments), AppError> {
    if version.status != crate::domain::ModelVersionStatus::Published
        && version.status != crate::domain::ModelVersionStatus::Retired
    {
        return Err(AppError::Immutable(
            "only published or retired model versions can be compiled".to_string(),
        ));
    }
    if projection.status != crate::domain::ProjectionStatus::Published {
        return Err(AppError::Immutable(
            "only published projections can be compiled".to_string(),
        ));
    }

    let selected_profile = match &projection.rules.include().business_profile {
        Some(profile_id) => {
            let profile = context
                .business_profile
                .as_ref()
                .filter(|profile| {
                    profile.profile_id == *profile_id && profile.model_code == model.model_code
                })
                .ok_or_else(|| {
                    AppError::validation(
                        "rules.business_profile",
                        format!(
                            "published business profile {profile_id:?} is not available for model {}",
                            model.model_code
                        ),
                    )
                })?;
            if profile.status != BusinessProfileStatus::Published {
                return Err(AppError::Immutable(
                    "only published business profiles can be applied".to_string(),
                ));
            }
            Some(profile)
        }
        None => None,
    };
    let selected_tags = select_profile_tags(&version.content.tags, selected_profile)?;
    let mut used_params = BTreeSet::new();
    if selected_profile.is_some() {
        for tag in &selected_tags {
            let Some(template) = &tag.addr_template else {
                continue;
            };
            for name in parse_placeholders(template)
                .map_err(|error| AppError::Internal(format!("parse published address: {error}")))?
            {
                used_params.insert(name);
            }
        }
    }
    let params: Vec<Value> = version
        .content
        .params
        .iter()
        .filter(|param| selected_profile.is_none() || used_params.contains(&param.name))
        .map(|param| Value::String(param.name.clone()))
        .collect();
    let tags = project_tags(&selected_tags, &projection.rules)?;
    let comm_profiles = project_comm_profiles(&version.content.comm_profiles, &projection.rules);

    let mut object = Map::new();
    object.insert(
        "model_id".to_string(),
        Value::String(format!("{}@{}", model.model_code, version.revision)),
    );
    object.insert("vendor".to_string(), Value::String(vendor.name.clone()));
    object.insert(
        "model_no".to_string(),
        Value::String(model.model_no.clone()),
    );
    object.insert("category".to_string(), Value::String(category.name.clone()));
    object.insert("params".to_string(), Value::Array(params));
    object.insert("tags".to_string(), Value::Array(tags));
    object.insert("comm_profiles".to_string(), Value::Array(comm_profiles));
    if let Some(profile) = selected_profile {
        validate_business_fields(profile, &version.content.tags)?;
        if !profile.extend.is_empty() {
            object.insert(
                "business_fields".to_string(),
                serde_json::to_value(&profile.extend).map_err(|error| {
                    AppError::Internal(format!("encode business fields: {error}"))
                })?,
            );
        }
    }
    let mut attachments = ModelAttachments::default();
    if projection.rules.include().embed_business_profiles {
        let mut profiles: Vec<&BusinessProfile> = context
            .business_profiles
            .iter()
            .filter(|profile| {
                profile.model_code == model.model_code
                    && profile.status == BusinessProfileStatus::Published
            })
            .collect();
        profiles.sort_by(|left, right| left.profile_id.cmp(&right.profile_id));
        attachments.business_profiles = profiles
            .iter()
            .map(|profile| profile_attachment(profile))
            .collect::<Result<_, _>>()?;
    }
    if projection.rules.include().embed_documents {
        let mut documents: Vec<&Document> = context
            .documents
            .iter()
            .filter(|document| document_matches(document, vendor, model, version))
            .collect();
        documents.sort_by(|left, right| left.doc_id.cmp(&right.doc_id));
        attachments.documents = documents
            .iter()
            .map(|document| document_attachment(document))
            .collect::<Result<_, _>>()?;
    }
    let value = Value::Object(object);
    let hash = content_hash(&value);
    Ok((value, hash, attachments))
}

fn profile_attachment(profile: &BusinessProfile) -> Result<Value, AppError> {
    let mut value = serde_json::to_value(profile)
        .map_err(|error| AppError::Internal(format!("encode business profile: {error}")))?;
    if let Some(object) = value.as_object_mut() {
        for key in [
            "model_code",
            "edit_version",
            "created_at",
            "updated_at",
            "published_at",
        ] {
            object.remove(key);
        }
    }
    Ok(value)
}

fn document_attachment(document: &Document) -> Result<Value, AppError> {
    let mut value = serde_json::to_value(document)
        .map_err(|error| AppError::Internal(format!("encode document: {error}")))?;
    if let Some(object) = value.as_object_mut() {
        for key in ["edit_version", "created_at", "updated_at"] {
            object.remove(key);
        }
    }
    Ok(value)
}

fn select_profile_tags<'a>(
    tags: &'a [TagTemplate],
    profile: Option<&BusinessProfile>,
) -> Result<Vec<&'a TagTemplate>, AppError> {
    let Some(profile) = profile else {
        return Ok(tags.iter().collect());
    };
    if profile.select.is_empty() || profile.select.iter().any(|selector| selector.trim() == "*") {
        return Ok(tags.iter().collect());
    }

    let mut matched = vec![false; profile.select.len()];
    let mut selected = Vec::new();
    for tag in tags {
        let mut include = false;
        for (index, selector) in profile.select.iter().enumerate() {
            if selector_matches(selector, tag) {
                matched[index] = true;
                include = true;
            }
        }
        if include {
            selected.push(tag);
        }
    }
    if let Some((index, _)) = matched.iter().enumerate().find(|(_, matched)| !**matched) {
        return Err(AppError::validation(
            "business_profile.select",
            format!(
                "selector {:?} matched no tags in this model version",
                profile.select[index]
            ),
        ));
    }
    Ok(selected)
}

fn validate_business_fields(
    profile: &BusinessProfile,
    tags: &[TagTemplate],
) -> Result<(), AppError> {
    for field in &profile.extend {
        for tag in tags {
            if field.name == tag.name {
                return Err(AppError::validation(
                    "business_profile.extend",
                    format!("business field {:?} conflicts with a base tag", field.name),
                ));
            }
            if field.semantic.is_some() && field.semantic == tag.semantic {
                return Err(AppError::validation(
                    "business_profile.extend",
                    format!(
                        "business field {:?} conflicts with a base semantic",
                        field.name
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn document_matches(
    document: &Document,
    vendor: &Vendor,
    model: &DeviceModel,
    version: &ModelVersion,
) -> bool {
    match document.owner_type {
        DocumentOwnerType::Vendor => document.owner_id == vendor.vendor_id,
        DocumentOwnerType::Model => document.owner_id == model.model_code,
        DocumentOwnerType::Version => {
            document.owner_id == format!("{}@{}", model.model_code, version.revision)
        }
    }
}

fn project_tags(tags: &[&TagTemplate], rules: &ProjectionRules) -> Result<Vec<Value>, AppError> {
    let selected: Option<Vec<&str>> = match &rules.include().tags {
        TagSelection::All(_) => None,
        TagSelection::List(values) => Some(values.iter().map(String::as_str).collect()),
    };
    let mut result = Vec::new();
    for tag in tags {
        if let Some(selected) = &selected {
            let included = selected.iter().any(|selector| {
                *selector == "*"
                    || *selector == tag.name
                    || tag
                        .semantic
                        .as_deref()
                        .is_some_and(|semantic| semantic == *selector)
            });
            if !included {
                continue;
            }
        }
        let mut object = Map::new();
        for field in &rules.include().tag_fields {
            match field.as_str() {
                "name" => insert_string(&mut object, "name", &tag.name),
                "semantic" => {
                    insert_optional_string(&mut object, "semantic", tag.semantic.as_deref())
                }
                "data_type" => insert_string(&mut object, "data_type", &tag.data_type),
                "unit" => insert_optional_string(&mut object, "unit", tag.unit.as_deref()),
                "rw" => insert_string(&mut object, "rw", tag.rw.as_str()),
                "addr_template" => {
                    insert_optional_string(&mut object, "addr", tag.addr_template.as_deref())
                }
                "props" => {
                    if tag.props.history || tag.props.deadband.is_some() {
                        object.insert(
                            "props".to_string(),
                            serde_json::to_value(&tag.props).map_err(|error| {
                                AppError::Internal(format!("encode tag props: {error}"))
                            })?,
                        );
                    }
                }
                "desc" => insert_optional_string(&mut object, "desc", tag.desc.as_deref()),
                _ => {}
            }
        }
        for (key, value) in &tag.extensions {
            if extension_selected(&rules.include().extensions, key) {
                object.insert(key.clone(), value.clone());
            }
        }
        result.push(Value::Object(object));
    }
    Ok(result)
}

fn project_comm_profiles(profiles: &[CommProfile], rules: &ProjectionRules) -> Vec<Value> {
    let selected: Option<Vec<&str>> = match &rules.include().comm_profiles {
        crate::domain::projection::CommSelection::All(_) => None,
        crate::domain::projection::CommSelection::List(values) => {
            Some(values.iter().map(String::as_str).collect())
        }
    };
    profiles
        .iter()
        .filter(|profile| {
            selected
                .as_ref()
                .is_none_or(|selected| selected.contains(&profile.profile_id.as_str()))
        })
        .filter_map(|profile| serde_json::to_value(profile).ok())
        .collect()
}

fn extension_selected(patterns: &[String], key: &str) -> bool {
    patterns.iter().any(|pattern| {
        pattern == "x_*"
            || pattern == key
            || pattern
                .strip_suffix('*')
                .is_some_and(|prefix| key.starts_with(prefix))
    })
}

fn insert_string(object: &mut Map<String, Value>, key: &str, value: &str) {
    object.insert(key.to_string(), Value::String(value.to_string()));
}

fn insert_optional_string(object: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        object.insert(key.to_string(), Value::String(value.to_string()));
    }
}

/// 编译一个或多个模型到 bundle envelope。`generated_at` 由调用方提供以保持可测试性。
pub fn compile_bundle(
    projection: &Projection,
    entries: &[(DeviceModel, Vendor, Category, ModelVersion)],
    generated_at: i64,
) -> Result<(Value, Vec<(String, String)>), AppError> {
    compile_bundle_with_context(projection, entries, &BTreeMap::new(), generated_at)
}

/// 编译 bundle，并为每个 `model_code@revision` 提供可选上下文。
pub fn compile_bundle_with_context(
    projection: &Projection,
    entries: &[(DeviceModel, Vendor, Category, ModelVersion)],
    contexts: &BTreeMap<String, ProjectionContext>,
    generated_at: i64,
) -> Result<(Value, Vec<(String, String)>), AppError> {
    compile_bundle_with_context_and_source_base(projection, entries, contexts, generated_at, None)
}

/// 编译 bundle，并在配置了平台对外基址时把 `source_url` 写入 provenance。
pub fn compile_bundle_with_context_and_source_base(
    projection: &Projection,
    entries: &[(DeviceModel, Vendor, Category, ModelVersion)],
    contexts: &BTreeMap<String, ProjectionContext>,
    generated_at: i64,
    source_base: Option<&str>,
) -> Result<(Value, Vec<(String, String)>), AppError> {
    let mut models = Vec::with_capacity(entries.len());
    let mut hashes = Vec::with_capacity(entries.len());
    let mut attachments = Map::new();
    for (model, vendor, category, version) in entries {
        let key = format!("{}@{}", model.model_code, version.revision);
        let context = contexts.get(&key).cloned().unwrap_or_default();
        let (compiled, hash, model_attachments) =
            compile_model_with_context(model, vendor, category, version, projection, &context)?;
        if !model_attachments.is_empty() {
            attachments.insert(
                key.clone(),
                serde_json::to_value(model_attachments)
                    .map_err(|error| AppError::Internal(format!("encode attachments: {error}")))?,
            );
        }
        let mut with_provenance = compiled.clone();
        let object = with_provenance
            .as_object_mut()
            .ok_or_else(|| AppError::Internal("compiled model is not an object".to_string()))?;
        let mut provenance = json!({
            "source": "platform",
            "source_id": model.model_code,
            "source_version": version.label.clone().unwrap_or_else(|| version.revision.to_string()),
            "source_revision": version.revision,
            "projection": format!("{}@{}", projection.name, projection.version),
            "synced_at": generated_at,
            "content_hash": hash,
        });
        if let Some(base) = source_base.map(str::trim).filter(|base| !base.is_empty()) {
            provenance["source_url"] = Value::String(format!(
                "{}/api/v1/models/{}",
                base.trim_end_matches('/'),
                model.model_code
            ));
        }
        object.insert("provenance".to_string(), provenance);
        hashes.push((key, hash));
        models.push(with_provenance);
    }
    let mut envelope = json!({
        "schema": projection.output_schema,
        "projection": format!("{}@{}", projection.name, projection.version),
        "generated_at": generated_at,
        "models": models,
    });
    if !attachments.is_empty() {
        envelope
            .as_object_mut()
            .ok_or_else(|| AppError::Internal("bundle envelope is not an object".to_string()))?
            .insert("attachments".to_string(), Value::Object(attachments));
    }
    Ok((envelope, hashes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::*;
    use std::collections::BTreeMap;

    fn version() -> ModelVersion {
        ModelVersion {
            model_code: "acme-dtz341".to_string(),
            revision: 3,
            label: Some("2024 年款".to_string()),
            status: ModelVersionStatus::Published,
            hardware_rev: None,
            firmware_range: None,
            compat: None,
            content: VersionContent {
                params: vec![VersionParam {
                    name: "base".to_string(),
                    desc: None,
                    required: true,
                    example: Some("100".to_string()),
                }],
                tags: vec![TagTemplate {
                    name: "ua".to_string(),
                    semantic: Some("meter.voltage_a".to_string()),
                    data_type: "f32".to_string(),
                    unit: Some("V".to_string()),
                    rw: TagRw::R,
                    addr_template: Some("holding:{base}:f32".to_string()),
                    props: TagProps {
                        history: true,
                        deadband: Some(0.5),
                    },
                    desc: None,
                    extensions: BTreeMap::from([("x_scale".to_string(), json!(0.1))]),
                }],
                comm_profiles: Vec::new(),
            },
            content_hash: Some("sha256:unused".to_string()),
            edit_version: 1,
            created_at: 1,
            updated_at: 1,
            published_at: Some(1),
            retired_at: None,
        }
    }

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

    #[test]
    fn compile_projects_tag_and_renames_addr() {
        let version = version();
        let model = DeviceModel {
            model_code: "acme-dtz341".to_string(),
            vendor_id: "acme".to_string(),
            category_id: "meter".to_string(),
            model_no: "DTZ341".to_string(),
            name: None,
            desc: None,
            identifiers: Vec::new(),
            aliases: Vec::new(),
            oem_equivalents: Vec::new(),
            doc_refs: Vec::new(),
            status: ModelStatus::Active,
            extensions: BTreeMap::new(),
            created_at: 1,
            updated_at: 1,
        };
        let vendor = Vendor {
            vendor_id: "acme".to_string(),
            name: "ACME".to_string(),
            aliases: Vec::new(),
            desc: None,
            extensions: BTreeMap::new(),
            created_at: 1,
            updated_at: 1,
        };
        let category = Category {
            category_id: "meter".to_string(),
            parent_id: None,
            name: "电表".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: BTreeMap::new(),
            created_at: 1,
            updated_at: 1,
        };
        let projection = Projection {
            name: "rs-iot-edge".to_string(),
            version: 3,
            output_schema: 1,
            rules: ProjectionRules::default(),
            status: ProjectionStatus::Published,
            content_hash: None,
            edit_version: 1,
            created_at: 1,
            updated_at: 1,
            published_at: Some(1),
        };
        let (compiled, hash) =
            compile_model(&model, &vendor, &category, &version, &projection).expect("compile");
        assert_eq!(compiled["model_id"], "acme-dtz341@3");
        assert_eq!(compiled["tags"][0]["addr"], "holding:{base}:f32");
        assert_eq!(compiled["tags"][0]["x_scale"], 0.1);
        assert_eq!(hash, content_hash(&compiled));
    }

    #[test]
    fn compile_is_byte_stable_across_calls() {
        let version = version();
        let model = DeviceModel {
            model_code: "acme-dtz341".to_string(),
            vendor_id: "acme".to_string(),
            category_id: "meter".to_string(),
            model_no: "DTZ341".to_string(),
            name: None,
            desc: None,
            identifiers: Vec::new(),
            aliases: Vec::new(),
            oem_equivalents: Vec::new(),
            doc_refs: Vec::new(),
            status: ModelStatus::Active,
            extensions: BTreeMap::new(),
            created_at: 1,
            updated_at: 1,
        };
        let vendor = Vendor {
            vendor_id: "acme".to_string(),
            name: "ACME".to_string(),
            aliases: Vec::new(),
            desc: None,
            extensions: BTreeMap::new(),
            created_at: 1,
            updated_at: 1,
        };
        let category = Category {
            category_id: "meter".to_string(),
            parent_id: None,
            name: "电表".to_string(),
            desc: None,
            semantic_tags: Vec::new(),
            extensions: BTreeMap::new(),
            created_at: 1,
            updated_at: 1,
        };
        let projection = Projection {
            name: "rs-iot-edge".to_string(),
            version: 3,
            output_schema: 1,
            rules: ProjectionRules::default(),
            status: ProjectionStatus::Published,
            content_hash: None,
            edit_version: 1,
            created_at: 1,
            updated_at: 1,
            published_at: Some(1),
        };
        let (first, first_hash) =
            compile_model(&model, &vendor, &category, &version, &projection).expect("compile");
        let (second, second_hash) =
            compile_model(&model, &vendor, &category, &version, &projection).expect("compile");
        assert_eq!(canonical_json(&first), canonical_json(&second));
        assert_eq!(first_hash, second_hash);
    }
}
