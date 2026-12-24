use crate::domain::{now_secs, Document, DocumentOwnerType, DocumentType};
use crate::error::AppError;
use crate::store::{audit, tx_execute, tx_fetch_all, tx_fetch_optional, Db, IN_CHUNK_SIZE};

const SELECT: &str = "SELECT doc_id, owner_type, owner_id, doc_type, title, version, lang, uri, checksum, notes, edit_version, created_at, updated_at FROM documents";

#[derive(sqlx::FromRow)]
struct DocumentRow {
    doc_id: String,
    owner_type: String,
    owner_id: String,
    doc_type: String,
    title: String,
    version: Option<String>,
    lang: Option<String>,
    uri: String,
    checksum: Option<String>,
    notes: Option<String>,
    edit_version: i64,
    created_at: i64,
    updated_at: i64,
}

fn from_row(row: DocumentRow) -> Result<(Document, i64), AppError> {
    let owner_type = DocumentOwnerType::parse(&row.owner_type).ok_or_else(|| {
        AppError::Internal(format!("unknown document owner type {:?}", row.owner_type))
    })?;
    let doc_type = DocumentType::parse(&row.doc_type)
        .ok_or_else(|| AppError::Internal(format!("unknown document type {:?}", row.doc_type)))?;
    Ok((
        Document {
            doc_id: row.doc_id,
            owner_type,
            owner_id: row.owner_id,
            doc_type,
            title: row.title,
            version: row.version,
            lang: row.lang,
            uri: row.uri,
            checksum: row.checksum,
            notes: row.notes,
            edit_version: row.edit_version,
            created_at: row.created_at,
            updated_at: row.updated_at,
        },
        row.edit_version,
    ))
}

pub async fn create(db: &Db, document: &Document, actor: &str) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO documents (doc_id, owner_type, owner_id, doc_type, title, version, lang, uri, checksum, notes, edit_version, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        document.doc_id.as_str(),
        document.owner_type.as_str(),
        document.owner_id.as_str(),
        document.doc_type.as_str(),
        document.title.as_str(),
        document.version.as_deref(),
        document.lang.as_deref(),
        document.uri.as_str(),
        document.checksum.as_deref(),
        document.notes.as_deref(),
        document.edit_version,
        document.created_at,
        document.updated_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "document.create",
        "document",
        document.doc_id.as_str(),
        serde_json::json!({
            "owner_type": document.owner_type.as_str(),
            "owner_id": document.owner_id,
            "doc_type": document.doc_type.as_str(),
        }),
    )
    .await?;
    tx.commit().await
}

pub async fn get_versioned(db: &Db, doc_id: &str) -> Result<Option<(Document, i64)>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} WHERE doc_id = $1");
    let row: Option<DocumentRow> = tx_fetch_optional!(&mut tx, &sql, doc_id)?;
    tx.commit().await?;
    row.map(from_row).transpose()
}

pub async fn get(db: &Db, doc_id: &str) -> Result<Option<Document>, AppError> {
    Ok(get_versioned(db, doc_id)
        .await?
        .map(|(document, _)| document))
}

pub async fn list(
    db: &Db,
    owner_type: Option<&str>,
    owner_id: Option<&str>,
    doc_type: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Document>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!(
        "{SELECT} WHERE (CAST($1 AS TEXT) IS NULL OR owner_type = $1) AND (CAST($2 AS TEXT) IS NULL OR owner_id = $2) AND (CAST($3 AS TEXT) IS NULL OR doc_type = $3) ORDER BY created_at, doc_id LIMIT $4 OFFSET $5"
    );
    let rows: Vec<DocumentRow> =
        tx_fetch_all!(&mut tx, &sql, owner_type, owner_id, doc_type, limit, offset)?;
    tx.commit().await?;
    rows.into_iter()
        .map(|row| from_row(row).map(|(document, _)| document))
        .collect()
}

/// 批量读取多个 owner 的资料，供 bundle 编译避免逐型号查询。
pub async fn list_by_owners(
    db: &Db,
    vendor_ids: &[String],
    model_codes: &[String],
    version_ids: &[String],
) -> Result<Vec<Document>, AppError> {
    if vendor_ids.is_empty() && model_codes.is_empty() && version_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut owners: Vec<(&'static str, &str)> = Vec::new();
    for id in vendor_ids {
        owners.push(("vendor", id.as_str()));
    }
    for id in model_codes {
        owners.push(("model", id.as_str()));
    }
    for id in version_ids {
        owners.push(("version", id.as_str()));
    }
    owners.sort_unstable();
    owners.dedup();

    let mut rows = Vec::new();
    for chunk in owners.chunks(IN_CHUNK_SIZE) {
        macro_rules! query_owners {
            ($database:ty, $pool:expr) => {{
                let mut builder = sqlx::QueryBuilder::<$database>::new(SELECT);
                builder.push(" WHERE ");
                let mut clause_count = 0_usize;
                for owner_type in ["vendor", "model", "version"] {
                    let ids: Vec<&str> = chunk
                        .iter()
                        .filter(|(candidate, _)| *candidate == owner_type)
                        .map(|(_, id)| *id)
                        .collect();
                    if ids.is_empty() {
                        continue;
                    }
                    if clause_count > 0 {
                        builder.push(" OR ");
                    }
                    builder
                        .push("(owner_type = '")
                        .push(owner_type)
                        .push("' AND owner_id IN (");
                    {
                        let mut separated = builder.separated(", ");
                        for id in ids {
                            separated.push_bind(id);
                        }
                    }
                    builder.push("))");
                    clause_count += 1;
                }
                builder.push(" ORDER BY owner_type, owner_id, doc_id");
                builder
                    .build_query_as::<DocumentRow>()
                    .fetch_all($pool)
                    .await
                    .map_err(AppError::from)
            }};
        }
        let batch: Vec<DocumentRow> = match db {
            Db::Sqlite(pool) => query_owners!(sqlx::Sqlite, pool),
            Db::Postgres(pool) => query_owners!(sqlx::Postgres, pool),
        }?;
        rows.extend(batch);
    }
    rows.into_iter()
        .map(|row| from_row(row).map(|(document, _)| document))
        .collect()
}

pub async fn update(
    db: &Db,
    document: &Document,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let mut tx = db.begin_write().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE documents SET owner_type = $2, owner_id = $3, doc_type = $4, title = $5, version = $6, lang = $7, uri = $8, checksum = $9, notes = $10, updated_at = $11, edit_version = edit_version + 1 WHERE doc_id = $1 AND edit_version = $12",
        document.doc_id.as_str(),
        document.owner_type.as_str(),
        document.owner_id.as_str(),
        document.doc_type.as_str(),
        document.title.as_str(),
        document.version.as_deref(),
        document.lang.as_deref(),
        document.uri.as_str(),
        document.checksum.as_deref(),
        document.notes.as_deref(),
        document.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "document.update",
        "document",
        document.doc_id.as_str(),
        serde_json::json!({"edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn delete(
    db: &Db,
    doc_id: &str,
    expected_version: i64,
    actor: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE doc_id = $1");
    let row: Option<DocumentRow> = tx_fetch_optional!(&mut tx, &sql, doc_id)?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    if row.edit_version != expected_version {
        return Err(AppError::PreconditionFailed);
    }
    let rows = tx_execute!(
        &mut tx,
        "DELETE FROM documents WHERE doc_id = $1 AND edit_version = $2",
        doc_id,
        expected_version
    )?;
    if rows == 0 {
        return Err(AppError::PreconditionFailed);
    }
    audit::log_tx(
        &mut tx,
        actor,
        "document.delete",
        "document",
        doc_id,
        serde_json::json!({"deleted_at": now_secs()}),
    )
    .await?;
    tx.commit().await
}
