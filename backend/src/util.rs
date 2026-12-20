//! Small shared helpers: clock, ids, tokens, hashing.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use sha2::{Digest, Sha256};

pub const TS_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.3fZ";

pub fn format_ts(ts: Timestamp) -> String {
    ts.strftime(TS_FORMAT).to_string()
}

/// Current time as RFC 3339 UTC with milliseconds.
pub fn now_ts() -> String {
    format_ts(Timestamp::now())
}

/// Timestamp `secs` seconds from now (may be negative).
pub fn ts_offset_secs(secs: i64) -> String {
    let ts = Timestamp::now()
        .checked_add(SignedDuration::from_secs(secs))
        .unwrap_or_else(|_| Timestamp::now());
    format_ts(ts)
}

pub fn new_id() -> String {
    uuid::Uuid::now_v7().hyphenated().to_string()
}

/// Strict check for lowercase hyphenated UUIDs (the id format of the API).
pub fn is_uuid(s: &str) -> bool {
    match uuid::Uuid::parse_str(s) {
        Ok(u) => u.hyphenated().to_string() == s,
        Err(_) => false,
    }
}

/// 256-bit random token, hex encoded (cookie and header safe).
pub fn random_token() -> String {
    let bytes: [u8; 32] = rand::random();
    hex::encode(bytes)
}

pub fn sha256_hex(input: &str) -> String {
    hex::encode(Sha256::digest(input.as_bytes()))
}

pub fn timezone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or_else(|_| TimeZone::get("Europe/Prague").expect("bundled tzdb"))
}

pub fn is_valid_timezone(name: &str) -> bool {
    TimeZone::get(name).is_ok()
}

/// Today's calendar date in the given IANA time zone.
pub fn today_in(tz_name: &str) -> Date {
    Timestamp::now().to_zoned(timezone(tz_name)).date()
}

/// Constant-time byte comparison.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_has_millis_and_z() {
        let ts = now_ts();
        assert_eq!(ts.len(), 24, "{ts}");
        assert!(ts.ends_with('Z'));
    }

    #[test]
    fn uuid_check_is_strict() {
        assert!(is_uuid("0190f5c0-1234-7abc-8def-0123456789ab"));
        assert!(!is_uuid("0190F5C0-1234-7ABC-8DEF-0123456789AB"));
        assert!(!is_uuid("0190f5c012347abc8def0123456789ab"));
        assert!(!is_uuid("nope"));
    }

    #[test]
    fn tokens_are_unique_and_long() {
        assert_ne!(random_token(), random_token());
        assert_eq!(random_token().len(), 64);
    }
}
