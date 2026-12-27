//! Sizes as people read them in Vietnamese.
//!
//! File Explorer counts in 1024s but writes "GB", so we do the same: otherwise
//! our numbers would never agree with the ones users check them against.

use chrono::{DateTime, Local, TimeZone};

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

/// Whole units, for places with little room: "78 GB", "1,5 TB".
pub fn bytes_short(n: u64) -> String {
    let text = bytes(n);
    match text.split_once(',') {
        Some((whole, rest)) if !rest.ends_with("TB") => {
            // Round, but never up to "1024 GB".
            let up = rest.as_bytes()[0] >= b'5' && whole != "1023";
            let whole = whole.parse::<u32>().unwrap_or(0) + u32::from(up);
            format!("{whole}{}", &rest[1..])
        }
        _ => text,
    }
}

/// Minutes and seconds: "0:26", "12:05", "1:02:03".
pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// How long something took: "3 giây", "2 phút 5 giây".
pub fn duration(seconds: u64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, 0) => "chưa tới 1 giây".into(),
        (0, s) => format!("{s} giây"),
        (m, 0) => format!("{m} phút"),
        (m, s) => format!("{m} phút {s} giây"),
    }
}

/// What is left of a wait: "Sắp xong", "Còn khoảng 40 giây", "Còn khoảng 3 phút".
/// Rounded up, as it is only a guess.
pub fn left(seconds: u64) -> String {
    match seconds {
        0..=5 => "Sắp xong".into(),
        6..=55 => format!("Còn khoảng {} giây", seconds.div_ceil(5) * 5),
        56..=3540 => format!("Còn khoảng {} phút", seconds.div_ceil(60)),
        _ => {
            let tens = seconds.div_ceil(600);
            match (tens / 6, tens % 6 * 10) {
                (h, 0) => format!("Còn khoảng {h} giờ"),
                (h, m) => format!("Còn khoảng {h} giờ {m} phút"),
            }
        }
    }
}

/// "2 giờ trước". A clock set back reads as "vừa xong".
pub fn ago(at: i64, now: i64) -> String {
    match (now - at).max(0) {
        0..60 => "vừa xong".into(),
        s @ 60..3600 => format!("{} phút trước", s / 60),
        s @ 3600..86_400 => format!("{} giờ trước", s / 3600),
        s => format!("{} ngày trước", s / 86_400),
    }
}

/// "17/12", for axes.
pub fn day_month(at: i64) -> String {
    local(at).map_or_else(String::new, |t| t.format("%d/%m").to_string())
}

/// "hôm nay" or "ngày 17/12", with the year when it is not this one.
pub fn day(at: i64, now: i64) -> String {
    let (Some(then), Some(now)) = (local(at), local(now)) else {
        return "không rõ ngày".into();
    };
    if then.date_naive() == now.date_naive() {
        "hôm nay".into()
    } else if then.format("%Y").to_string() == now.format("%Y").to_string() {
        then.format("ngày %d/%m").to_string()
    } else {
        then.format("ngày %d/%m/%Y").to_string()
    }
}

fn local(at: i64) -> Option<DateTime<Local>> {
    Local.timestamp_opt(at, 0).earliest()
}

/// Local date and time of a Unix timestamp: "24/12/2026 17:40".
pub fn date_time(at: i64) -> String {
    match local(at) {
        Some(time) => time.format("%d/%m/%Y %H:%M").to_string(),
        None => "không rõ".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn time_left() {
        assert_eq!(left(3), "Sắp xong");
        assert_eq!(left(31), "Còn khoảng 35 giây");
        assert_eq!(left(56), "Còn khoảng 1 phút");
        assert_eq!(left(121), "Còn khoảng 3 phút");
        assert_eq!(left(3541), "Còn khoảng 1 giờ");
        assert_eq!(left(4000), "Còn khoảng 1 giờ 10 phút");
    }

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
    fn short_sizes() {
        assert_eq!(bytes_short(78 * GIB + GIB / 3), "78 GB");
        assert_eq!(bytes_short(78 * GIB + GIB / 2), "79 GB");
        assert_eq!(bytes_short(1023 * GIB + GIB * 9 / 10), "1023 GB");
        assert_eq!(bytes_short(1536 * GIB), "1,5 TB");
        assert_eq!(bytes_short(12), "12 byte");
    }

    #[test]
    fn times() {
        assert_eq!(clock(26), "0:26");
        assert_eq!(clock(3723), "1:02:03");
        assert_eq!(duration(0), "chưa tới 1 giây");
        assert_eq!(duration(41), "41 giây");
        assert_eq!(duration(125), "2 phút 5 giây");
        assert_eq!(ago(100, 90), "vừa xong");
        assert_eq!(ago(0, 7300), "2 giờ trước");
        assert_eq!(ago(0, 3 * 86_400), "3 ngày trước");
        let at = |y, d| {
            Local
                .with_ymd_and_hms(y, 12, d, 9, 0, 0)
                .unwrap()
                .timestamp()
        };
        assert_eq!(day(at(2026, 24), at(2026, 24)), "hôm nay");
        assert_eq!(day(at(2026, 17), at(2026, 24)), "ngày 17/12");
        assert_eq!(day(at(2025, 17), at(2026, 24)), "ngày 17/12/2025");
        assert_eq!(day_month(at(2026, 4)), "04/12");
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
