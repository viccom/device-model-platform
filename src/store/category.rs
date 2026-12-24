use std::collections::BTreeMap;

use serde::Serialize;

use crate::domain::like_contains;
use crate::domain::Category;
use crate::error::AppError;
use crate::store::{
    audit, compact_sql, db_fetch_all, db_fetch_optional, tx_execute, tx_fetch_all,
    tx_fetch_optional, Db, Tx, IN_CHUNK_SIZE,
};

const SELECT: &str = "SELECT category_id, parent_id, name, description, semantic_tags_json, extensions_json, created_at, updated_at, edit_version FROM categories";

#[derive(sqlx::FromRow)]
struct CategoryRow {
    category_id: String,
    parent_id: Option<String>,
    name: String,
    description: Option<String>,
    semantic_tags_json: String,
    extensions_json: String,
    created_at: i64,
    updated_at: i64,
    edit_version: i64,
}

fn to_json<T: Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value)
        .map_err(|error| AppError::Internal(format!("encode category json: {error}")))
}

fn from_row(row: CategoryRow) -> Result<(Category, i64), AppError> {
    Ok((
        Category {
            category_id: row.category_id,
            parent_id: row.parent_id,
            name: row.name,
            desc: row.description,
            semantic_tags: serde_json::from_str(&row.semantic_tags_json).map_err(|error| {
                AppError::Internal(format!("decode category semantic tags: {error}"))
            })?,
            extensions: serde_json::from_str(&row.extensions_json).map_err(|error| {
                AppError::Internal(format!("decode category extensions: {error}"))
            })?,
            created_at: row.created_at,
            updated_at: row.updated_at,
        },
        row.edit_version,
    ))
}

#[derive(sqlx::FromRow)]
struct ParentRow {
    category_id: String,
    parent_id: Option<String>,
}

#[derive(sqlx::FromRow)]
struct VersionRow {
    edit_version: i64,
}

async fn get_row(db: &Db, category_id: &str) -> Result<Option<CategoryRow>, AppError> {
    let sql = format!("{SELECT} WHERE category_id = $1");
    db_fetch_optional!(db, &sql, category_id)
}

async fn lock_categories(tx: &mut Tx<'_>) -> Result<(), AppError> {
    if let Tx::Postgres(transaction) = tx {
        sqlx::query("SELECT category_id FROM categories ORDER BY category_id FOR UPDATE")
            .execute(&mut **transaction)
            .await?;
    }
    Ok(())
}

async fn check_tree_tx(
    tx: &mut Tx<'_>,
    category_id: &str,
    proposed_parent: Option<&str>,
    is_new: bool,
) -> Result<(), AppError> {
    let rows: Vec<ParentRow> = tx_fetch_all!(tx, "SELECT category_id, parent_id FROM categories")?;
    let mut parents: BTreeMap<String, Option<String>> = rows
        .into_iter()
        .map(|row| (row.category_id, row.parent_id))
        .collect();
    if let Some(parent_id) = proposed_parent {
        if !parents.contains_key(parent_id) {
            return Err(AppError::validation(
                "parent_id",
                "parent category does not exist",
            ));
        }
    }
    if is_new {
        parents.insert(category_id.to_string(), proposed_parent.map(str::to_string));
    } else {
        if !parents.contains_key(category_id) {
            return Err(AppError::NotFound);
        }
        parents.insert(category_id.to_string(), proposed_parent.map(str::to_string));
    }

    for node in parents.keys() {
        let mut current = Some(node.as_str());
        let mut depth = 0_usize;
        while let Some(id) = current {
            depth += 1;
            if depth > 8 {
                return Err(AppError::validation(
                    "parent_id",
                    "category depth must be <= 8",
                ));
            }
            if id == category_id && depth > 1 {
                return Err(AppError::validation("parent_id", "category cycle detected"));
            }
            current = parents.get(id).and_then(|parent| parent.as_deref());
        }
    }
    Ok(())
}

pub async fn create(db: &Db, category: &Category, actor: &str) -> Result<(), AppError> {
    let semantic_tags = to_json(&category.semantic_tags)?;
    let extensions = to_json(&category.extensions)?;
    let mut tx = db.begin_write().await?;
    lock_categories(&mut tx).await?;
    check_tree_tx(
        &mut tx,
        &category.category_id,
        category.parent_id.as_deref(),
        true,
    )
    .await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO categories (category_id, parent_id, name, description, semantic_tags_json, extensions_json, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        &category.category_id,
        category.parent_id.as_deref(),
        &category.name,
        category.desc.as_deref(),
        semantic_tags,
        extensions,
        category.created_at,
        category.updated_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "category.create",
        "category",
        &category.category_id,
        serde_json::json!({"name": category.name}),
    )
    .await?;
    tx.commit().await
}

pub async fn update(
    db: &Db,
    category: &Category,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let semantic_tags = to_json(&category.semantic_tags)?;
    let extensions = to_json(&category.extensions)?;
    let mut tx = db.begin_write().await?;
    lock_categories(&mut tx).await?;
    let version_sql = "SELECT edit_version FROM categories WHERE category_id = $1";
    let version: Option<VersionRow> =
        tx_fetch_optional!(&mut tx, version_sql, &category.category_id)?;
    let Some(version) = version else {
        return Ok(None);
    };
    if version.edit_version != expected_version {
        return Ok(None);
    }
    check_tree_tx(
        &mut tx,
        &category.category_id,
        category.parent_id.as_deref(),
        false,
    )
    .await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE categories SET parent_id = $2, name = $3, description = $4, semantic_tags_json = $5, extensions_json = $6, updated_at = $7, edit_version = edit_version + 1 WHERE category_id = $1 AND edit_version = $8",
        &category.category_id,
        category.parent_id.as_deref(),
        &category.name,
        category.desc.as_deref(),
        semantic_tags,
        extensions,
        category.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "category.update",
        "category",
        &category.category_id,
        serde_json::json!({"name": category.name, "edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn get(db: &Db, category_id: &str) -> Result<Option<Category>, AppError> {
    Ok(get_versioned(db, category_id)
        .await?
        .map(|(category, _)| category))
}

pub async fn get_versioned(
    db: &Db,
    category_id: &str,
) -> Result<Option<(Category, i64)>, AppError> {
    get_row(db, category_id).await?.map(from_row).transpose()
}

pub async fn list(
    db: &Db,
    q: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Category>, AppError> {
    let rows: Vec<CategoryRow> = match q.map(str::trim).filter(|value| !value.is_empty()) {
        Some(query) => {
            let sql = format!(
                "{SELECT} WHERE {} LIKE $1 ESCAPE '!' ORDER BY category_id LIMIT $2 OFFSET $3",
                compact_sql("name")
            );
            let pattern = like_contains(query);
            db_fetch_all!(db, &sql, pattern, limit, offset)?
        }
        None => {
            let sql = format!("{SELECT} ORDER BY category_id LIMIT $1 OFFSET $2");
            db_fetch_all!(db, &sql, limit, offset)?
        }
    };
    rows.into_iter()
        .map(|row| from_row(row).map(|(category, _)| category))
        .collect()
}

pub async fn list_all(db: &Db) -> Result<Vec<Category>, AppError> {
    let sql = format!("{SELECT} ORDER BY category_id");
    let rows: Vec<CategoryRow> = db_fetch_all!(db, &sql)?;
    rows.into_iter()
        .map(|row| from_row(row).map(|(category, _)| category))
        .collect()
}

/// 批量按 ID 解析品类，供 bundle 编译避免逐型号回查。
pub async fn get_by_ids(
    db: &Db,
    category_ids: &[String],
) -> Result<BTreeMap<String, Category>, AppError> {
    if category_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut rows = Vec::new();
    for chunk in category_ids.chunks(IN_CHUNK_SIZE) {
        macro_rules! query_categories {
            ($database:ty, $pool:expr) => {{
                let mut builder = sqlx::QueryBuilder::<$database>::new(SELECT);
                builder.push(" WHERE category_id IN (");
                let mut separated = builder.separated(", ");
                for category_id in chunk {
                    separated.push_bind(category_id.as_str());
                }
                builder.push(")");
                builder
                    .build_query_as::<CategoryRow>()
                    .fetch_all($pool)
                    .await
                    .map_err(AppError::from)
            }};
        }
        let batch: Vec<CategoryRow> = match db {
            Db::Sqlite(pool) => query_categories!(sqlx::Sqlite, pool),
            Db::Postgres(pool) => query_categories!(sqlx::Postgres, pool),
        }?;
        rows.extend(batch);
    }
    rows.into_iter()
        .map(|row| from_row(row).map(|(category, _)| (category.category_id.clone(), category)))
        .collect()
}
