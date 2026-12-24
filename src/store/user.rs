use crate::domain::{now_secs, Role, User};
use crate::error::AppError;
use crate::store::{audit, db_fetch_all, db_fetch_optional, tx_execute, tx_fetch_optional, Db};

const SELECT: &str =
    "SELECT user_id, display_name, role, token_hash, disabled, edit_version, created_at, updated_at FROM users";

#[derive(sqlx::FromRow)]
struct UserRow {
    user_id: String,
    display_name: String,
    role: String,
    token_hash: String,
    disabled: bool,
    edit_version: i64,
    created_at: i64,
    updated_at: i64,
}

fn from_row(row: UserRow) -> Result<User, AppError> {
    let role = Role::parse(&row.role)
        .ok_or_else(|| AppError::Internal(format!("unknown user role {:?}", row.role)))?;
    Ok(User {
        user_id: row.user_id,
        display_name: row.display_name,
        role,
        token_hash: row.token_hash,
        disabled: row.disabled,
        edit_version: row.edit_version,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub async fn create(db: &Db, user: &User, actor: &str) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    tx_execute!(
        &mut tx,
        "INSERT INTO users (user_id, display_name, role, token_hash, disabled, edit_version, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        user.user_id.as_str(),
        user.display_name.as_str(),
        user.role.as_str(),
        user.token_hash.as_str(),
        user.disabled,
        user.edit_version,
        user.created_at,
        user.updated_at
    )?;
    audit::log_tx(
        &mut tx,
        actor,
        "user.create",
        "user",
        &user.user_id,
        serde_json::json!({"role": user.role.as_str()}),
    )
    .await?;
    tx.commit().await
}

pub async fn list(db: &Db) -> Result<Vec<User>, AppError> {
    let sql = format!("{SELECT} ORDER BY user_id");
    let rows: Vec<UserRow> = db_fetch_all!(db, &sql)?;
    rows.into_iter().map(from_row).collect()
}

pub async fn get(db: &Db, user_id: &str) -> Result<Option<User>, AppError> {
    let sql = format!("{SELECT} WHERE user_id = $1");
    db_fetch_optional!(db, &sql, user_id)?
        .map(from_row)
        .transpose()
}

pub async fn find_by_token_hash(db: &Db, token_hash: &str) -> Result<Option<User>, AppError> {
    let sql = format!("{SELECT} WHERE token_hash = $1");
    db_fetch_optional!(db, &sql, token_hash)?
        .map(from_row)
        .transpose()
}

/// 更新用户元数据；`expected_version` 必须匹配当前 `edit_version`。
pub async fn update(
    db: &Db,
    user: &User,
    expected_version: i64,
    actor: &str,
) -> Result<Option<i64>, AppError> {
    let mut tx = db.begin_write().await?;
    let sql = format!("{SELECT} WHERE user_id = $1");
    let current: Option<UserRow> = tx_fetch_optional!(&mut tx, &sql, user.user_id.as_str())?;
    let Some(current) = current else {
        return Err(AppError::NotFound);
    };
    if current.edit_version != expected_version {
        return Err(AppError::PreconditionFailed);
    }
    let rows = tx_execute!(
        &mut tx,
        "UPDATE users SET display_name = $2, role = $3, disabled = $4, updated_at = $5, edit_version = edit_version + 1 WHERE user_id = $1 AND edit_version = $6",
        user.user_id.as_str(),
        user.display_name.as_str(),
        user.role.as_str(),
        user.disabled,
        user.updated_at,
        expected_version
    )?;
    if rows == 0 {
        return Err(AppError::PreconditionFailed);
    }
    let new_version = expected_version + 1;
    audit::log_tx(
        &mut tx,
        actor,
        "user.update",
        "user",
        &user.user_id,
        serde_json::json!({
            "role": user.role.as_str(),
            "disabled": user.disabled,
            "edit_version": new_version,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(new_version))
}

pub async fn update_token(
    db: &Db,
    user_id: &str,
    token_hash: &str,
    actor: &str,
) -> Result<(), AppError> {
    let mut tx = db.begin_write().await?;
    let rows = tx_execute!(
        &mut tx,
        "UPDATE users SET token_hash = $2, updated_at = $3 WHERE user_id = $1",
        user_id,
        token_hash,
        now_secs()
    )?;
    if rows == 0 {
        return Err(AppError::NotFound);
    }
    audit::log_tx(
        &mut tx,
        actor,
        "user.token.rotate",
        "user",
        user_id,
        serde_json::json!({}),
    )
    .await?;
    tx.commit().await
}
