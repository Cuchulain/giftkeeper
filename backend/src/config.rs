//! Configuration from `GIFTKEEPER_*` environment variables.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: String,
    pub data_dir: PathBuf,
    pub static_dir: PathBuf,
    pub cookie_secure: bool,
    pub public_url: Option<String>,
    pub setup_token: Option<String>,
    pub session_ttl_days: i64,
    pub trust_proxy: bool,
    pub max_upload_mb: u64,
    pub log: String,
    pub log_format: LogFormat,
}

fn parse_bool(key: &str, v: &str) -> Result<bool, String> {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(format!("{key}: expected true/false, got '{v}'")),
    }
}

impl Config {
    pub fn from_env() -> Result<Config, String> {
        Config::from_lookup(|k| std::env::var(k).ok())
    }

    /// Builds the configuration from any key lookup; empty values count as unset.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Config, String> {
        let get = |k: &str| get(k).filter(|v| !v.trim().is_empty());
        let num = |k: &str, default: i64| -> Result<i64, String> {
            match get(k) {
                None => Ok(default),
                Some(v) => v
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| format!("{k}: expected an integer, got '{v}'")),
            }
        };
        let boolean = |k: &str, default: bool| -> Result<bool, String> {
            match get(k) {
                None => Ok(default),
                Some(v) => parse_bool(k, &v),
            }
        };
        let log_format = match get("GIFTKEEPER_LOG_FORMAT").as_deref().map(str::trim) {
            None | Some("text") => LogFormat::Text,
            Some("json") => LogFormat::Json,
            Some(other) => {
                return Err(format!(
                    "GIFTKEEPER_LOG_FORMAT: expected text|json, got '{other}'"
                ));
            }
        };
        let ttl = num("GIFTKEEPER_SESSION_TTL_DAYS", 30)?;
        let max_upload = num("GIFTKEEPER_MAX_UPLOAD_MB", 10)?;
        if !(1..=3650).contains(&ttl) {
            return Err("GIFTKEEPER_SESSION_TTL_DAYS must be between 1 and 3650".into());
        }
        if !(1..=200).contains(&max_upload) {
            return Err("GIFTKEEPER_MAX_UPLOAD_MB must be between 1 and 200".into());
        }
        Ok(Config {
            bind: get("GIFTKEEPER_BIND").unwrap_or_else(|| "0.0.0.0:8080".into()),
            data_dir: PathBuf::from(get("GIFTKEEPER_DATA_DIR").unwrap_or_else(|| "/data".into())),
            static_dir: PathBuf::from(
                get("GIFTKEEPER_STATIC_DIR").unwrap_or_else(|| "/app/static".into()),
            ),
            cookie_secure: boolean("GIFTKEEPER_COOKIE_SECURE", true)?,
            public_url: get("GIFTKEEPER_PUBLIC_URL")
                .map(|u| u.trim().trim_end_matches('/').to_string()),
            setup_token: get("GIFTKEEPER_SETUP_TOKEN"),
            session_ttl_days: ttl,
            trust_proxy: boolean("GIFTKEEPER_TRUST_PROXY", false)?,
            max_upload_mb: max_upload as u64,
            log: get("GIFTKEEPER_LOG").unwrap_or_else(|| "info".into()),
            log_format,
        })
    }

    /// Defaults suitable for integration tests (insecure cookie, temp dirs supplied by the caller).
    pub fn for_tests(data_dir: &Path) -> Config {
        Config {
            bind: "127.0.0.1:0".into(),
            data_dir: data_dir.to_path_buf(),
            static_dir: data_dir.join("static"),
            cookie_secure: false,
            public_url: None,
            setup_token: None,
            session_ttl_days: 30,
            trust_proxy: false,
            max_upload_mb: 10,
            log: "warn".into(),
            log_format: LogFormat::Text,
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("giftkeeper.db")
    }
    pub fn photos_dir(&self) -> PathBuf {
        self.data_dir.join("photos")
    }
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
    pub fn restore_dir(&self) -> PathBuf {
        self.data_dir.join("restore")
    }
    pub fn max_upload_bytes(&self) -> usize {
        (self.max_upload_mb as usize) * 1024 * 1024
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn cfg(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| m.get(k).cloned())
    }

    #[test]
    fn defaults() {
        let c = cfg(&[]).unwrap();
        assert_eq!(c.bind, "0.0.0.0:8080");
        assert!(c.cookie_secure);
        assert_eq!(c.session_ttl_days, 30);
        assert!(c.public_url.is_none());
    }

    #[test]
    fn empty_values_are_unset() {
        let c = cfg(&[
            ("GIFTKEEPER_PUBLIC_URL", ""),
            ("GIFTKEEPER_SETUP_TOKEN", "  "),
            ("GIFTKEEPER_BIND", ""),
        ])
        .unwrap();
        assert!(c.public_url.is_none());
        assert!(c.setup_token.is_none());
        assert_eq!(c.bind, "0.0.0.0:8080");
    }

    #[test]
    fn rejects_garbage() {
        assert!(cfg(&[("GIFTKEEPER_COOKIE_SECURE", "maybe")]).is_err());
        assert!(cfg(&[("GIFTKEEPER_SESSION_TTL_DAYS", "0")]).is_err());
    }
}
