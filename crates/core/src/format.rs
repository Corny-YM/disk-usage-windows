//! Sizes as people read them in Vietnamese.
//!
//! File Explorer counts in 1024s but writes "GB", so we do the same: otherwise
//! our numbers would never agree with the ones users check them against.

use chrono::{Local, TimeZone};

const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];

/// One decimal and a comma: "142,6 GB".
pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} byte");
    }
    let mut value = n as f64 / 1024.0;
    let mut unit = 0;
    // 1023.95 and up would print as "1024,0"; move to the next unit instead.
    while value >= 1023.95 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
}

/// Signed change with a real minus sign: "+9,8 GB", "−2,4 GB".
pub fn delta(n: i64) -> String {
    let sign = if n < 0 { '−' } else { '+' };
    format!("{sign}{}", bytes(n.unsigned_abs()))
}

/// Thousands separated by dots: "418.212".
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    out
}

/// Local date and time of a Unix timestamp: "24/12/2026 17:40".
pub fn date_time(at: i64) -> String {
    match Local.timestamp_opt(at, 0).earliest() {
        Some(time) => time.format("%d/%m/%Y %H:%M").to_string(),
        None => "không rõ".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn sizes() {
        assert_eq!(bytes(0), "0 byte");
        assert_eq!(bytes(1023), "1023 byte");
        assert_eq!(bytes(1024), "1,0 KB");
        assert_eq!(bytes(78 * GIB), "78,0 GB");
        assert_eq!(bytes(3 * 1024 * GIB / 2), "1,5 TB");
    }

    #[test]
    fn never_shows_1024_of_a_unit() {
        assert_eq!(bytes(1024 * 1024 - 1), "1,0 MB");
        assert_eq!(bytes(GIB - 1), "1,0 GB");
    }

    #[test]
    fn counts() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1000), "1.000");
        assert_eq!(count(1_234_567), "1.234.567");
    }

    #[test]
    fn dates() {
        let at = Local.with_ymd_and_hms(2026, 12, 4, 7, 5, 9).unwrap();
        assert_eq!(date_time(at.timestamp()), "04/12/2026 07:05");
        assert_eq!(date_time(i64::MAX), "không rõ");
    }

    #[test]
    fn deltas() {
        assert_eq!(delta(2 * GIB as i64), "+2,0 GB");
        assert_eq!(delta(-(GIB as i64) / 2), "−512,0 MB");
        assert_eq!(delta(i64::MIN), "−8388608,0 TB");
    }
}
