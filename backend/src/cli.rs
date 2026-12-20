//! Command-line operations: backup, restore, healthcheck, set-password.

use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::SqlitePoolOptions;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::auth::password::{hash_password, validate_password};
use crate::backup;
use crate::config::Config;
use crate::db::connect_options;
use crate::util::now_ts;

/// Backup of a (possibly running) instance: only reads the database through a snapshot.
pub async fn backup_to(config: &Config, output: &Path) -> Result<(), String> {
    if !config.db_path().exists() {
        return Err(format!(
            "no database found at {}",
            config.db_path().display()
        ));
    }
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(connect_options(&config.db_path(), false))
        .await
        .map_err(|e| format!("cannot open database: {e}"))?;
    let res = backup::create_backup(&pool, config, output).await;
    pool.close().await;
    res
}

/// Restores `archive` immediately. The server must be stopped.
pub async fn restore_from(config: &Config, archive: &Path) -> Result<(), String> {
    std::fs::create_dir_all(&config.data_dir).map_err(|e| e.to_string())?;
    backup::restore_now(config, archive).await
}

fn port_of(bind: &str) -> &str {
    bind.rsplit(':').next().unwrap_or("8080")
}

/// HTTP GET `/api/health` on localhost; `Ok` only for a 200 response.
pub async fn healthcheck(config: &Config) -> Result<(), String> {
    let addr = format!("127.0.0.1:{}", port_of(&config.bind));
    let run = async {
        let mut stream = tokio::net::TcpStream::connect(&addr)
            .await
            .map_err(|e| e.to_string())?;
        stream
            .write_all(b"GET /api/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .await
            .map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        stream
            .take(64 * 1024)
            .read_to_end(&mut buf)
            .await
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&buf);
        if text.starts_with("HTTP/1.1 200") {
            Ok(())
        } else {
            Err(format!(
                "unhealthy: {}",
                text.lines().next().unwrap_or("no response")
            ))
        }
    };
    tokio::time::timeout(Duration::from_secs(3), run)
        .await
        .map_err(|_| "health check timed out".to_string())?
}

/// Sets a new password for `username` (admin recovery) and ends all of that user's sessions.
pub async fn set_password(config: &Config, username: &str, password: &str) -> Result<(), String> {
    let password = password.trim_end_matches(['\r', '\n']);
    validate_password("password", password)
        .map_err(|_| "password must have 10 to 256 characters".to_string())?;
    let hash = hash_password(password).map_err(|e| e.to_string())?;
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(connect_options(&config.db_path(), false))
        .await
        .map_err(|e| format!("cannot open database: {e}"))?;
    let result = async {
        let id: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE username = ?1")
            .bind(username)
            .fetch_optional(&pool)
            .await
            .map_err(|e| e.to_string())?;
        let id = id.ok_or_else(|| format!("user '{username}' not found"))?;
        sqlx::query("UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE id = ?3")
            .bind(&hash)
            .bind(now_ts())
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| e.to_string())?;
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1")
            .bind(&id)
            .execute(&pool)
            .await
            .map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    }
    .await;
    pool.close().await;
    result
}
