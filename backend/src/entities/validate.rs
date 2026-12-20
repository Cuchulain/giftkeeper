//! Field-level validation (docs/api.md "Validation"). Returns the normalised JSON value or a
//! machine-readable error code.

use jiff::civil;
use serde_json::Value;

use super::defs::{Def, Field, ICONS, Kind, MAX_MONEY};

pub const SHORT_MAX: usize = 200;
pub const LONG_MAX: usize = 10_000;
pub const URL_MAX: usize = 2_000;

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Real calendar date `YYYY-MM-DD` (year ≥ 1000).
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (y, m, d) = (&s[0..4], &s[5..7], &s[8..10]);
    if !(digits(y) && digits(m) && digits(d)) {
        return false;
    }
    let (y, m, d): (i16, i8, i8) = (
        y.parse().unwrap_or(0),
        m.parse().unwrap_or(0),
        d.parse().unwrap_or(0),
    );
    y >= 1000 && civil::Date::new(y, m, d).is_ok()
}

/// `--MM-DD` (February 29 is allowed).
pub fn valid_day_of_year(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 7 || &s[0..2] != "--" || b[4] != b'-' {
        return false;
    }
    let (m, d) = (&s[2..4], &s[5..7]);
    if !(digits(m) && digits(d)) {
        return false;
    }
    // Year 2000 is a leap year, so it accepts 02-29.
    civil::Date::new(2000, m.parse().unwrap_or(0), d.parse().unwrap_or(0)).is_ok()
}

pub fn valid_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}

pub fn valid_http_url(s: &str) -> bool {
    let rest = if let Some(r) = s.strip_prefix("https://") {
        r
    } else if let Some(r) = s.strip_prefix("http://") {
        r
    } else {
        // Scheme comparison is case-insensitive.
        let lower = s.get(..8).unwrap_or(s).to_ascii_lowercase();
        if lower.starts_with("https://") {
            &s[8..]
        } else if lower.starts_with("http://") {
            &s[7..]
        } else {
            return false;
        }
    };
    !rest.is_empty()
        && !rest.starts_with('/')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn text_len(s: &str) -> usize {
    s.chars().count()
}

/// Validates and normalises one value. `Value::Null` is returned for cleared nullable fields.
pub fn validate_field(field: &Field, value: &Value) -> Result<Value, &'static str> {
    if value.is_null() {
        return if field.nullable() {
            Ok(Value::Null)
        } else {
            Err("required")
        };
    }
    match field.kind {
        Kind::Text(max) => text(value, max, field.required),
        Kind::Long => text(value, LONG_MAX, field.required),
        Kind::Url => {
            let v = text(value, URL_MAX, field.required)?;
            match &v {
                Value::String(s) if !valid_http_url(s) => Err("invalid"),
                _ => Ok(v),
            }
        }
        Kind::Color => string_with(value, valid_color),
        Kind::Icon => string_with(value, |s| ICONS.contains(&s)),
        Kind::Money => {
            let n = value.as_i64().ok_or("invalid")?;
            if !(0..=MAX_MONEY).contains(&n) {
                return Err("out_of_range");
            }
            Ok(Value::from(n))
        }
        Kind::Date => string_with(value, valid_date),
        Kind::BirthDate => string_with(value, |s| valid_date(s) || valid_day_of_year(s)),
        Kind::DayOfYear => string_with(value, valid_day_of_year),
        Kind::Int(min, max) => {
            let n = value.as_i64().ok_or("invalid")?;
            if n < min || n > max {
                return Err("out_of_range");
            }
            Ok(Value::from(n))
        }
        Kind::Bool => value.as_bool().map(Value::from).ok_or("invalid"),
        Kind::Enum(options) => string_with(value, |s| options.contains(&s)),
        Kind::Ref(_) => string_with(value, crate::util::is_uuid),
    }
}

fn string_with(value: &Value, ok: impl Fn(&str) -> bool) -> Result<Value, &'static str> {
    let s = value.as_str().ok_or("invalid")?;
    if ok(s) {
        Ok(Value::String(s.to_string()))
    } else {
        Err("invalid")
    }
}

fn text(value: &Value, max: usize, required: bool) -> Result<Value, &'static str> {
    let s = value.as_str().ok_or("invalid")?.trim();
    if s.is_empty() {
        return if required {
            Err("required")
        } else {
            Ok(Value::Null)
        };
    }
    if text_len(s) > max {
        return Err("too_long");
    }
    Ok(Value::String(s.to_string()))
}

/// Default value of a field for create, if it has one.
pub fn default_value(field: &Field) -> Option<Value> {
    match field.default {
        Def::None => None,
        Def::Str(s) => Some(Value::from(s)),
        Def::Int(i) => Some(Value::from(i)),
        Def::Bool(b) => Some(Value::from(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::defs::{EVENT, GIFT, PERSON};
    use serde_json::json;

    fn check(
        def: &crate::entities::defs::EntityDef,
        field: &str,
        v: Value,
    ) -> Result<Value, &'static str> {
        validate_field(def.field(field).unwrap(), &v)
    }

    #[test]
    fn dates() {
        assert!(valid_date("2026-12-24"));
        assert!(valid_date("2028-02-29"));
        assert!(!valid_date("2026-02-29"));
        assert!(!valid_date("2026-13-01"));
        assert!(!valid_date("2026-1-01"));
        assert!(!valid_date("26-01-01"));
        assert!(valid_day_of_year("--02-29"));
        assert!(!valid_day_of_year("--02-30"));
        assert!(!valid_day_of_year("-02-10"));
        assert_eq!(
            check(&PERSON, "birth_date", json!("--06-15")),
            Ok(json!("--06-15"))
        );
        assert_eq!(
            check(&PERSON, "birth_date", json!("1990-06-15")),
            Ok(json!("1990-06-15"))
        );
        assert_eq!(
            check(&PERSON, "birth_date", json!("1990-06-31")),
            Err("invalid")
        );
        assert_eq!(
            check(&PERSON, "name_day", json!("1990-06-15")),
            Err("invalid")
        );
    }

    #[test]
    fn text_rules() {
        assert_eq!(check(&GIFT, "title", json!("  Book  ")), Ok(json!("Book")));
        assert_eq!(check(&GIFT, "title", json!("   ")), Err("required"));
        assert_eq!(check(&GIFT, "title", Value::Null), Err("required"));
        assert_eq!(
            check(&GIFT, "title", json!("x".repeat(201))),
            Err("too_long")
        );
        assert_eq!(
            check(&GIFT, "title", json!("ž".repeat(200))),
            Ok(json!("ž".repeat(200)))
        );
        assert_eq!(check(&GIFT, "store", json!("  ")), Ok(Value::Null));
        assert_eq!(
            check(&GIFT, "description", json!("x".repeat(10_001))),
            Err("too_long")
        );
        assert_eq!(check(&GIFT, "title", json!(5)), Err("invalid"));
    }

    #[test]
    fn urls() {
        assert_eq!(
            check(&GIFT, "url", json!("https://example.com/a?b=1")),
            Ok(json!("https://example.com/a?b=1"))
        );
        assert_eq!(
            check(&GIFT, "url", json!("HTTP://example.com")),
            Ok(json!("HTTP://example.com"))
        );
        assert_eq!(
            check(&GIFT, "url", json!("javascript:alert(1)")),
            Err("invalid")
        );
        assert_eq!(
            check(&GIFT, "url", json!("ftp://example.com")),
            Err("invalid")
        );
        assert_eq!(check(&GIFT, "url", json!("https://")), Err("invalid"));
        assert_eq!(
            check(&GIFT, "url", json!("https://exa mple.com")),
            Err("invalid")
        );
        assert_eq!(
            check(
                &GIFT,
                "tracking_url",
                json!(format!("https://e.com/{}", "a".repeat(2000)))
            ),
            Err("too_long")
        );
    }

    #[test]
    fn money_and_ints() {
        assert_eq!(check(&GIFT, "actual_price", json!(12900)), Ok(json!(12900)));
        assert_eq!(check(&GIFT, "actual_price", json!(-1)), Err("out_of_range"));
        assert_eq!(
            check(&GIFT, "actual_price", json!(100_000_000_001i64)),
            Err("out_of_range")
        );
        assert_eq!(
            check(&GIFT, "actual_price", json!(100_000_000_000i64)),
            Ok(json!(100_000_000_000i64))
        );
        assert_eq!(check(&GIFT, "actual_price", json!(12.5)), Err("invalid"));
        assert_eq!(check(&GIFT, "actual_price", json!("12")), Err("invalid"));
        assert_eq!(check(&EVENT, "year", json!(1899)), Err("out_of_range"));
        assert_eq!(check(&EVENT, "year", json!(2200)), Ok(json!(2200)));
    }

    #[test]
    fn enums_colors_icons_bools() {
        assert_eq!(
            check(&GIFT, "status", json!("wrapped")),
            Ok(json!("wrapped"))
        );
        assert_eq!(check(&GIFT, "status", json!("lost")), Err("invalid"));
        assert_eq!(check(&GIFT, "status", Value::Null), Err("required"));
        assert_eq!(
            check(&EVENT, "color", json!("#aBc123")),
            Ok(json!("#aBc123"))
        );
        assert_eq!(check(&EVENT, "color", json!("#abc")), Err("invalid"));
        assert_eq!(check(&EVENT, "color", json!("red")), Err("invalid"));
        assert_eq!(
            check(&EVENT, "icon", json!("tree-pine")),
            Ok(json!("tree-pine"))
        );
        assert_eq!(check(&EVENT, "icon", json!("skull")), Err("invalid"));
        assert_eq!(check(&EVENT, "recurring", json!(true)), Ok(json!(true)));
        assert_eq!(check(&EVENT, "recurring", json!(1)), Err("invalid"));
        assert_eq!(
            check(&EVENT, "season_id", json!("not-a-uuid")),
            Err("invalid")
        );
    }
}
