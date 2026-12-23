use serde::Serialize;
use serde_json::Value;

use crate::domain::now_secs;
use crate::error::AppError;
use crate::store::{tx_execute, Db, Tx};

pub async fn log_tx(
    tx: &mut Tx<'_>,
    actor: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    detail: Value,
) -> Result<(), AppError> {
    let detail = serde_json::to_string(&detail)
        .map_err(|error| AppError::Internal(format!("audit detail: {error}")))?;
    tx_execute!(
        tx,
        "INSERT INTO audit_log (ts, actor, action, entity_type, entity_id, detail_json) VALUES ($1, $2, $3, $4, $5, $6)",
        now_secs(),
        actor,
        action,
        entity_type,
        entity_id,
        detail
    )?;
    Ok(())
}

pub async fn count(db: &Db) -> Result<i64, AppError> {
    let count = match db {
        Db::Sqlite(pool) => {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM audit_log")
                .fetch_one(pool)
                .await?
        }
        Db::Postgres(pool) => {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM audit_log")
                .fetch_one(pool)
                .await?
        }
    };
    Ok(count)
}

#[derive(Debug, Serialize)]
pub struct AuditRecord {
    pub id: i64,
    pub ts: i64,
    pub actor: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub detail: Value,
}

#[derive(sqlx::FromRow)]
struct AuditRow {
    id: i64,
    ts: i64,
    actor: String,
    action: String,
    entity_type: String,
    entity_id: String,
    detail_json: String,
}

/// 按实体/动作倒序查询审计记录，供 admin 审计面使用。
pub async fn list(
    db: &Db,
    entity_type: Option<&str>,
    entity_id: Option<&str>,
    action: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<AuditRecord>, AppError> {
    let rows: Vec<AuditRow> =
        match db {
            Db::Sqlite(pool) => sqlx::query_as(
                "SELECT id, ts, actor, action, entity_type, entity_id, detail_json FROM audit_log \
                 WHERE (CAST($1 AS TEXT) IS NULL OR entity_type = $1) \
                   AND (CAST($2 AS TEXT) IS NULL OR entity_id = $2) \
                   AND (CAST($3 AS TEXT) IS NULL OR action = $3) \
                 ORDER BY id DESC LIMIT $4 OFFSET $5",
            )
            .bind(entity_type)
            .bind(entity_id)
            .bind(action)
            .bind(limit)
            .bind(offset)
            .fetch_all(pool)
            .await?,
            Db::Postgres(pool) => sqlx::query_as(
                "SELECT id, ts, actor, action, entity_type, entity_id, detail_json FROM audit_log \
                 WHERE (CAST($1 AS TEXT) IS NULL OR entity_type = $1) \
                   AND (CAST($2 AS TEXT) IS NULL OR entity_id = $2) \
                   AND (CAST($3 AS TEXT) IS NULL OR action = $3) \
                 ORDER BY id DESC LIMIT $4 OFFSET $5",
            )
            .bind(entity_type)
            .bind(entity_id)
            .bind(action)
            .bind(limit)
            .bind(offset)
            .fetch_all(pool)
            .await?,
        };
    rows.into_iter()
        .map(|row| {
            let detail = serde_json::from_str(&row.detail_json)
                .map_err(|error| AppError::Internal(format!("decode audit detail: {error}")))?;
            Ok(AuditRecord {
                id: row.id,
                ts: row.ts,
                actor: row.actor,
                action: row.action,
                entity_type: row.entity_type,
                entity_id: row.entity_id,
                detail,
            })
        })
        .collect()
}
