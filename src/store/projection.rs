use crate::domain::content_hash;
use crate::domain::{now_secs, Projection, ProjectionRules, ProjectionStatus};
use crate::error::AppError;
use crate::store::{audit, tx_execute, tx_fetch_all, tx_fetch_optional, Db};

const SELECT: &str = "SELECT name, version, output_schema, rules_json, status, content_hash, edit_version, created_at, updated_at, published_at FROM projections";

#[derive(sqlx::FromRow)]
struct ProjectionRow {
    name: String,
    version: i64,
    output_schema: i64,
    rules_json: String,
    status: String,
    content_hash: Option<String>,
    edit_version: i64,
    created_at: i64,
    updated_at: i64,
    published_at: Option<i64>,
}

fn parse_row(row: ProjectionRow) -> Result<Projection, AppError> {
    let status = ProjectionStatus::parse(&row.status)
        .ok_or_else(|| AppError::Internal(format!("unknown projection status {:?}", row.status)))?;
    let rules: ProjectionRules = serde_json::from_str(&row.rules_json)
        .map_err(|error| AppError::Internal(format!("decode projection rules: {error}")))?;
    if let Some(expected) = &row.content_hash {
        // 与 ModelVersion 一样对**已存储的原始 rules_json** 复核 hash，
        // 不经过 ProjectionRules round-trip，避免领域类型演进造成误报。
        let stored_rules: serde_json::Value =
            serde_json::from_str(&row.rules_json).map_err(|error| {
                AppError::Internal(format!("decode stored projection rules: {error}"))
            })?;
        let actual = content_hash(&serde_json::json!({
            "output_schema": row.output_schema,
            "rules": stored_rules,
        }));
        if &actual != expected {
            return Err(AppError::Internal(format!(
                "stored projection hash mismatch for {}@{}",
                row.name, row.version
            )));
        }
    }
    Ok(Projection {
        name: row.name,
        version: row.version as u64,
        output_schema: row.output_schema as u32,
        rules,
        status,
        content_hash: row.content_hash,
        edit_version: row.edit_version,
        created_at: row.created_at,
        updated_at: row.updated_at,
        published_at: row.published_at,
    })
}

fn rules_json(rules: &ProjectionRules) -> Result<String, AppError> {
    serde_json::to_string(rules)
        .map_err(|error| AppError::Internal(format!("encode projection rules: {error}")))
}

pub async fn create(db: &Db, projection: &Projection, actor: &str) -> Result<(), AppError> {
    let rules = rules_json(&projection.rules)?;
    let mut tx = db.begin_write().await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO projections (name, version, output_schema, rules_json, status, content_hash, edit_version, created_at, updated_at, published_at) VALUES ($1, $2, $3, $4, $5, $6, 1, $7, $8, $9)",
        projection.name.as_str(),
        projection.version as i64,
        i64::from(projection.output_schema),
        rules,
        projection.status.as_str(),
        projection.content_hash.as_deref(),
        projection.created_at,
        projection.updated_at,
        projection.published_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "projection.create",
        "projection",
        &format!("{}@{}", projection.name, projection.version),
        serde_json::json!({"output_schema": projection.output_schema, "status": projection.status.as_str()}),
    )
    .await?;
    tx.commit().await
}

pub async fn get(db: &Db, name: &str, version: u64) -> Result<Option<Projection>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} WHERE name = $1 AND version = $2");
    let row: Option<ProjectionRow> = tx_fetch_optional!(&mut tx, &sql, name, version as i64)?;
    tx.commit().await?;
    row.map(parse_row).transpose()
}

pub async fn list(db: &Db) -> Result<Vec<Projection>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} ORDER BY name, version");
    let rows: Vec<ProjectionRow> = tx_fetch_all!(&mut tx, &sql)?;
    tx.commit().await?;
    rows.into_iter().map(parse_row).collect()
}

pub async fn publish(db: &Db, name: &str, version: u64, actor: &str) -> Result<String, AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE name = $1 AND version = $2");
    let row: Option<ProjectionRow> = tx_fetch_optional!(&mut tx, &sql, name, version as i64)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    if row.status != "draft" {
        return Err(AppError::Immutable(
            "only draft projections can be published".to_string(),
        ));
    }
    let projection = parse_row(row)?;
    projection.validate()?;
    let hash = content_hash(&serde_json::json!({
        "output_schema": projection.output_schema,
        "rules": projection.rules,
    }));
    let now = now_secs();
    // 乐观锁：避免 rules 在读取后被并发编辑时，把基于旧 rules 的 hash
    // 写到新 rules 行上。
    let rows = tx_execute!(
        &mut tx,
        "UPDATE projections SET status = 'published', content_hash = $3, published_at = $4, updated_at = $4 WHERE name = $1 AND version = $2 AND status = 'draft' AND edit_version = $5",
        name,
        version as i64,
        hash.as_str(),
        now,
        projection.edit_version
    )?;
    if rows == 0 {
        return Err(AppError::Conflict(
            "projection was concurrently published or edited".to_string(),
        ));
    }
    audit::log_tx(
        &mut tx,
        actor,
        "projection.publish",
        "projection",
        &format!("{name}@{version}"),
        serde_json::json!({"content_hash": hash}),
    )
    .await?;
    tx.commit().await?;
    Ok(hash)
}

pub async fn update_draft(
    db: &Db,
    projection: &Projection,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let rules = rules_json(&projection.rules)?;
    let mut tx = db.begin_write().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE projections SET output_schema = $3, rules_json = $4, updated_at = $5, edit_version = edit_version + 1 WHERE name = $1 AND version = $2 AND status = 'draft' AND edit_version = $6",
        projection.name.as_str(),
        projection.version as i64,
        i64::from(projection.output_schema),
        rules,
        projection.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "projection.update",
        "projection",
        &format!("{}@{}", projection.name, projection.version),
        serde_json::json!({"edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn delete_draft(
    db: &Db,
    name: &str,
    version: u64,
    expected_edit_version: i64,
    actor: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE name = $1 AND version = $2");
    let row: Option<ProjectionRow> = tx_fetch_optional!(&mut tx, &sql, name, version as i64)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let projection = parse_row(row)?;
    if projection.status != ProjectionStatus::Draft {
        return Err(AppError::Immutable(
            "only draft projections can be deleted".to_string(),
        ));
    }
    if projection.edit_version != expected_edit_version {
        return Err(AppError::PreconditionFailed);
    }
    let rows = tx_execute!(
        &mut tx,
        "DELETE FROM projections WHERE name = $1 AND version = $2 AND status = 'draft' AND edit_version = $3",
        name,
        version as i64,
        expected_edit_version
    )?;
    if rows == 0 {
        return Err(AppError::PreconditionFailed);
    }
    audit::log_tx(
        &mut tx,
        actor,
        "projection.delete",
        "projection",
        &format!("{name}@{version}"),
        serde_json::json!({"edit_version": expected_edit_version}),
    )
    .await?;
    tx.commit().await
}
