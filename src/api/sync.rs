use std::collections::BTreeMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::dto::BundleQuery;
use crate::api::{ApiQuery, AppState};
use crate::domain::{
    now_secs, Category, DeviceModel, DocumentOwnerType, ModelVersion, ModelVersionStatus,
    Projection, Vendor,
};
use crate::error::AppError;
use crate::projection::{compile_bundle_with_context_and_source_base, ProjectionContext};
use crate::store::{business_profile, category, document, model, projection, vendor, version};

pub fn router() -> Router<AppState> {
    Router::new().route("/sync/bundle", get(bundle))
}

async fn bundle(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<BundleQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let (projection_name, projection_version) = parse_projection(&query.projection)?;
    let projection = projection::get(&state.db, &projection_name, projection_version)
        .await?
        .ok_or(AppError::NotFound)?;
    if projection.status != crate::domain::ProjectionStatus::Published {
        return Err(AppError::Immutable(
            "only published projections can be compiled".to_string(),
        ));
    }

    let requested = parse_models(query.models.as_deref())?;
    let include_retired = query.include_retired.unwrap_or(false);
    let mut pairs = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    if let Some(requested) = requested {
        // 先按 selector 去重，避免重复的 models= 条目触发重复查询；
        // 不同 selector 解析到同一版本的情况仍由下方 `seen` 去重。
        let mut selectors = Vec::new();
        let mut seen_selectors = std::collections::BTreeSet::new();
        for selector in requested {
            if seen_selectors.insert(selector.clone()) {
                selectors.push(selector);
            }
        }
        for (model_code, revision) in selectors {
            let model = model::get(&state.db, &model_code)
                .await?
                .ok_or(AppError::NotFound)?;
            let version = match revision {
                Some(revision) => version::get(&state.db, &model_code, revision)
                    .await?
                    .ok_or(AppError::NotFound)?,
                None if include_retired => latest_available(&state.db, &model_code)
                    .await?
                    .ok_or(AppError::NotFound)?,
                None => version::latest_published(&state.db, &model_code)
                    .await?
                    .ok_or(AppError::NotFound)?,
            };
            if let Some(vendor) = query.vendor.as_deref() {
                if model.vendor_id != vendor {
                    return Err(AppError::validation(
                        "models",
                        format!("model {model_code} does not match vendor filter {vendor:?}"),
                    ));
                }
            }
            if let Some(category) = query.category.as_deref() {
                if model.category_id != category {
                    return Err(AppError::validation(
                        "models",
                        format!("model {model_code} does not match category filter {category:?}"),
                    ));
                }
            }
            if version.status != ModelVersionStatus::Published
                && !(include_retired && version.status == ModelVersionStatus::Retired)
            {
                return Err(AppError::Immutable(
                    "requested version is not published".to_string(),
                ));
            }
            if seen.insert(format!("{}@{}", model.model_code, version.revision)) {
                pairs.push((model, version));
            }
        }
    } else {
        let models = list_all_models(
            &state.db,
            query.vendor.as_deref(),
            query.category.as_deref(),
        )
        .await?;
        if include_retired {
            // 审计/迁移路径：保留逐型号展开（含 retired 的最高版本）。
            for model in models {
                let version = version::list(&state.db, &model.model_code)
                    .await?
                    .into_iter()
                    .filter(|version| {
                        version.status == ModelVersionStatus::Published
                            || version.status == ModelVersionStatus::Retired
                    })
                    .max_by_key(|version| version.revision);
                let Some(version) = version else {
                    continue;
                };
                if seen.insert(format!("{}@{}", model.model_code, version.revision)) {
                    pairs.push((model, version));
                }
            }
        } else {
            // 常规路径：一条批量查询取回每个型号的最高已发布版本。
            let latest = version::latest_published_all(&state.db).await?;
            let mut latest_by_code: std::collections::BTreeMap<String, ModelVersion> = latest
                .into_iter()
                .map(|version| (version.model_code.clone(), version))
                .collect();
            for model in models {
                let Some(version) = latest_by_code.remove(&model.model_code) else {
                    continue;
                };
                if seen.insert(format!("{}@{}", model.model_code, version.revision)) {
                    pairs.push((model, version));
                }
            }
        }
    }

    // vendor / category 各一次批量解析，避免 4N 次回查。
    let vendor_ids: Vec<String> = pairs
        .iter()
        .map(|(model, _)| model.vendor_id.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let category_ids: Vec<String> = pairs
        .iter()
        .map(|(model, _)| model.category_id.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let vendors = vendor::get_by_ids(&state.db, &vendor_ids).await?;
    let categories = category::get_by_ids(&state.db, &category_ids).await?;
    let mut entries = Vec::with_capacity(pairs.len());
    for (model, version) in pairs {
        let vendor = vendors
            .get(&model.vendor_id)
            .ok_or_else(|| AppError::Internal("model vendor missing".to_string()))?;
        let category = categories
            .get(&model.category_id)
            .ok_or_else(|| AppError::Internal("model category missing".to_string()))?;
        entries.push((model, vendor.clone(), category.clone(), version));
    }

    let contexts = load_contexts(&state, &projection, &entries).await?;
    let (envelope, _) = compile_bundle_with_context_and_source_base(
        &projection,
        &entries,
        &contexts,
        now_secs(),
        state.config.server.public_url.as_deref(),
    )?;
    Ok(Json(envelope))
}

async fn load_contexts(
    state: &AppState,
    projection: &Projection,
    entries: &[(DeviceModel, Vendor, Category, ModelVersion)],
) -> Result<BTreeMap<String, ProjectionContext>, AppError> {
    let include = projection.rules.include();
    let model_codes: Vec<String> = entries
        .iter()
        .map(|(model, _, _, _)| model.model_code.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let profiles_by_model = if include.business_profile.is_some() || include.embed_business_profiles
    {
        group_profiles(business_profile::list_published_by_model(&state.db, &model_codes).await?)
    } else {
        BTreeMap::new()
    };
    let documents_by_owner = if include.embed_documents {
        let vendor_ids: Vec<String> = entries
            .iter()
            .map(|(_, vendor, _, _)| vendor.vendor_id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let version_ids: Vec<String> = entries
            .iter()
            .map(|(model, _, _, version)| format!("{}@{}", model.model_code, version.revision))
            .collect();
        group_documents(
            document::list_by_owners(&state.db, &vendor_ids, &model_codes, &version_ids).await?,
        )
    } else {
        BTreeMap::new()
    };

    let mut contexts = BTreeMap::new();
    let mut missing_profiles = Vec::new();
    for (model, vendor, _, version) in entries {
        let model_id = format!("{}@{}", model.model_code, version.revision);
        let mut context = ProjectionContext::default();
        if include.business_profile.is_some() || include.embed_business_profiles {
            let profiles = profiles_by_model
                .get(&model.model_code)
                .cloned()
                .unwrap_or_default();
            if let Some(profile_id) = &include.business_profile {
                match profiles
                    .iter()
                    .find(|profile| profile.profile_id == *profile_id)
                {
                    Some(profile) => context.business_profile = Some(profile.clone()),
                    None => missing_profiles.push(model.model_code.clone()),
                }
            }
            context.business_profiles = profiles;
        }
        if include.embed_documents {
            let mut documents = Vec::new();
            for (owner_type, owner_id) in [
                ("vendor", vendor.vendor_id.as_str()),
                ("model", model.model_code.as_str()),
                ("version", model_id.as_str()),
            ] {
                if let Some(items) = documents_by_owner.get(&(owner_type, owner_id.to_string())) {
                    documents.extend(items.iter().cloned());
                }
            }
            context.documents = documents;
        }
        contexts.insert(model_id, context);
    }
    if !missing_profiles.is_empty() {
        return Err(AppError::validation(
            "business_profile",
            format!(
                "published business profile {:?} is not available for models: {}",
                include.business_profile.as_deref().unwrap_or_default(),
                missing_profiles.join(", ")
            ),
        ));
    }
    Ok(contexts)
}

fn group_profiles(
    profiles: Vec<crate::domain::BusinessProfile>,
) -> BTreeMap<String, Vec<crate::domain::BusinessProfile>> {
    let mut grouped: BTreeMap<String, Vec<crate::domain::BusinessProfile>> = BTreeMap::new();
    for profile in profiles {
        grouped
            .entry(profile.model_code.clone())
            .or_default()
            .push(profile);
    }
    grouped
}

fn group_documents(
    documents: Vec<crate::domain::Document>,
) -> BTreeMap<(&'static str, String), Vec<crate::domain::Document>> {
    let mut grouped: BTreeMap<(&'static str, String), Vec<crate::domain::Document>> =
        BTreeMap::new();
    for document in documents {
        let key = match document.owner_type {
            DocumentOwnerType::Vendor => ("vendor", document.owner_id.clone()),
            DocumentOwnerType::Model => ("model", document.owner_id.clone()),
            DocumentOwnerType::Version => ("version", document.owner_id.clone()),
        };
        grouped.entry(key).or_default().push(document);
    }
    grouped
}

async fn latest_available(
    db: &crate::store::Db,
    model_code: &str,
) -> Result<Option<crate::domain::ModelVersion>, AppError> {
    Ok(version::list(db, model_code)
        .await?
        .into_iter()
        .filter(|version| {
            version.status == ModelVersionStatus::Published
                || version.status == ModelVersionStatus::Retired
        })
        .max_by_key(|version| version.revision))
}

/// 全量 bundle 的型号集：`deprecated` 只是治理标记（不推荐新建设备），
/// 存量设备仍可能 pin 其已发布版本，因此默认保留；版本级 `retired`
/// 才由 `include_retired` 控制是否进入 bundle。
async fn list_all_models(
    db: &crate::store::Db,
    vendor: Option<&str>,
    category: Option<&str>,
) -> Result<Vec<crate::domain::DeviceModel>, AppError> {
    // 单次查询取全量，避免分页循环跨多个读事务导致并发写入时漏/重型号。
    model::list(db, vendor, category, None, None, i64::MAX, 0).await
}

fn parse_projection(value: &str) -> Result<(String, u64), AppError> {
    let (name, version) = value
        .split_once('@')
        .ok_or_else(|| AppError::validation("projection", "expected name@version"))?;
    let version = version
        .parse::<u64>()
        .map_err(|_| AppError::validation("projection", "version must be an integer"))?;
    if version == 0 {
        return Err(AppError::validation("projection", "version must be >= 1"));
    }
    Ok((name.to_string(), version))
}

type ModelSelector = (String, Option<u64>);

fn parse_models(value: Option<&str>) -> Result<Option<Vec<ModelSelector>>, AppError> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let mut models = Vec::new();
    for item in value.split(',') {
        let item = item.trim();
        if item.is_empty() {
            return Err(AppError::validation("models", "empty model selector"));
        }
        if let Some((code, revision)) = item.split_once('@') {
            let revision = revision
                .parse::<u64>()
                .map_err(|_| AppError::validation("models", "revision must be an integer"))?;
            if revision == 0 {
                return Err(AppError::validation("models", "revision must be >= 1"));
            }
            models.push((code.to_string(), Some(revision)));
        } else {
            models.push((item.to_string(), None));
        }
    }
    Ok(Some(models))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_projection_requires_name_and_version() {
        assert_eq!(
            parse_projection("rs-iot-edge@3").expect("projection"),
            ("rs-iot-edge".to_string(), 3)
        );
        assert!(parse_projection("rs-iot-edge").is_err());
        assert!(parse_projection("rs-iot-edge@0").is_err());
    }

    #[test]
    fn parse_models_supports_explicit_and_latest() {
        let models = parse_models(Some("acme-dtz341@3, acme-dtz341b"))
            .expect("models")
            .expect("some");
        assert_eq!(
            models,
            vec![
                ("acme-dtz341".to_string(), Some(3)),
                ("acme-dtz341b".to_string(), None)
            ]
        );
    }
}
