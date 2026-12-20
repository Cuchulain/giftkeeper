//! December solstice date (Jean Meeus, "Astronomical Algorithms", ch. 27) for the Yule template.

use jiff::Timestamp;
use jiff::civil::Date;

use crate::util::timezone;

/// (A, B, C) of Meeus Table 27.C: S = Σ A·cos(B + C·T), angles in degrees.
const TERMS: [(f64, f64, f64); 24] = [
    (485.0, 324.96, 1934.136),
    (203.0, 337.23, 32964.467),
    (199.0, 342.08, 20.186),
    (182.0, 27.85, 445267.112),
    (156.0, 73.14, 45036.886),
    (136.0, 171.52, 22518.443),
    (77.0, 222.54, 65928.934),
    (74.0, 296.72, 3034.906),
    (70.0, 243.58, 9037.513),
    (58.0, 119.81, 33718.147),
    (52.0, 297.17, 150.678),
    (50.0, 21.02, 2281.226),
    (45.0, 247.54, 29929.562),
    (44.0, 325.15, 31555.956),
    (29.0, 60.93, 4443.417),
    (18.0, 155.12, 67555.328),
    (17.0, 288.79, 4562.452),
    (16.0, 198.04, 62894.029),
    (14.0, 199.76, 31436.921),
    (12.0, 95.39, 14577.848),
    (12.0, 287.11, 31931.756),
    (12.0, 320.81, 34777.259),
    (9.0, 227.73, 1222.114),
    (8.0, 15.45, 16859.074),
];

/// Julian Ephemeris Day (dynamical time) of the December solstice.
fn solstice_jde(year: i32) -> f64 {
    let y = (f64::from(year) - 2000.0) / 1000.0;
    let jde0 = 2_451_900.059_52 + 365_242.740_49 * y - 0.062_23 * y * y - 0.008_23 * y.powi(3)
        + 0.000_32 * y.powi(4);
    let t = (jde0 - 2_451_545.0) / 36_525.0;
    let w = (35_999.373 * t - 2.47).to_radians();
    let dl = 1.0 + 0.0334 * w.cos() + 0.0007 * (2.0 * w).cos();
    let s: f64 = TERMS
        .iter()
        .map(|(a, b, c)| a * (b + c * t).to_radians().cos())
        .sum();
    jde0 + 0.00001 * s / dl
}

/// Approximate ΔT = TT − UT in seconds (Espenak & Meeus polynomial, 2005–2050 and a sane
/// extrapolation elsewhere; the error is far below the minutes-level accuracy needed here).
fn delta_t(year: i32) -> f64 {
    let t = f64::from(year) - 2000.0;
    62.92 + 0.322_17 * t + 0.005_589 * t * t
}

/// Instant of the December solstice.
pub fn december_solstice(year: i32) -> Timestamp {
    let jde = solstice_jde(year);
    let unix_tt = (jde - 2_440_587.5) * 86_400.0;
    let unix_ut = unix_tt - delta_t(year);
    let secs = unix_ut.round() as i64;
    Timestamp::from_second(secs).expect("solstice timestamp in range")
}

/// Calendar date of the December solstice in the given IANA time zone.
pub fn december_solstice_date(year: i32, tz_name: &str) -> Date {
    december_solstice(year).to_zoned(timezone(tz_name)).date()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates_in_prague() {
        let cases = [
            (2025, "2025-12-21"),
            (2026, "2026-12-21"),
            (2027, "2027-12-22"),
            (2028, "2028-12-21"),
        ];
        for (year, expected) in cases {
            assert_eq!(
                december_solstice_date(year, "Europe/Prague").to_string(),
                expected,
                "year {year}"
            );
        }
    }

    #[test]
    fn instant_is_within_minutes_of_published_value() {
        // 2026-12-21 20:50 UTC (published: 20:50 UTC) – allow 10 minutes of algorithm error.
        let published = "2026-12-21T20:50:00Z".parse::<Timestamp>().unwrap();
        let diff = (december_solstice(2026).as_second() - published.as_second()).abs();
        assert!(diff < 600, "off by {diff}s");
    }
}
