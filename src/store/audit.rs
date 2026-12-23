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
