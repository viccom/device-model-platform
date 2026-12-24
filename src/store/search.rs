use std::collections::BTreeMap;

use crate::domain::search::{MatchedOn, SearchCandidate, SearchResponse};
use crate::domain::{compact_key, like_contains, normalize_key, ModelStatus};
use crate::error::AppError;
use crate::store::{compact_sql, db_fetch_all, version, Db};

const SELECT: &str = "SELECT m.model_code, m.vendor_id, v.name AS vendor_name, m.model_no, m.name, m.status FROM device_models m JOIN vendors v ON v.vendor_id = m.vendor_id";
const FILTERS: &str = " AND (CAST($2 AS TEXT) IS NULL OR m.vendor_id = $2) AND (CAST($3 AS TEXT) IS NULL OR m.category_id = $3)";

#[derive(sqlx::FromRow)]
struct SearchRow {
    model_code: String,
    vendor_id: String,
    vendor_name: String,
    model_no: String,
    name: Option<String>,
    status: String,
}

fn add_rows(
    candidates: &mut BTreeMap<String, SearchCandidate>,
    rows: Vec<SearchRow>,
    matched_on: MatchedOn,
    score: f64,
) -> Result<(), AppError> {
    for row in rows {
        let status = ModelStatus::parse(&row.status)
            .ok_or_else(|| AppError::Internal(format!("unknown model status {:?}", row.status)))?;
        let candidate = SearchCandidate {
            model_code: row.model_code,
            vendor_id: row.vendor_id,
            vendor_name: row.vendor_name,
            model_no: row.model_no,
            name: row.name,
            status,
            latest_published_revision: None,
            matched_on,
            score,
        };
        match candidates.get(&candidate.model_code) {
            Some(existing) if existing.score >= candidate.score => {}
            _ => {
                candidates.insert(candidate.model_code.clone(), candidate);
            }
        }
    }
    Ok(())
}

pub async fn search(
    db: &Db,
    query: &str,
    vendor_id: Option<&str>,
    category_id: Option<&str>,
    limit: i64,
) -> Result<SearchResponse, AppError> {
    let normalized = normalize_key(query);
    if normalized.is_empty() {
        return Err(AppError::validation("q", "query must not be empty"));
    }
    let compact_query = compact_key(query);
    let mut candidates = BTreeMap::new();

    let sql = format!("{SELECT} WHERE m.model_code = $1{FILTERS}");
    let rows: Vec<SearchRow> =
        db_fetch_all!(db, &sql, normalized.as_str(), vendor_id, category_id)?;
    add_rows(&mut candidates, rows, MatchedOn::ModelCode, 1.0)?;

    let sql = format!("{SELECT} WHERE {} = $1{FILTERS}", compact_sql("m.model_no"));
    let rows: Vec<SearchRow> =
        db_fetch_all!(db, &sql, compact_query.as_str(), vendor_id, category_id)?;
    add_rows(&mut candidates, rows, MatchedOn::ModelNo, 0.96)?;

    let sql = format!(
        "{SELECT} JOIN model_identifiers i ON i.model_code = m.model_code WHERE i.value_norm = $1{FILTERS}"
    );
    let rows: Vec<SearchRow> =
        db_fetch_all!(db, &sql, normalized.as_str(), vendor_id, category_id)?;
    add_rows(&mut candidates, rows, MatchedOn::Identifier, 0.95)?;

    let sql = format!(
        "{SELECT} JOIN model_aliases a ON a.model_code = m.model_code WHERE a.alias_norm = $1{FILTERS}"
    );
    let rows: Vec<SearchRow> =
        db_fetch_all!(db, &sql, normalized.as_str(), vendor_id, category_id)?;
    add_rows(&mut candidates, rows, MatchedOn::Alias, 0.9)?;

    let sql = format!(
        "{SELECT} JOIN model_oem_equiv o ON o.model_code = m.model_code WHERE o.equivalent_code = $1{FILTERS}"
    );
    let rows: Vec<SearchRow> =
        db_fetch_all!(db, &sql, normalized.as_str(), vendor_id, category_id)?;
    add_rows(&mut candidates, rows, MatchedOn::Oem, 0.8)?;

    let seeds: Vec<String> = candidates.keys().cloned().collect();
    let rows = fetch_oem_rows(db, &seeds, vendor_id, category_id).await?;
    add_rows(&mut candidates, rows, MatchedOn::Oem, 0.8)?;

    if candidates.is_empty() {
        let pattern = like_contains(query);
        let sql = format!(
            "{SELECT} WHERE ({} LIKE $1 ESCAPE '!' OR {} LIKE $1 ESCAPE '!' OR {} LIKE $1 ESCAPE '!'){FILTERS}",
            compact_sql("m.model_no"),
            compact_sql("COALESCE(m.name, '')"),
            compact_sql("COALESCE(m.description, '')")
        );
        let rows: Vec<SearchRow> =
            db_fetch_all!(db, &sql, pattern.as_str(), vendor_id, category_id)?;
        add_rows(&mut candidates, rows, MatchedOn::Name, 0.5)?;
    }

    let total = candidates.len();
    let mut result: Vec<SearchCandidate> = candidates.into_values().collect();
    if !result.is_empty() {
        let latest = version::latest_published_map(db).await?;
        for candidate in &mut result {
            candidate.latest_published_revision = latest.get(&candidate.model_code).copied();
        }
    }
    result.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.model_code.cmp(&right.model_code))
    });
    result.truncate(limit.max(0) as usize);
    Ok(SearchResponse::new(total, result))
}

async fn fetch_oem_rows(
    db: &Db,
    seeds: &[String],
    vendor_id: Option<&str>,
    category_id: Option<&str>,
) -> Result<Vec<SearchRow>, AppError> {
    if seeds.is_empty() {
        return Ok(Vec::new());
    }

    macro_rules! query_oem {
        ($database:ty, $pool:expr) => {{
            let mut builder = sqlx::QueryBuilder::<$database>::new(SELECT);
            builder.push(
                " WHERE m.model_code IN (SELECT equivalent_code FROM model_oem_equiv WHERE model_code IN (",
            );
            let mut separated = builder.separated(", ");
            for seed in seeds {
                separated.push_bind(seed.as_str());
            }
            builder.push(
                ") UNION SELECT model_code FROM model_oem_equiv WHERE equivalent_code IN (",
            );
            let mut separated = builder.separated(", ");
            for seed in seeds {
                separated.push_bind(seed.as_str());
            }
            builder.push(")) AND (CAST(");
            builder.push_bind(vendor_id);
            builder.push(" AS TEXT) IS NULL OR m.vendor_id = ");
            builder.push_bind(vendor_id);
            builder.push(") AND (CAST(");
            builder.push_bind(category_id);
            builder.push(" AS TEXT) IS NULL OR m.category_id = ");
            builder.push_bind(category_id);
            builder.push(")");
            builder
                .build_query_as::<SearchRow>()
                .fetch_all($pool)
                .await
                .map_err(AppError::from)
        }};
    }

    match db {
        Db::Sqlite(pool) => query_oem!(sqlx::Sqlite, pool),
        Db::Postgres(pool) => query_oem!(sqlx::Postgres, pool),
    }
}
