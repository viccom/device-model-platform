pub mod audit;
pub mod business_profile;
pub mod category;
pub mod db;
pub mod document;
pub mod model;
pub mod projection;
pub mod search;
pub mod user;
pub mod vendor;
pub mod version;

pub use db::{Db, Tx};

/// 批量 `IN (...)` 查询的单批绑定数上限。SQLite 的变量上限远高于此，
/// 这里主要限制单条语句规模，并给未来更严的后端留余量。
pub(crate) const IN_CHUNK_SIZE: usize = 500;

pub(crate) fn compact_sql(column: &str) -> String {
    format!("LOWER(REPLACE(REPLACE(REPLACE({column}, ' ', ''), '_', ''), '-', ''))")
}

macro_rules! db_fetch_optional {
    ($db:expr, $sql:expr $(, $bind:expr)*) => {{
        match $db {
            $crate::store::Db::Sqlite(pool) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_optional(pool)
                .await,
            $crate::store::Db::Postgres(pool) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_optional(pool)
                .await,
        }
        .map_err($crate::error::AppError::from)
    }};
}

macro_rules! db_fetch_all {
    ($db:expr, $sql:expr $(, $bind:expr)*) => {{
        match $db {
            $crate::store::Db::Sqlite(pool) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_all(pool)
                .await,
            $crate::store::Db::Postgres(pool) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_all(pool)
                .await,
        }
        .map_err($crate::error::AppError::from)
    }};
}

macro_rules! tx_execute {
    ($tx:expr, $sql:expr $(, $bind:expr)*) => {{
        match &mut *$tx {
            $crate::store::Tx::Sqlite(tx) => sqlx::query($sql)
                $(.bind($bind))*
                .execute(&mut **tx)
                .await
                .map(|result| result.rows_affected()),
            $crate::store::Tx::Postgres(tx) => sqlx::query($sql)
                $(.bind($bind))*
                .execute(&mut **tx)
                .await
                .map(|result| result.rows_affected()),
        }
        .map_err($crate::error::AppError::from)
    }};
}

macro_rules! tx_fetch_optional {
    ($tx:expr, $sql:expr $(, $bind:expr)*) => {{
        match &mut *$tx {
            $crate::store::Tx::Sqlite(tx) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_optional(&mut **tx)
                .await,
            $crate::store::Tx::Postgres(tx) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_optional(&mut **tx)
                .await,
        }
        .map_err($crate::error::AppError::from)
    }};
}

macro_rules! tx_fetch_all {
    ($tx:expr, $sql:expr $(, $bind:expr)*) => {{
        match &mut *$tx {
            $crate::store::Tx::Sqlite(tx) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_all(&mut **tx)
                .await,
            $crate::store::Tx::Postgres(tx) => sqlx::query_as::<_, _>($sql)
                $(.bind($bind))*
                .fetch_all(&mut **tx)
                .await,
        }
        .map_err($crate::error::AppError::from)
    }};
}

pub(crate) use {db_fetch_all, db_fetch_optional, tx_execute, tx_fetch_all, tx_fetch_optional};
