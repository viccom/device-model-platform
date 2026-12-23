use std::collections::BTreeMap;

use serde::Serialize;

use crate::domain::model::{IdentifierScheme, ModelStatus};
use crate::domain::{like_contains, normalize_key, DeviceModel, ModelIdentifier};
use crate::error::AppError;
use crate::store::{audit, compact_sql, tx_execute, tx_fetch_all, tx_fetch_optional, Db, Tx};

const SELECT: &str = "SELECT model_code, vendor_id, category_id, model_no, name, description, doc_refs_json, status, extensions_json, created_at, updated_at, edit_version FROM device_models";

fn filter_sql() -> String {
    format!(
        "WHERE (CAST($1 AS TEXT) IS NULL OR vendor_id = $1) AND (CAST($2 AS TEXT) IS NULL OR category_id = $2) AND (CAST($3 AS TEXT) IS NULL OR status = $3) AND (CAST($4 AS TEXT) IS NULL OR {} LIKE $4 ESCAPE '!' OR {} LIKE $4 ESCAPE '!')",
        compact_sql("model_no"),
        compact_sql("COALESCE(name, '')")
    )
}

#[derive(sqlx::FromRow)]
struct ModelRow {
    model_code: String,
    vendor_id: String,
    category_id: String,
    model_no: String,
    name: Option<String>,
    description: Option<String>,
    doc_refs_json: String,
    status: String,
    extensions_json: String,
    created_at: i64,
    updated_at: i64,
    edit_version: i64,
}

#[derive(sqlx::FromRow)]
struct IdentifierRow {
    model_code: String,
    scheme: String,
    issuer: String,
    ident_value: String,
    note: Option<String>,
}

#[derive(sqlx::FromRow)]
struct AliasRow {
    model_code: String,
    alias: String,
}

#[derive(sqlx::FromRow)]
struct OemRow {
    model_code: String,
    equivalent_code: String,
}

#[derive(Default)]
struct Children {
    identifiers: BTreeMap<String, Vec<IdentifierRow>>,
    aliases: BTreeMap<String, Vec<AliasRow>>,
    oem: BTreeMap<String, Vec<OemRow>>,
}

fn to_json<T: Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value)
        .map_err(|error| AppError::Internal(format!("encode model json: {error}")))
}

fn parse_scheme(value: &str) -> Result<IdentifierScheme, AppError> {
    match value {
        "vendor_model" => Ok(IdentifierScheme::VendorModel),
        "gtin" => Ok(IdentifierScheme::Gtin),
        "industry" => Ok(IdentifierScheme::Industry),
        "legacy" => Ok(IdentifierScheme::Legacy),
        _ => Err(AppError::Internal(format!(
            "unknown identifier scheme {value:?}"
        ))),
    }
}

fn group_children(
    identifiers: Vec<IdentifierRow>,
    aliases: Vec<AliasRow>,
    oem: Vec<OemRow>,
) -> Children {
    let mut children = Children::default();
    for row in identifiers {
        children
            .identifiers
            .entry(row.model_code.clone())
            .or_default()
            .push(row);
    }
    for row in aliases {
        children
            .aliases
            .entry(row.model_code.clone())
            .or_default()
            .push(row);
    }
    for row in oem {
        children
            .oem
            .entry(row.model_code.clone())
            .or_default()
            .push(row);
    }
    children
}

fn hydrate(row: ModelRow, children: &Children) -> Result<DeviceModel, AppError> {
    let identifier_rows = children
        .identifiers
        .get(&row.model_code)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let alias_rows = children
        .aliases
        .get(&row.model_code)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let oem_rows = children
        .oem
        .get(&row.model_code)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let mut parsed_identifiers = Vec::with_capacity(identifier_rows.len());
    for identifier in identifier_rows {
        parsed_identifiers.push(ModelIdentifier {
            scheme: parse_scheme(&identifier.scheme)?,
            issuer: identifier.issuer.clone(),
            value: identifier.ident_value.clone(),
            note: identifier.note.clone(),
        });
    }
    let status = ModelStatus::parse(&row.status)
        .ok_or_else(|| AppError::Internal(format!("unknown model status {:?}", row.status)))?;
    Ok(DeviceModel {
        model_code: row.model_code,
        vendor_id: row.vendor_id,
        category_id: row.category_id,
        model_no: row.model_no,
        name: row.name,
        desc: row.description,
        identifiers: parsed_identifiers,
        aliases: alias_rows.iter().map(|alias| alias.alias.clone()).collect(),
        oem_equivalents: oem_rows
            .iter()
            .map(|equivalent| equivalent.equivalent_code.clone())
            .collect(),
        doc_refs: serde_json::from_str(&row.doc_refs_json)
            .map_err(|error| AppError::Internal(format!("decode model doc refs: {error}")))?,
        status,
        extensions: serde_json::from_str(&row.extensions_json)
            .map_err(|error| AppError::Internal(format!("decode model extensions: {error}")))?,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

async fn load_children_for_code(tx: &mut Tx<'_>, model_code: &str) -> Result<Children, AppError> {
    let identifiers: Vec<IdentifierRow> = tx_fetch_all!(
        tx,
        "SELECT model_code, scheme, issuer, ident_value, note FROM model_identifiers WHERE model_code = $1 ORDER BY model_code, scheme, issuer, ident_value",
        model_code
    )?;
    let aliases: Vec<AliasRow> = tx_fetch_all!(
        tx,
        "SELECT model_code, alias FROM model_aliases WHERE model_code = $1 ORDER BY model_code, alias",
        model_code
    )?;
    let oem: Vec<OemRow> = tx_fetch_all!(
        tx,
        "SELECT model_code, equivalent_code FROM model_oem_equiv WHERE model_code = $1 ORDER BY model_code, equivalent_code",
        model_code
    )?;
    Ok(group_children(identifiers, aliases, oem))
}

async fn load_children_for_page(
    tx: &mut Tx<'_>,
    vendor_id: Option<&str>,
    category_id: Option<&str>,
    status: Option<&str>,
    pattern: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Children, AppError> {
    let filter = filter_sql();
    let identifiers_sql = format!(
        "SELECT model_code, scheme, issuer, ident_value, note FROM model_identifiers WHERE model_code IN (SELECT model_code FROM device_models {filter} ORDER BY model_code LIMIT $5 OFFSET $6) ORDER BY model_code, scheme, issuer, ident_value"
    );
    let aliases_sql = format!(
        "SELECT model_code, alias FROM model_aliases WHERE model_code IN (SELECT model_code FROM device_models {filter} ORDER BY model_code LIMIT $5 OFFSET $6) ORDER BY model_code, alias"
    );
    let oem_sql = format!(
        "SELECT model_code, equivalent_code FROM model_oem_equiv WHERE model_code IN (SELECT model_code FROM device_models {filter} ORDER BY model_code LIMIT $5 OFFSET $6) ORDER BY model_code, equivalent_code"
    );
    let identifiers: Vec<IdentifierRow> = tx_fetch_all!(
        tx,
        &identifiers_sql,
        vendor_id,
        category_id,
        status,
        pattern,
        limit,
        offset
    )?;
    let aliases: Vec<AliasRow> = tx_fetch_all!(
        tx,
        &aliases_sql,
        vendor_id,
        category_id,
        status,
        pattern,
        limit,
        offset
    )?;
    let oem: Vec<OemRow> = tx_fetch_all!(
        tx,
        &oem_sql,
        vendor_id,
        category_id,
        status,
        pattern,
        limit,
        offset
    )?;
    Ok(group_children(identifiers, aliases, oem))
}

async fn insert_children(tx: &mut Tx<'_>, model: &DeviceModel) -> Result<(), AppError> {
    for identifier in &model.identifiers {
        tx_execute!(
            tx,
            "INSERT INTO model_identifiers (scheme, issuer, ident_value, value_norm, model_code, note) VALUES ($1, $2, $3, $4, $5, $6)",
            identifier.scheme.as_str(),
            identifier.issuer.as_str(),
            identifier.value.as_str(),
            normalize_key(&identifier.value),
            model.model_code.as_str(),
            identifier.note.as_deref()
        )?;
    }
    for alias in &model.aliases {
        tx_execute!(
            tx,
            "INSERT INTO model_aliases (alias_norm, alias, model_code) VALUES ($1, $2, $3)",
            normalize_key(alias),
            alias.as_str(),
            model.model_code.as_str()
        )?;
    }
    for equivalent in &model.oem_equivalents {
        tx_execute!(
            tx,
            "INSERT INTO model_oem_equiv (model_code, equivalent_code) VALUES ($1, $2)",
            model.model_code.as_str(),
            equivalent.as_str()
        )?;
    }
    Ok(())
}

async fn delete_children(tx: &mut Tx<'_>, model_code: &str) -> Result<(), AppError> {
    tx_execute!(
        tx,
        "DELETE FROM model_identifiers WHERE model_code = $1",
        model_code
    )?;
    tx_execute!(
        tx,
        "DELETE FROM model_aliases WHERE model_code = $1",
        model_code
    )?;
    tx_execute!(
        tx,
        "DELETE FROM model_oem_equiv WHERE model_code = $1",
        model_code
    )?;
    Ok(())
}

pub async fn create(db: &Db, model: &DeviceModel, actor: &str) -> Result<(), AppError> {
    let identifiers = to_json(&model.identifiers)?;
    let aliases = to_json(&model.aliases)?;
    let oem = to_json(&model.oem_equivalents)?;
    let doc_refs = to_json(&model.doc_refs)?;
    let extensions = to_json(&model.extensions)?;
    let mut tx = db.begin().await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO device_models (model_code, vendor_id, category_id, model_no, name, description, identifiers_json, aliases_json, oem_json, doc_refs_json, status, extensions_json, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        model.model_code.as_str(),
        model.vendor_id.as_str(),
        model.category_id.as_str(),
        model.model_no.as_str(),
        model.name.as_deref(),
        model.desc.as_deref(),
        identifiers,
        aliases,
        oem,
        doc_refs,
        model.status.as_str(),
        extensions,
        model.created_at,
        model.updated_at
    )?;
    insert_children(&mut tx, model).await?;
    audit::log_tx(
        &mut tx,
        actor,
        "model.create",
        "model",
        &model.model_code,
        serde_json::json!({"model_no": model.model_no, "status": model.status.as_str()}),
    )
    .await?;
    tx.commit().await
}

pub async fn update(
    db: &Db,
    model: &DeviceModel,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let identifiers = to_json(&model.identifiers)?;
    let aliases = to_json(&model.aliases)?;
    let oem = to_json(&model.oem_equivalents)?;
    let doc_refs = to_json(&model.doc_refs)?;
    let extensions = to_json(&model.extensions)?;
    let mut tx = db.begin().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE device_models SET vendor_id = $2, category_id = $3, model_no = $4, name = $5, description = $6, identifiers_json = $7, aliases_json = $8, oem_json = $9, doc_refs_json = $10, status = $11, extensions_json = $12, updated_at = $13, edit_version = edit_version + 1 WHERE model_code = $1 AND edit_version = $14",
        model.model_code.as_str(),
        model.vendor_id.as_str(),
        model.category_id.as_str(),
        model.model_no.as_str(),
        model.name.as_deref(),
        model.desc.as_deref(),
        identifiers,
        aliases,
        oem,
        doc_refs,
        model.status.as_str(),
        extensions,
        model.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Ok(None);
    }
    let new_version = expected_version + 1;
    delete_children(&mut tx, &model.model_code).await?;
    insert_children(&mut tx, model).await?;
    audit::log_tx(
        &mut tx,
        actor,
        "model.update",
        "model",
        &model.model_code,
        serde_json::json!({"model_no": model.model_no, "status": model.status.as_str(), "edit_version": new_version}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn get(db: &Db, model_code: &str) -> Result<Option<DeviceModel>, AppError> {
    Ok(get_versioned(db, model_code).await?.map(|(model, _)| model))
}

pub async fn get_versioned(
    db: &Db,
    model_code: &str,
) -> Result<Option<(DeviceModel, i64)>, AppError> {
    let mut tx = db.begin_read().await?;
    let sql = format!("{SELECT} WHERE model_code = $1");
    let row: Option<ModelRow> = tx_fetch_optional!(&mut tx, &sql, model_code)?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    let children = load_children_for_code(&mut tx, model_code).await?;
    let version = row.edit_version;
    let model = hydrate(row, &children)?;
    tx.commit().await?;
    Ok(Some((model, version)))
}

pub async fn list(
    db: &Db,
    vendor_id: Option<&str>,
    category_id: Option<&str>,
    status: Option<&str>,
    q: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<DeviceModel>, AppError> {
    let pattern = q
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(like_contains);
    let mut tx = db.begin_read().await?;
    let filter = filter_sql();
    let sql = format!("{SELECT} {filter} ORDER BY model_code LIMIT $5 OFFSET $6");
    let rows: Vec<ModelRow> = tx_fetch_all!(
        &mut tx,
        &sql,
        vendor_id,
        category_id,
        status,
        pattern.as_deref(),
        limit,
        offset
    )?;
    if rows.is_empty() {
        tx.commit().await?;
        return Ok(Vec::new());
    }
    let children = load_children_for_page(
        &mut tx,
        vendor_id,
        category_id,
        status,
        pattern.as_deref(),
        limit,
        offset,
    )
    .await?;
    let mut models = Vec::with_capacity(rows.len());
    for row in rows {
        models.push(hydrate(row, &children)?);
    }
    tx.commit().await?;
    Ok(models)
}
