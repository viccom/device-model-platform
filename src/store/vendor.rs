use std::collections::BTreeMap;

use serde::Serialize;

use crate::domain::like_contains;
use crate::domain::Vendor;
use crate::error::AppError;
use crate::store::{
    audit, compact_sql, db_fetch_all, db_fetch_optional, tx_execute, Db, IN_CHUNK_SIZE,
};

const SELECT: &str = "SELECT vendor_id, name, aliases_json, description, extensions_json, created_at, updated_at, edit_version FROM vendors";

#[derive(sqlx::FromRow)]
struct VendorRow {
    vendor_id: String,
    name: String,
    aliases_json: String,
    description: Option<String>,
    extensions_json: String,
    created_at: i64,
    updated_at: i64,
    edit_version: i64,
}

fn to_json<T: Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value)
        .map_err(|error| AppError::Internal(format!("encode vendor json: {error}")))
}

fn from_row(row: VendorRow) -> Result<(Vendor, i64), AppError> {
    Ok((
        Vendor {
            vendor_id: row.vendor_id,
            name: row.name,
            aliases: serde_json::from_str(&row.aliases_json)
                .map_err(|error| AppError::Internal(format!("decode vendor aliases: {error}")))?,
            desc: row.description,
            extensions: serde_json::from_str(&row.extensions_json).map_err(|error| {
                AppError::Internal(format!("decode vendor extensions: {error}"))
            })?,
            created_at: row.created_at,
            updated_at: row.updated_at,
        },
        row.edit_version,
    ))
}

async fn get_row(db: &Db, vendor_id: &str) -> Result<Option<VendorRow>, AppError> {
    let sql = format!("{SELECT} WHERE vendor_id = $1");
    db_fetch_optional!(db, &sql, vendor_id)
}

pub async fn create(db: &Db, vendor: &Vendor, actor: &str) -> Result<(), AppError> {
    let aliases = to_json(&vendor.aliases)?;
    let extensions = to_json(&vendor.extensions)?;
    let mut tx = db.begin_write().await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO vendors (vendor_id, name, aliases_json, description, extensions_json, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &vendor.vendor_id,
        &vendor.name,
        aliases,
        vendor.desc.as_deref(),
        extensions,
        vendor.created_at,
        vendor.updated_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "vendor.create",
        "vendor",
        &vendor.vendor_id,
        serde_json::json!({"name": vendor.name}),
    )
    .await?;
    tx.commit().await
}

pub async fn update(
    db: &Db,
    vendor: &Vendor,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let aliases = to_json(&vendor.aliases)?;
    let extensions = to_json(&vendor.extensions)?;
    let mut tx = db.begin_write().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE vendors SET name = $2, aliases_json = $3, description = $4, extensions_json = $5, updated_at = $6, edit_version = edit_version + 1 WHERE vendor_id = $1 AND edit_version = $7",
        &vendor.vendor_id,
        &vendor.name,
        aliases,
        vendor.desc.as_deref(),
        extensions,
        vendor.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "vendor.update",
        "vendor",
        &vendor.vendor_id,
        serde_json::json!({"name": vendor.name, "edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn get(db: &Db, vendor_id: &str) -> Result<Option<Vendor>, AppError> {
    Ok(get_versioned(db, vendor_id)
        .await?
        .map(|(vendor, _)| vendor))
}

pub async fn get_versioned(db: &Db, vendor_id: &str) -> Result<Option<(Vendor, i64)>, AppError> {
    get_row(db, vendor_id).await?.map(from_row).transpose()
}

/// 批量按 ID 解析厂商，供 bundle 编译避免逐型号回查。
pub async fn get_by_ids(
    db: &Db,
    vendor_ids: &[String],
) -> Result<BTreeMap<String, Vendor>, AppError> {
    if vendor_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut rows = Vec::new();
    for chunk in vendor_ids.chunks(IN_CHUNK_SIZE) {
        macro_rules! query_vendors {
            ($database:ty, $pool:expr) => {{
                let mut builder = sqlx::QueryBuilder::<$database>::new(SELECT);
                builder.push(" WHERE vendor_id IN (");
                let mut separated = builder.separated(", ");
                for vendor_id in chunk {
                    separated.push_bind(vendor_id.as_str());
                }
                builder.push(")");
                builder
                    .build_query_as::<VendorRow>()
                    .fetch_all($pool)
                    .await
                    .map_err(AppError::from)
            }};
        }
        let batch: Vec<VendorRow> = match db {
            Db::Sqlite(pool) => query_vendors!(sqlx::Sqlite, pool),
            Db::Postgres(pool) => query_vendors!(sqlx::Postgres, pool),
        }?;
        rows.extend(batch);
    }
    rows.into_iter()
        .map(|row| from_row(row).map(|(vendor, _)| (vendor.vendor_id.clone(), vendor)))
        .collect()
}

pub async fn list(
    db: &Db,
    q: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Vendor>, AppError> {
    let rows: Vec<VendorRow> = match q.map(str::trim).filter(|value| !value.is_empty()) {
        Some(query) => {
            let sql = format!(
                "{SELECT} WHERE {} LIKE $1 ESCAPE '!' ORDER BY name LIMIT $2 OFFSET $3",
                compact_sql("name")
            );
            let pattern = like_contains(query);
            db_fetch_all!(db, &sql, pattern, limit, offset)?
        }
        None => {
            let sql = format!("{SELECT} ORDER BY name LIMIT $1 OFFSET $2");
            db_fetch_all!(db, &sql, limit, offset)?
        }
    };
    rows.into_iter()
        .map(|row| from_row(row).map(|(vendor, _)| vendor))
        .collect()
}
