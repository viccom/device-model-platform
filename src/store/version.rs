use std::collections::BTreeMap;

use serde_json::Value;

use crate::domain::{canonical_json, content_hash};
use crate::domain::{now_secs, Compat, ModelVersion, ModelVersionStatus, VersionContent};
use crate::error::AppError;
use crate::store::{audit, tx_execute, tx_fetch_all, tx_fetch_optional, Db, Tx};

const SELECT: &str = "SELECT model_code, revision, label, status, hardware_rev, firmware_range, compat_json, content_json, content_hash, edit_version, created_at, updated_at, published_at, retired_at FROM model_versions";

#[derive(sqlx::FromRow)]
struct VersionRow {
    model_code: String,
    revision: i64,
    label: Option<String>,
    status: String,
    hardware_rev: Option<String>,
    firmware_range: Option<String>,
    compat_json: Option<String>,
    content_json: String,
    content_hash: Option<String>,
    edit_version: i64,
    created_at: i64,
    updated_at: i64,
    published_at: Option<i64>,
    retired_at: Option<i64>,
}

fn parse_row(row: VersionRow) -> Result<ModelVersion, AppError> {
    let status = ModelVersionStatus::parse(&row.status)
        .ok_or_else(|| AppError::Internal(format!("unknown version status {:?}", row.status)))?;
    let compat = row
        .compat_json
        .as_deref()
        .map(serde_json::from_str::<Compat>)
        .transpose()
        .map_err(|error| AppError::Internal(format!("decode version compat: {error}")))?;
    let content: VersionContent = serde_json::from_str(&row.content_json)
        .map_err(|error| AppError::Internal(format!("decode version content: {error}")))?;
    if let Some(expected) = &row.content_hash {
        let actual = content_hash(&stored_content_value(&row.content_json)?);
        if &actual != expected {
            return Err(AppError::Internal(format!(
                "stored content hash mismatch for {}@{}",
                row.model_code, row.revision
            )));
        }
    }
    Ok(ModelVersion {
        model_code: row.model_code,
        revision: row.revision as u64,
        label: row.label,
        status,
        hardware_rev: row.hardware_rev,
        firmware_range: row.firmware_range,
        compat,
        content,
        content_hash: row.content_hash,
        edit_version: row.edit_version,
        created_at: row.created_at,
        updated_at: row.updated_at,
        published_at: row.published_at,
        retired_at: row.retired_at,
    })
}

fn content_json(content: &VersionContent) -> Result<String, AppError> {
    let value = content_value(content)?;
    Ok(canonical_json(&value))
}

/// 对**已存储的 content_json** 复核 hash：不经过 `VersionContent` round-trip，
/// 领域类型的 serde 形态演进不会让已发布版本误报 hash 不符。
fn stored_content_value(content_json: &str) -> Result<Value, AppError> {
    serde_json::from_str(content_json)
        .map_err(|error| AppError::Internal(format!("decode stored content json: {error}")))
}

fn compat_json(compat: Option<&Compat>) -> Result<Option<String>, AppError> {
    compat
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| AppError::Internal(format!("encode version compat: {error}")))
}

fn content_value(content: &VersionContent) -> Result<Value, AppError> {
    serde_json::to_value(content)
        .map_err(|error| AppError::Internal(format!("encode version content value: {error}")))
}

pub async fn model_exists(db: &Db, model_code: &str) -> Result<bool, AppError> {
    let count = match db {
        Db::Sqlite(pool) => {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM device_models WHERE model_code = $1")
                .bind(model_code)
                .fetch_one(pool)
                .await?
        }
        Db::Postgres(pool) => {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM device_models WHERE model_code = $1")
                .bind(model_code)
                .fetch_one(pool)
                .await?
        }
    };
    Ok(count > 0)
}

/// 事务内分配下一个 revision（SQLite BEGIN IMMEDIATE / PG 行锁兜底并发）。
pub async fn create_next_draft(
    db: &Db,
    mut version: ModelVersion,
    actor: &str,
) -> Result<ModelVersion, AppError> {
    let mut tx = db.begin_write().await?;
    if let Tx::Postgres(transaction) = &mut tx {
        sqlx::query("SELECT model_code FROM device_models WHERE model_code = $1 FOR UPDATE")
            .bind(version.model_code.as_str())
            .execute(&mut **transaction)
            .await?;
    }
    let max: Option<i64> = {
        let sql = "SELECT MAX(revision) FROM model_versions WHERE model_code = $1";
        tx_fetch_optional_scalar(&mut tx, sql, version.model_code.as_str()).await?
    };
    version.revision = max.unwrap_or(0) as u64 + 1;
    let content = content_json(&version.content)?;
    let compat = compat_json(version.compat.as_ref())?;
    tx_execute!(
        &mut tx,
        "INSERT INTO model_versions (model_code, revision, label, status, hardware_rev, firmware_range, compat_json, content_json, content_hash, edit_version, created_at, updated_at, published_at, retired_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 1, $10, $11, $12, $13)",
        version.model_code.as_str(),
        version.revision as i64,
        version.label.as_deref(),
        version.status.as_str(),
        version.hardware_rev.as_deref(),
        version.firmware_range.as_deref(),
        compat,
        content,
        version.content_hash.as_deref(),
        version.created_at,
        version.updated_at,
        version.published_at,
        version.retired_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "version.create",
        "model_version",
        &format!("{}@{}", version.model_code, version.revision),
        serde_json::json!({"revision": version.revision, "status": version.status.as_str()}),
    )
    .await?;
    tx.commit().await?;
    Ok(version)
}

async fn tx_fetch_optional_scalar(
    tx: &mut Tx<'_>,
    sql: &str,
    model_code: &str,
) -> Result<Option<i64>, AppError> {
    match tx {
        Tx::Sqlite(transaction) => Ok(sqlx::query_scalar::<_, Option<i64>>(sql)
            .bind(model_code)
            .fetch_one(&mut **transaction)
            .await?),
        Tx::Postgres(transaction) => Ok(sqlx::query_scalar::<_, Option<i64>>(sql)
            .bind(model_code)
            .fetch_one(&mut **transaction)
            .await?),
    }
}

pub async fn get(
    db: &Db,
    model_code: &str,
    revision: u64,
) -> Result<Option<ModelVersion>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} WHERE model_code = $1 AND revision = $2");
    let row: Option<VersionRow> = tx_fetch_optional!(&mut tx, &sql, model_code, revision as i64)?;
    tx.commit().await?;
    row.map(parse_row).transpose()
}

pub async fn list(db: &Db, model_code: &str) -> Result<Vec<ModelVersion>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} WHERE model_code = $1 ORDER BY revision");
    let rows: Vec<VersionRow> = tx_fetch_all!(&mut tx, &sql, model_code)?;
    tx.commit().await?;
    rows.into_iter().map(parse_row).collect()
}

pub async fn latest_published(db: &Db, model_code: &str) -> Result<Option<ModelVersion>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!(
        "{SELECT} WHERE model_code = $1 AND status = 'published' ORDER BY revision DESC LIMIT 1"
    );
    let row: Option<VersionRow> = tx_fetch_optional!(&mut tx, &sql, model_code)?;
    tx.commit().await?;
    row.map(parse_row).transpose()
}

pub async fn latest_published_map(db: &Db) -> Result<BTreeMap<String, u64>, AppError> {
    #[derive(sqlx::FromRow)]
    struct LatestRow {
        model_code: String,
        revision: i64,
    }
    let rows: Vec<LatestRow> = match db {
        Db::Sqlite(pool) => {
            sqlx::query_as("SELECT model_code, MAX(revision) AS revision FROM model_versions WHERE status = 'published' GROUP BY model_code")
                .fetch_all(pool)
                .await?
        }
        Db::Postgres(pool) => {
            sqlx::query_as("SELECT model_code, MAX(revision) AS revision FROM model_versions WHERE status = 'published' GROUP BY model_code")
                .fetch_all(pool)
                .await?
        }
    };
    Ok(rows
        .into_iter()
        .map(|row| (row.model_code, row.revision as u64))
        .collect())
}

/// 每个型号一条最高已发布版本（全量 bundle 编译用，避免逐型号回查）。
pub async fn latest_published_all(db: &Db) -> Result<Vec<ModelVersion>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!(
        "{SELECT} WHERE (model_code, revision) IN \
         (SELECT model_code, MAX(revision) FROM model_versions WHERE status = 'published' GROUP BY model_code) \
         ORDER BY model_code"
    );
    let rows: Vec<VersionRow> = tx_fetch_all!(&mut tx, &sql)?;
    tx.commit().await?;
    rows.into_iter().map(parse_row).collect()
}

pub async fn update_draft(
    db: &Db,
    version: &ModelVersion,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let content = content_json(&version.content)?;
    let compat = compat_json(version.compat.as_ref())?;
    let mut tx = db.begin_write().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE model_versions SET label = $3, hardware_rev = $4, firmware_range = $5, compat_json = $6, content_json = $7, updated_at = $8, edit_version = edit_version + 1 WHERE model_code = $1 AND revision = $2 AND status = 'draft' AND edit_version = $9",
        version.model_code.as_str(),
        version.revision as i64,
        version.label.as_deref(),
        version.hardware_rev.as_deref(),
        version.firmware_range.as_deref(),
        compat,
        content,
        version.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "version.update",
        "model_version",
        &format!("{}@{}", version.model_code, version.revision),
        serde_json::json!({"edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn publish(
    db: &Db,
    model_code: &str,
    revision: u64,
    actor: &str,
) -> Result<String, AppError> {
    let mut tx = db.begin_write().await?;
    let select_sql = format!("{SELECT} WHERE model_code = $1 AND revision = $2");
    let row: Option<VersionRow> =
        tx_fetch_optional!(&mut tx, &select_sql, model_code, revision as i64)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let version = parse_row(row)?;
    if version.status != ModelVersionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft versions can be published".to_string(),
        ));
    }
    version.validate()?;
    let content = content_json(&version.content)?;
    let hash = content_hash(&stored_content_value(&content)?);
    let now = now_secs();
    // 乐观锁：读取后若草稿被并发编辑（edit_version 变化），本次发布必须失败，
    // 避免把旧 content 写回并覆盖另一个编辑者刚提交的内容。
    let rows = tx_execute!(
        &mut tx,
        "UPDATE model_versions SET status = 'published', content_json = $3, content_hash = $4, published_at = $5, updated_at = $5 WHERE model_code = $1 AND revision = $2 AND status = 'draft' AND edit_version = $6",
        model_code,
        revision as i64,
        content,
        hash.as_str(),
        now,
        version.edit_version
    )?;
    if rows == 0 {
        return Err(AppError::Conflict(
            "version is not draft, was already published, or changed during publish".to_string(),
        ));
    }
    rebuild_tag_index(&mut tx, &version).await?;
    audit::log_tx(
        &mut tx,
        actor,
        "version.publish",
        "model_version",
        &format!("{model_code}@{revision}"),
        serde_json::json!({"content_hash": hash}),
    )
    .await?;
    tx.commit().await?;
    Ok(hash)
}

pub async fn retire(db: &Db, model_code: &str, revision: u64, actor: &str) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let now = now_secs();
    let rows = tx_execute!(
        &mut tx,
        "UPDATE model_versions SET status = 'retired', retired_at = $3, updated_at = $3 WHERE model_code = $1 AND revision = $2 AND status = 'published'",
        model_code,
        revision as i64,
        now
    )?;
    if rows == 0 {
        return Err(AppError::Conflict(
            "version is not published or was already retired".to_string(),
        ));
    }
    audit::log_tx(
        &mut tx,
        actor,
        "version.retire",
        "model_version",
        &format!("{model_code}@{revision}"),
        serde_json::json!({"revision": revision}),
    )
    .await?;
    tx.commit().await
}

/// 删除 draft。revision 号从未发布，删除后允许再次分配（消费方不可见）。
pub async fn delete_draft(
    db: &Db,
    model_code: &str,
    revision: u64,
    expected_edit_version: i64,
    actor: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE model_code = $1 AND revision = $2");
    let row: Option<VersionRow> = tx_fetch_optional!(&mut tx, &sql, model_code, revision as i64)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let version = parse_row(row)?;
    if version.status != ModelVersionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft versions can be deleted".to_string(),
        ));
    }
    if version.edit_version != expected_edit_version {
        return Err(AppError::PreconditionFailed);
    }
    let rows = tx_execute!(
        &mut tx,
        "DELETE FROM model_versions WHERE model_code = $1 AND revision = $2 AND status = 'draft' AND edit_version = $3",
        model_code,
        revision as i64,
        expected_edit_version
    )?;
    if rows == 0 {
        return Err(AppError::PreconditionFailed);
    }
    audit::log_tx(
        &mut tx,
        actor,
        "version.delete",
        "model_version",
        &format!("{model_code}@{revision}"),
        serde_json::json!({"edit_version": expected_edit_version}),
    )
    .await?;
    tx.commit().await
}

async fn rebuild_tag_index(tx: &mut Tx<'_>, version: &ModelVersion) -> Result<(), AppError> {
    tx_execute!(
        tx,
        "DELETE FROM tag_index WHERE model_code = $1 AND revision = $2",
        version.model_code.as_str(),
        version.revision as i64
    )?;
    for tag in &version.content.tags {
        tx_execute!(
            tx,
            "INSERT INTO tag_index (model_code, revision, tag_name, semantic, data_type, unit, rw) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            version.model_code.as_str(),
            version.revision as i64,
            tag.name.as_str(),
            tag.semantic.as_deref(),
            tag.data_type.as_str(),
            tag.unit.as_deref(),
            tag.rw.as_str()
        )?;
    }
    Ok(())
}
