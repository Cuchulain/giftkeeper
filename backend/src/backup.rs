//! Backup archives (tar.gz: manifest.json, giftkeeper.db, photos/*) and restore.
//!
//! The database snapshot is made with `VACUUM INTO`, which is consistent for a live WAL
//! database. Restore replaces the database and photo directory; the previous ones are kept
//! next to the new ones as `giftkeeper.db.pre-restore-<ts>` / `photos.pre-restore-<ts>`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::{Row, SqlitePool};

use crate::config::Config;
use crate::db::MIGRATOR;
use crate::util::{new_id, now_ts};

pub const MANIFEST_FORMAT: &str = "giftkeeper-backup";
pub const MANIFEST_VERSION: i64 = 1;
/// Upper bound of unpacked bytes (decompression-bomb guard).
const MAX_UNPACKED: u64 = 16 * 1024 * 1024 * 1024;

pub fn valid_photo_file_name(name: &str) -> bool {
    let stem = name
        .strip_suffix(".thumb.jpg")
        .or_else(|| name.strip_suffix(".jpg"));
    stem.is_some_and(crate::util::is_uuid)
}

fn timestamp_label() -> String {
    now_ts().replace(['-', ':', '.'], "")
}

/// Writes a consistent backup archive to `output`.
pub async fn create_backup(
    pool: &SqlitePool,
    config: &Config,
    output: &Path,
) -> Result<(), String> {
    let snapshot = config
        .data_dir
        .join(format!("backup-snapshot-{}.db", new_id()));
    let _ = fs::remove_file(&snapshot);
    sqlx::query("VACUUM INTO ?1")
        .bind(snapshot.to_string_lossy().to_string())
        .execute(pool)
        .await
        .map_err(|e| format!("snapshot failed: {e}"))?;
    let migrations: Vec<Value> = sqlx::query("SELECT version, hex(checksum) AS checksum FROM _sqlx_migrations WHERE success = 1 ORDER BY version")
        .fetch_all(pool)
        .await
        .map_err(|e| format!("cannot read migrations: {e}"))?
        .iter()
        .map(|r| json!({ "version": r.get::<i64, _>("version"), "checksum": r.get::<String, _>("checksum").to_lowercase() }))
        .collect();
    let photos_dir = config.photos_dir();
    let output = output.to_path_buf();
    let snap = snapshot.clone();
    let res =
        tokio::task::spawn_blocking(move || write_archive(&output, &snap, &photos_dir, migrations))
            .await
            .map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&snapshot);
    res
}

fn write_archive(
    output: &Path,
    snapshot: &Path,
    photos_dir: &Path,
    migrations: Vec<Value>,
) -> Result<(), String> {
    let part = output.with_extension("part");
    let result = (|| -> Result<(), String> {
        let file =
            File::create(&part).map_err(|e| format!("cannot create {}: {e}", part.display()))?;
        let mut builder = tar::Builder::new(GzEncoder::new(file, Compression::default()));
        let mut photo_files: Vec<PathBuf> = Vec::new();
        if photos_dir.is_dir() {
            for entry in fs::read_dir(photos_dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let name = entry.file_name().to_string_lossy().to_string();
                if valid_photo_file_name(&name) {
                    photo_files.push(entry.path());
                }
            }
        }
        photo_files.sort();
        let manifest = json!({
            "format": MANIFEST_FORMAT,
            "version": MANIFEST_VERSION,
            "created_at": now_ts(),
            "app_version": env!("CARGO_PKG_VERSION"),
            "migrations": migrations,
            "photos": photo_files.len(),
        });
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        builder
            .append_data(&mut header, "manifest.json", bytes.as_slice())
            .map_err(|e| e.to_string())?;
        builder
            .append_path_with_name(snapshot, "giftkeeper.db")
            .map_err(|e| e.to_string())?;
        for p in photo_files {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            // A photo may be deleted while we back up; skip files that vanished.
            if p.exists() {
                builder
                    .append_path_with_name(&p, format!("photos/{name}"))
                    .map_err(|e| e.to_string())?;
            }
        }
        let gz = builder.into_inner().map_err(|e| e.to_string())?;
        let mut file = gz.finish().map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&part, output).map_err(|e| format!("cannot write {}: {e}", output.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Unpacks `archive` into `dest`, accepting only the known entry names. Returns the manifest.
fn extract(archive: &Path, dest: &Path, with_photos: bool) -> Result<Value, String> {
    let file = File::open(archive).map_err(|e| format!("cannot open archive: {e}"))?;
    let mut tar = tar::Archive::new(GzDecoder::new(file));
    fs::create_dir_all(dest.join("photos")).map_err(|e| e.to_string())?;
    let mut manifest: Option<Value> = None;
    let mut have_db = false;
    let mut total: u64 = 0;
    for entry in tar
        .entries()
        .map_err(|e| format!("not a valid archive: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("not a valid archive: {e}"))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        total = total.saturating_add(entry.size());
        if total > MAX_UNPACKED {
            return Err("archive is too large".into());
        }
        match path.as_str() {
            "manifest.json" => {
                let mut buf = Vec::new();
                entry
                    .by_ref()
                    .take(1024 * 1024)
                    .read_to_end(&mut buf)
                    .map_err(|e| e.to_string())?;
                manifest = Some(
                    serde_json::from_slice(&buf)
                        .map_err(|_| "manifest.json is not valid JSON".to_string())?,
                );
            }
            "giftkeeper.db" => {
                let mut out =
                    File::create(dest.join("giftkeeper.db")).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                have_db = true;
            }
            p if p.starts_with("photos/") && valid_photo_file_name(&p["photos/".len()..]) => {
                if with_photos {
                    let mut out = File::create(dest.join(p)).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                }
            }
            other => return Err(format!("unexpected entry in archive: {other}")),
        }
    }
    let manifest = manifest.ok_or("manifest.json is missing")?;
    if manifest["format"] != MANIFEST_FORMAT || manifest["version"] != MANIFEST_VERSION {
        return Err("unsupported backup format".into());
    }
    if !have_db {
        return Err("giftkeeper.db is missing".into());
    }
    Ok(manifest)
}

/// Integrity and schema compatibility of an extracted database.
async fn check_database(db: &Path) -> Result<(), String> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(db)
                .read_only(true)
                .immutable(true),
        )
        .await
        .map_err(|e| format!("backup database cannot be opened: {e}"))?;
    let result = async {
        let rows = sqlx::query("PRAGMA integrity_check")
            .fetch_all(&pool)
            .await
            .map_err(|e| format!("integrity check failed: {e}"))?;
        let ok = rows.len() == 1 && rows[0].get::<String, _>(0) == "ok";
        if !ok {
            return Err("SQLite integrity_check reported problems".to_string());
        }
        let applied =
            sqlx::query("SELECT version, checksum FROM _sqlx_migrations WHERE success = 1")
                .fetch_all(&pool)
                .await
                .map_err(|_| "backup database has no migration history".to_string())?;
        if applied.is_empty() {
            return Err("backup database has no migration history".into());
        }
        for row in applied {
            let version: i64 = row.get("version");
            let checksum: Vec<u8> = row.get("checksum");
            match MIGRATOR.iter().find(|m| m.version == version) {
                Some(m) if m.checksum.as_ref() == checksum.as_slice() => {}
                Some(_) => {
                    return Err(format!(
                        "migration {version} differs from this version of GiftKeeper"
                    ));
                }
                None => {
                    return Err(format!(
                        "backup was made by a newer GiftKeeper (migration {version})"
                    ));
                }
            }
        }
        Ok(())
    }
    .await;
    pool.close().await;
    result
}

/// Validates an archive without touching live data.
pub async fn validate_archive(config: &Config, archive: &Path) -> Result<(), String> {
    let work = config.restore_dir().join(format!("check-{}", new_id()));
    let (a, w) = (archive.to_path_buf(), work.clone());
    let res = tokio::task::spawn_blocking(move || extract(&a, &w, false))
        .await
        .map_err(|e| e.to_string())?;
    let res = match res {
        Ok(_) => check_database(&work.join("giftkeeper.db")).await,
        Err(e) => Err(e),
    };
    let _ = fs::remove_dir_all(&work);
    res
}

/// Replaces the live database and photos with the archive contents. The server must not be running.
pub async fn restore_now(config: &Config, archive: &Path) -> Result<(), String> {
    fs::create_dir_all(config.restore_dir()).map_err(|e| e.to_string())?;
    let work = config.restore_dir().join(format!("work-{}", new_id()));
    let (a, w) = (archive.to_path_buf(), work.clone());
    let extracted = tokio::task::spawn_blocking(move || extract(&a, &w, true))
        .await
        .map_err(|e| e.to_string())?;
    let result = async {
        extracted?;
        check_database(&work.join("giftkeeper.db")).await?;
        let label = timestamp_label();
        let db = config.db_path();
        let move_aside = |src: PathBuf, dst: PathBuf| -> Result<(), String> {
            if src.exists() {
                fs::rename(&src, &dst)
                    .map_err(|e| format!("cannot move {}: {e}", src.display()))?;
            }
            Ok(())
        };
        let db_name = db
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let aside = |suffix: &str| {
            config
                .data_dir
                .join(format!("{db_name}.pre-restore-{label}{suffix}"))
        };
        move_aside(db.clone(), aside(""))?;
        move_aside(
            config.data_dir.join(format!("{db_name}-wal")),
            aside("-wal"),
        )?;
        move_aside(
            config.data_dir.join(format!("{db_name}-shm")),
            aside("-shm"),
        )?;
        fs::rename(work.join("giftkeeper.db"), &db)
            .map_err(|e| format!("cannot install database: {e}"))?;
        move_aside(
            config.photos_dir(),
            config.data_dir.join(format!("photos.pre-restore-{label}")),
        )?;
        fs::rename(work.join("photos"), config.photos_dir())
            .map_err(|e| format!("cannot install photos: {e}"))?;
        Ok::<(), String>(())
    }
    .await;
    let _ = fs::remove_dir_all(&work);
    result
}

pub fn pending_path(config: &Config) -> PathBuf {
    config.restore_dir().join("pending.tar.gz")
}

/// Applies `restore/pending.tar.gz` if present. Runs before the pool is opened.
pub async fn apply_staged_restore(config: &Config) -> Result<(), String> {
    let pending = pending_path(config);
    if !pending.exists() {
        return Ok(());
    }
    tracing::info!("applying staged restore");
    match restore_now(config, &pending).await {
        Ok(()) => {
            let _ = fs::remove_file(&pending);
            tracing::info!("staged restore applied");
        }
        Err(e) => {
            // Keep the broken archive for inspection and start with the existing data.
            let failed = config
                .restore_dir()
                .join(format!("pending.failed-{}.tar.gz", timestamp_label()));
            let _ = fs::rename(&pending, &failed);
            tracing::error!(error = %e, "staged restore failed; continuing with existing data");
        }
    }
    Ok(())
}

/// Stages an uploaded archive (already written to `uploaded`) after validating it.
pub async fn stage_restore(config: &Config, uploaded: &Path) -> Result<(), String> {
    validate_archive(config, uploaded).await?;
    fs::rename(uploaded, pending_path(config)).map_err(|e| format!("cannot stage restore: {e}"))
}
