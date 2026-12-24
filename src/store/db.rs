use std::str::FromStr;
use std::time::Duration;
use std::{fs, path::Path};

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{PgPool, SqlitePool};

use crate::error::AppError;

#[derive(Clone)]
pub enum Db {
    Sqlite(SqlitePool),
    Postgres(PgPool),
}

impl Db {
    pub async fn connect(url: &str, max_connections: u32) -> Result<Self, AppError> {
        let max_connections = max_connections.max(1);
        if url.starts_with("sqlite:") {
            let options = SqliteConnectOptions::from_str(url)
                .map_err(|error| AppError::Config(format!("invalid sqlite url: {error}")))?
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal)
                .foreign_keys(true)
                .busy_timeout(Duration::from_secs(5));
            if let Some(parent) = options.get_filename().parent() {
                if !parent.as_os_str().is_empty() && parent != Path::new(":memory:") {
                    fs::create_dir_all(parent).map_err(|error| {
                        AppError::Config(format!(
                            "create sqlite directory {}: {error}",
                            parent.display()
                        ))
                    })?;
                }
            }
            let pool = SqlitePoolOptions::new()
                .max_connections(max_connections)
                .connect_with(options)
                .await
                .map_err(|error| AppError::Config(format!("connect sqlite: {error}")))?;
            Ok(Self::Sqlite(pool))
        } else if url.starts_with("postgres://") || url.starts_with("postgresql://") {
            let options = PgConnectOptions::from_str(url)
                .map_err(|error| AppError::Config(format!("invalid postgres url: {error}")))?;
            let pool = PgPoolOptions::new()
                .max_connections(max_connections)
                .connect_with(options)
                .await
                .map_err(|error| AppError::Config(format!("connect postgres: {error}")))?;
            Ok(Self::Postgres(pool))
        } else {
            Err(AppError::Config(
                "db.url must start with sqlite: or postgres://".to_string(),
            ))
        }
    }

    pub async fn migrate(&self) -> Result<(), AppError> {
        match self {
            Self::Sqlite(pool) => sqlx::migrate!("./migrations/sqlite")
                .run(pool)
                .await
                .map_err(|error| AppError::Internal(format!("sqlite migration: {error}")))?,
            Self::Postgres(pool) => sqlx::migrate!("./migrations/postgres")
                .run(pool)
                .await
                .map_err(|error| AppError::Internal(format!("postgres migration: {error}")))?,
        }
        Ok(())
    }

    pub async fn ping(&self) -> Result<(), AppError> {
        match self {
            Self::Sqlite(pool) => {
                sqlx::query("SELECT 1").execute(pool).await?;
            }
            Self::Postgres(pool) => {
                sqlx::query("SELECT 1").execute(pool).await?;
            }
        }
        Ok(())
    }

    /// 就绪检查：数据库可连，且本二进制携带的每个迁移都已成功应用。
    pub async fn ready(&self) -> Result<bool, AppError> {
        let applied: Vec<i64> = match self {
            Self::Sqlite(pool) => {
                sqlx::query_scalar::<_, i64>(
                    "SELECT version FROM _sqlx_migrations WHERE success = 1",
                )
                .fetch_all(pool)
                .await?
            }
            Self::Postgres(pool) => {
                sqlx::query_scalar::<_, i64>(
                    "SELECT version FROM _sqlx_migrations WHERE success = TRUE",
                )
                .fetch_all(pool)
                .await?
            }
        };
        let expected: Vec<i64> = match self {
            Self::Sqlite(_) => sqlx::migrate!("./migrations/sqlite")
                .iter()
                .map(|migration| migration.version)
                .collect(),
            Self::Postgres(_) => sqlx::migrate!("./migrations/postgres")
                .iter()
                .map(|migration| migration.version)
                .collect(),
        };
        Ok(expected.iter().all(|version| applied.contains(version)))
    }

    pub async fn begin(&self) -> Result<Tx<'_>, AppError> {
        match self {
            Self::Sqlite(pool) => Ok(Tx::Sqlite(pool.begin().await?)),
            Self::Postgres(pool) => Ok(Tx::Postgres(pool.begin().await?)),
        }
    }

    /// 写事务：SQLite 立即拿写锁；PostgreSQL 由调用方在事务内锁定相关行。
    pub async fn begin_write(&self) -> Result<Tx<'_>, AppError> {
        match self {
            Self::Sqlite(pool) => Ok(Tx::Sqlite(pool.begin_with("BEGIN IMMEDIATE").await?)),
            Self::Postgres(pool) => Ok(Tx::Postgres(pool.begin().await?)),
        }
    }

    /// 只读一致快照事务：PostgreSQL 使用 REPEATABLE READ，SQLite 使用延迟读事务。
    pub async fn begin_read(&self) -> Result<Tx<'_>, AppError> {
        match self {
            Self::Sqlite(pool) => Ok(Tx::Sqlite(pool.begin().await?)),
            Self::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
                    .execute(&mut *transaction)
                    .await?;
                Ok(Tx::Postgres(transaction))
            }
        }
    }
}

pub enum Tx<'a> {
    Sqlite(sqlx::Transaction<'a, sqlx::Sqlite>),
    Postgres(sqlx::Transaction<'a, sqlx::Postgres>),
}

impl Tx<'_> {
    pub async fn commit(self) -> Result<(), AppError> {
        match self {
            Self::Sqlite(transaction) => transaction.commit().await?,
            Self::Postgres(transaction) => transaction.commit().await?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_connect_creates_parent_directory() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = temp.path().join("nested/data/platform.db");
        let url = format!("sqlite:{}", path.display());

        let db = Db::connect(&url, 1).await.expect("connect sqlite");
        db.migrate().await.expect("migrate sqlite");

        assert!(path.exists(), "sqlite file should be created");
        assert!(
            db.ready().await.expect("ready"),
            "a fully migrated database must be ready"
        );
    }

    #[tokio::test]
    async fn ready_requires_every_embedded_migration() {
        let temp = tempfile::tempdir().expect("tempdir");
        let url = format!("sqlite:{}", temp.path().join("partial.db").display());
        let db = Db::connect(&url, 1).await.expect("connect sqlite");
        let Db::Sqlite(pool) = &db else {
            unreachable!("sqlite test database");
        };
        sqlx::query(
            "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, success BOOLEAN NOT NULL, checksum BLOB NOT NULL, execution_time BIGINT NOT NULL)",
        )
        .execute(pool)
        .await
        .expect("create migrations table");
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (1, 'partial', 1, x'00', 0)",
        )
        .execute(pool)
        .await
        .expect("insert partial migration");

        assert!(
            !db.ready().await.expect("ready"),
            "a single applied migration must not report ready"
        );
    }
}
