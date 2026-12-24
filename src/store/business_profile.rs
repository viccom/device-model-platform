use serde::Serialize;

use crate::domain::{now_secs, BusinessProfile, BusinessProfileStatus};
use crate::error::AppError;
use crate::store::{audit, tx_execute, tx_fetch_all, tx_fetch_optional, Db, IN_CHUNK_SIZE};

const SELECT: &str = "SELECT model_code, profile_id, name, select_json, extend_json, status, description, edit_version, created_at, updated_at, published_at FROM business_profiles";

#[derive(sqlx::FromRow)]
struct BusinessProfileRow {
    model_code: String,
    profile_id: String,
    name: String,
    select_json: String,
    extend_json: String,
    status: String,
    description: Option<String>,
    edit_version: i64,
    created_at: i64,
    updated_at: i64,
    published_at: Option<i64>,
}

fn to_json<T: Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value)
        .map_err(|error| AppError::Internal(format!("encode business profile json: {error}")))
}

fn from_row(row: BusinessProfileRow) -> Result<(BusinessProfile, i64), AppError> {
    let status = BusinessProfileStatus::parse(&row.status).ok_or_else(|| {
        AppError::Internal(format!("unknown business profile status {:?}", row.status))
    })?;
    let select = serde_json::from_str(&row.select_json)
        .map_err(|error| AppError::Internal(format!("decode business selectors: {error}")))?;
    let extend = serde_json::from_str(&row.extend_json)
        .map_err(|error| AppError::Internal(format!("decode business fields: {error}")))?;
    Ok((
        BusinessProfile {
            model_code: row.model_code,
            profile_id: row.profile_id,
            name: row.name,
            select,
            extend,
            status,
            desc: row.description,
            edit_version: row.edit_version,
            created_at: row.created_at,
            updated_at: row.updated_at,
            published_at: row.published_at,
        },
        row.edit_version,
    ))
}

pub async fn create(db: &Db, profile: &BusinessProfile, actor: &str) -> Result<(), AppError> {
    let select = to_json(&profile.select)?;
    let extend = to_json(&profile.extend)?;
    let mut tx = db.begin_write().await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO business_profiles (model_code, profile_id, name, select_json, extend_json, status, description, edit_version, created_at, updated_at, published_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        profile.model_code.as_str(),
        profile.profile_id.as_str(),
        profile.name.as_str(),
        select,
        extend,
        profile.status.as_str(),
        profile.desc.as_deref(),
        profile.edit_version,
        profile.created_at,
        profile.updated_at,
        profile.published_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "business_profile.create",
        "business_profile",
        &format!("{}:{}", profile.model_code, profile.profile_id),
        serde_json::json!({"status": profile.status.as_str()}),
    )
    .await?;
    tx.commit().await
}

pub async fn get_versioned(
    db: &Db,
    model_code: &str,
    profile_id: &str,
) -> Result<Option<(BusinessProfile, i64)>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} WHERE model_code = $1 AND profile_id = $2");
    let row: Option<BusinessProfileRow> =
        tx_fetch_optional!(&mut tx, &sql, model_code, profile_id)?;
    tx.commit().await?;
    row.map(from_row).transpose()
}

pub async fn get(
    db: &Db,
    model_code: &str,
    profile_id: &str,
) -> Result<Option<BusinessProfile>, AppError> {
    Ok(get_versioned(db, model_code, profile_id)
        .await?
        .map(|(profile, _)| profile))
}

pub async fn list(
    db: &Db,
    model_code: &str,
    status: Option<&str>,
) -> Result<Vec<BusinessProfile>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!(
        "{SELECT} WHERE model_code = $1 AND (CAST($2 AS TEXT) IS NULL OR status = $2) ORDER BY profile_id"
    );
    let rows: Vec<BusinessProfileRow> = tx_fetch_all!(&mut tx, &sql, model_code, status)?;
    tx.commit().await?;
    rows.into_iter()
        .map(|row| from_row(row).map(|(profile, _)| profile))
        .collect()
}

/// 一次查询批量读取多个型号的已发布 profile，供 bundle 编译避免 N+1。
pub async fn list_published_by_model(
    db: &Db,
    model_codes: &[String],
) -> Result<Vec<BusinessProfile>, AppError> {
    if model_codes.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = Vec::new();
    for chunk in model_codes.chunks(IN_CHUNK_SIZE) {
        macro_rules! query_models {
            ($database:ty, $pool:expr) => {{
                let mut builder = sqlx::QueryBuilder::<$database>::new(SELECT);
                builder.push(" WHERE status = 'published' AND model_code IN (");
                let mut separated = builder.separated(", ");
                for code in chunk {
                    separated.push_bind(code.as_str());
                }
                builder.push(") ORDER BY model_code, profile_id");
                builder
                    .build_query_as::<BusinessProfileRow>()
                    .fetch_all($pool)
                    .await
                    .map_err(AppError::from)
            }};
        }
        let batch: Vec<BusinessProfileRow> = match db {
            Db::Sqlite(pool) => query_models!(sqlx::Sqlite, pool),
            Db::Postgres(pool) => query_models!(sqlx::Postgres, pool),
        }?;
        rows.extend(batch);
    }
    rows.into_iter()
        .map(|row| from_row(row).map(|(profile, _)| profile))
        .collect()
}

pub async fn update_draft(
    db: &Db,
    profile: &BusinessProfile,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let select = to_json(&profile.select)?;
    let extend = to_json(&profile.extend)?;
    let mut tx = db.begin_write().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE business_profiles SET name = $3, select_json = $4, extend_json = $5, description = $6, updated_at = $7, edit_version = edit_version + 1 WHERE model_code = $1 AND profile_id = $2 AND status = 'draft' AND edit_version = $8",
        profile.model_code.as_str(),
        profile.profile_id.as_str(),
        profile.name.as_str(),
        select,
        extend,
        profile.desc.as_deref(),
        profile.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "business_profile.update",
        "business_profile",
        &format!("{}:{}", profile.model_code, profile.profile_id),
        serde_json::json!({"edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn publish(
    db: &Db,
    model_code: &str,
    profile_id: &str,
    actor: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE model_code = $1 AND profile_id = $2");
    let row: Option<BusinessProfileRow> =
        tx_fetch_optional!(&mut tx, &sql, model_code, profile_id)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let (profile, _) = from_row(row)?;
    if profile.status != BusinessProfileStatus::Draft {
        return Err(AppError::Immutable(
            "only draft business profiles can be published".to_string(),
        ));
    }
    profile.validate()?;
    let now = now_secs();
    let rows = tx_execute!(
        &mut tx,
        "UPDATE business_profiles SET status = 'published', published_at = $3, updated_at = $3 WHERE model_code = $1 AND profile_id = $2 AND status = 'draft'",
        model_code,
        profile_id,
        now
    )?;
    if rows == 0 {
        return Err(AppError::Conflict(
            "business profile was concurrently published".to_string(),
        ));
    }
    audit::log_tx(
        &mut tx,
        actor,
        "business_profile.publish",
        "business_profile",
        &format!("{model_code}:{profile_id}"),
        serde_json::json!({"published_at": now}),
    )
    .await?;
    tx.commit().await
}

pub async fn delete_draft(
    db: &Db,
    model_code: &str,
    profile_id: &str,
    expected_version: i64,
    actor: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE model_code = $1 AND profile_id = $2");
    let row: Option<BusinessProfileRow> =
        tx_fetch_optional!(&mut tx, &sql, model_code, profile_id)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let (profile, edit_version) = from_row(row)?;
    if profile.status != BusinessProfileStatus::Draft {
        return Err(AppError::Immutable(
            "only draft business profiles can be deleted".to_string(),
        ));
    }
    if edit_version != expected_version {
        return Err(AppError::PreconditionFailed);
    }
    let rows = tx_execute!(
        &mut tx,
        "DELETE FROM business_profiles WHERE model_code = $1 AND profile_id = $2 AND status = 'draft' AND edit_version = $3",
        model_code,
        profile_id,
        expected_version
    )?;
    if rows == 0 {
        return Err(AppError::PreconditionFailed);
    }
    audit::log_tx(
        &mut tx,
        actor,
        "business_profile.delete",
        "business_profile",
        &format!("{model_code}:{profile_id}"),
        serde_json::json!({"edit_version": expected_version}),
    )
    .await?;
    tx.commit().await
}
