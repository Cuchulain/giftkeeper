//! SQLite pool, migrations and the global change sequence.

use std::time::Duration;

use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{SqliteConnection, SqlitePool, Transaction};

use crate::config::Config;
use crate::error::AppResult;

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

pub type Tx = Transaction<'static, sqlx::Sqlite>;

pub fn connect_options(path: &std::path::Path, create: bool) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(create)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5))
}

/// Creates data directories, applies a staged restore, opens the pool and runs migrations.
pub async fn open(config: &Config) -> Result<SqlitePool, String> {
    for dir in [
        config.data_dir.clone(),
        config.photos_dir(),
        config.backups_dir(),
        config.restore_dir(),
    ] {
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    crate::backup::apply_staged_restore(config).await?;
    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(connect_options(&config.db_path(), true))
        .await
        .map_err(|e| format!("cannot open database: {e}"))?;
    MIGRATOR
        .run(&pool)
        .await
        .map_err(|e| format!("migration failed: {e}"))?;
    Ok(pool)
}

/// Starts a write transaction that takes the write lock immediately (no deferred lock upgrades).
pub async fn begin_write(pool: &SqlitePool) -> AppResult<Tx> {
    Ok(pool.begin_with("BEGIN IMMEDIATE").await?)
}

/// Allocates the next global change sequence number. Must run inside the writing transaction.
pub async fn next_seq(conn: &mut SqliteConnection) -> AppResult<i64> {
    let seq: i64 =
        sqlx::query_scalar("UPDATE change_counter SET seq = seq + 1 WHERE id = 1 RETURNING seq")
            .fetch_one(conn)
            .await?;
    Ok(seq)
}

pub async fn current_seq(conn: &mut SqliteConnection) -> AppResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT seq FROM change_counter WHERE id = 1")
            .fetch_one(conn)
            .await?,
    )
}

pub async fn setting(
    conn: &mut SqliteConnection,
    key: &str,
) -> AppResult<Option<serde_json::Value>> {
    let raw: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?1")
        .bind(key)
        .fetch_optional(conn)
        .await?;
    Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
}

pub async fn timezone_name(conn: &mut SqliteConnection) -> AppResult<String> {
    Ok(setting(conn, "timezone")
        .await?
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "Europe/Prague".into()))
}
