use std::collections::BTreeMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::api::dto::BundleQuery;
use crate::api::{ApiQuery, AppState};
use crate::domain::{
    now_secs, Category, DeviceModel, ModelVersion, ModelVersionStatus, Projection, Vendor,
};
use crate::error::AppError;
use crate::projection::{compile_bundle_with_context, ProjectionContext};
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
    let mut entries = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    if let Some(requested) = requested {
        for (model_code, revision) in requested {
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
                    continue;
                }
            }
            if let Some(category) = query.category.as_deref() {
                if model.category_id != category {
                    continue;
                }
            }
            if version.status != ModelVersionStatus::Published
                && !(include_retired && version.status == ModelVersionStatus::Retired)
            {
                return Err(AppError::Immutable(
                    "requested version is not published".to_string(),
                ));
            }
            let vendor = vendor::get(&state.db, &model.vendor_id)
                .await?
                .ok_or(AppError::Internal("model vendor missing".to_string()))?;
            let category = category::get(&state.db, &model.category_id)
                .await?
                .ok_or(AppError::Internal("model category missing".to_string()))?;
            if seen.insert(format!("{}@{}", model.model_code, version.revision)) {
                entries.push((model, vendor, category, version));
            }
        }
    } else {
        let models = list_all_active_models(
            &state.db,
            query.vendor.as_deref(),
            query.category.as_deref(),
        )
        .await?;
        for model in models {
            let version = if include_retired {
                version::list(&state.db, &model.model_code)
                    .await?
                    .into_iter()
                    .filter(|version| {
                        version.status == ModelVersionStatus::Published
                            || version.status == ModelVersionStatus::Retired
                    })
                    .max_by_key(|version| version.revision)
            } else {
                version::latest_published(&state.db, &model.model_code).await?
            };
            let Some(version) = version else {
                continue;
            };
            let vendor = vendor::get(&state.db, &model.vendor_id)
                .await?
                .ok_or(AppError::Internal("model vendor missing".to_string()))?;
            let category = category::get(&state.db, &model.category_id)
                .await?
                .ok_or(AppError::Internal("model category missing".to_string()))?;
            if seen.insert(format!("{}@{}", model.model_code, version.revision)) {
                entries.push((model, vendor, category, version));
            }
        }
    }

    let contexts = load_contexts(&state, &projection, &entries).await?;
    let (envelope, _) = compile_bundle_with_context(&projection, &entries, &contexts, now_secs())?;
    Ok(Json(envelope))
}

async fn load_contexts(
    state: &AppState,
    projection: &Projection,
    entries: &[(DeviceModel, Vendor, Category, ModelVersion)],
) -> Result<BTreeMap<String, ProjectionContext>, AppError> {
    let include = projection.rules.include();
    let mut contexts = BTreeMap::new();
    for (model, vendor, _, version) in entries {
        let mut context = ProjectionContext::default();
        if include.business_profile.is_some() || include.business_profiles {
            let profiles =
                business_profile::list(&state.db, &model.model_code, Some("published")).await?;
            if let Some(profile_id) = &include.business_profile {
                let profile = profiles
                    .iter()
                    .find(|profile| profile.profile_id == *profile_id)
                    .cloned()
                    .ok_or_else(|| {
                        AppError::validation(
                            "business_profile",
                            format!(
                                "published business profile {profile_id:?} is not available for model {}",
                                model.model_code
                            ),
                        )
                    })?;
                context.business_profile = Some(profile);
            }
            context.business_profiles = profiles;
        }
        if include.docs {
            let mut documents = Vec::new();
            documents.extend(list_documents(&state.db, "vendor", &vendor.vendor_id).await?);
            documents.extend(list_documents(&state.db, "model", &model.model_code).await?);
            let version_owner = format!("{}@{}", model.model_code, version.revision);
            documents.extend(list_documents(&state.db, "version", &version_owner).await?);
            context.documents = documents;
        }
        contexts.insert(
            format!("{}@{}", model.model_code, version.revision),
            context,
        );
    }
    Ok(contexts)
}

async fn list_documents(
    db: &crate::store::Db,
    owner_type: &str,
    owner_id: &str,
) -> Result<Vec<crate::domain::Document>, AppError> {
    let mut documents = Vec::new();
    let mut offset = 0_i64;
    loop {
        let page = document::list(db, Some(owner_type), Some(owner_id), None, 200, offset).await?;
        let count = page.len();
        documents.extend(page);
        if count < 200 {
            break;
        }
        offset += 200;
    }
    Ok(documents)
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

async fn list_all_active_models(
    db: &crate::store::Db,
    vendor: Option<&str>,
    category: Option<&str>,
) -> Result<Vec<crate::domain::DeviceModel>, AppError> {
    let mut models = Vec::new();
    let mut offset = 0_i64;
    loop {
        let page = model::list(db, vendor, category, Some("active"), None, 200, offset).await?;
        let count = page.len();
        models.extend(page);
        if count < 200 {
            break;
        }
        offset += 200;
    }
    Ok(models)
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
