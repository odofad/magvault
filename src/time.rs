//! Date and time helpers (std only). Magvault stores UTC everywhere (log day boundary
//! is UTC). Local time is used for the guessed shoot day (a calendar date as the camera
//! crew saw it) and for what the operator sees (`date_text`, `when`).

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn system_time_secs(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

/// Days since 1970-01-01 -> (year, month, day). Howard Hinnant's civil_from_days.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub struct Utc {
    pub y: i64,
    pub mo: u32,
    pub d: u32,
    pub h: u32,
    pub mi: u32,
    pub s: u32,
}

pub fn utc(secs: i64) -> Utc {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, mo, d) = civil_from_days(days);
    Utc { y, mo, d, h: (rem / 3600) as u32, mi: (rem % 3600 / 60) as u32, s: (rem % 60) as u32 }
}

/// `2026-11-22T19:21:03Z`
pub fn iso_utc(secs: i64) -> String {
    let t = utc(secs);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.y, t.mo, t.d, t.h, t.mi, t.s)
}

/// `2026-11-22` (UTC day, used for log file names)
pub fn utc_date(secs: i64) -> String {
    let t = utc(secs);
    format!("{:04}-{:02}-{:02}", t.y, t.mo, t.d)
}

/// `20261122-192103` (UTC), the magcard backup stamp from PLAN.md "Conflict handling".
pub fn backup_stamp(secs: i64) -> String {
    let t = utc(secs);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s)
}

/// The time in a [`backup_stamp`]; `None` for anything else.
pub fn parse_backup_stamp(s: &str) -> Option<i64> {
    let digits = |r: std::ops::Range<usize>| s.get(r).filter(|d| d.bytes().all(|b| b.is_ascii_digit()));
    let (d, t) = (digits(0..8)?, digits(9..15)?);
    let iso = format!("{}-{}-{}T{}:{}:{}Z", &d[..4], &d[4..6], &d[6..], &t[..2], &t[2..4], &t[4..]);
    parse_iso(&iso).filter(|at| backup_stamp(*at) == s)
}

/// `2026-11-22_192103Z`, the date/time part of an ASC MHL manifest file name.
pub fn mhl_name_stamp(secs: i64) -> String {
    let t = utc(secs);
    format!("{:04}-{:02}-{:02}_{:02}{:02}{:02}Z", t.y, t.mo, t.d, t.h, t.mi, t.s)
}

/// Parse an ISO-8601 date-time as produced by ffprobe (`2025-05-20T14:02:11.000000Z`,
/// `2025-05-20 14:02:11`, or with a `+02:00` offset). No offset means UTC.
pub fn parse_iso(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 19 {
        return None;
    }
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, se) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(r) = rest.strip_prefix('.') {
        let n = r.bytes().take_while(|b| b.is_ascii_digit()).count();
        rest = &r[n..];
    }
    let offset = match rest {
        "" | "Z" | "z" => 0,
        r if (r.starts_with('+') || r.starts_with('-')) && r.len() >= 6 => {
            let sign = if r.starts_with('-') { -1 } else { 1 };
            let oh: i64 = r.get(1..3)?.parse().ok()?;
            let om: i64 = r.get(4..6)?.parse().ok()?;
            sign * (oh * 3600 + om * 60)
        }
        _ => return None,
    };
    Some(days_from_civil(y, mo as u32, d as u32) * 86_400 + h * 3600 + mi * 60 + se - offset)
}

/// Parse `YYYY-MM-DD` (operator input) into (y, m, d), validating the calendar date.
pub fn parse_date(s: &str) -> Option<(i64, u32, u32)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: u32 = s[5..7].parse().ok()?;
    let d: u32 = s[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    // Round-trip through days to reject 2025-02-30 and friends.
    let (y2, m2, d2) = civil_from_days(days_from_civil(y, m, d));
    if (y2, m2, d2) != (y, m, d) {
        return None;
    }
    Some((y, m, d))
}

/// Local date and time of an epoch second, using the machine's time zone:
/// (year, month, day, hour, minute, second).
pub fn local(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    crate::sys::localtime(secs).unwrap_or_else(|| {
        let t = utc(secs);
        (t.y, t.mo, t.d, t.h, t.mi, t.s)
    })
}

/// The epoch second of a local date and time, given as if it were UTC (a camera's own clock
/// says no time zone: it is taken as this machine's).
pub fn from_local(as_utc: i64) -> i64 {
    let ahead = |secs: i64| {
        let (y, mo, d, h, mi, s) = local(secs);
        parse_iso(&format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")).map_or(0, |shown| shown - secs)
    };
    // Twice: near a change of the clocks the first guess can be on its wrong side.
    let near = as_utc - ahead(as_utc);
    as_utc - ahead(near)
}

/// Local calendar date of an epoch second, using the machine's time zone.
pub fn local_date(secs: i64) -> (i64, u32, u32) {
    let (y, m, d, ..) = local(secs);
    (y, m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A date as a person reads it, the one form there is (PLAN.md D64): `27 Nov 2026`. Stored
/// values (mag card, database, logs) stay ISO / UTC.
pub fn date_text(y: i64, m: u32, d: u32) -> String {
    let month = MONTHS.get((m as usize).wrapping_sub(1)).copied().unwrap_or("?");
    format!("{d} {month} {y:04}")
}

/// A stored day `YYYY-MM-DD` as a person reads it (unchanged when it does not parse).
pub fn day_text(iso: &str) -> String {
    parse_date(iso).map_or_else(|| iso.to_string(), |(y, m, d)| date_text(y, m, d))
}

/// Local date and time of an epoch second, to the minute: `28 Nov 2026 01:12`.
pub fn when(secs: i64) -> String {
    let (y, m, d, h, mi, _) = local(secs);
    format!("{} {h:02}:{mi:02}", date_text(y, m, d))
}

/// A stored time (ISO, UTC) as [`when`] shows it (unchanged when it does not parse).
pub fn stored_when(iso: &str) -> String {
    parse_iso(iso).map_or_else(|| iso.to_string(), when)
}

/// A camera's own date and time, as its photo has it (`2026-11-27T06:41:12`, no time zone):
/// `27 Nov 2026 06:41:12`.
pub fn camera_when(stored: &str) -> String {
    stored.split_once('T').map_or_else(|| stored.to_string(), |(day, clock)| format!("{} {clock}", day_text(day)))
}

/// Local date and time of an epoch second, with its seconds: `28 Nov 2026  01:12:07`.
pub fn now_line(secs: i64) -> String {
    let (y, m, d, h, mi, s) = local(secs);
    format!("{}  {h:02}:{mi:02}:{s:02}", date_text(y, m, d))
}

/// A date a person typed as ISO `YYYY-MM-DD`: `27 Nov 2026`, `27/11/2026` or ISO.
pub fn read_date(s: &str) -> Option<String> {
    let s = s.trim();
    if parse_date(s).is_some() {
        return Some(s.to_string());
    }
    let p: Vec<&str> = s.split(['/', ' ']).filter(|p| !p.is_empty()).collect();
    let [d, m, y] = p.as_slice() else { return None };
    // The month's name in any letter case, short or whole.
    let named = |m: &str| {
        let short: String = m.chars().take(3).collect();
        MONTHS.iter().position(|x| x.eq_ignore_ascii_case(&short)).map(|i| i as u32 + 1)
    };
    let month = m.parse().ok().or_else(|| named(m))?;
    let (y, d): (i64, u32) = (y.parse().ok()?, d.parse().ok()?);
    let iso = format!("{y:04}-{month:02}-{d:02}");
    parse_date(&iso).map(|_| iso)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_time_goes_there_and_back() {
        for secs in [0, 1_795_760_472, 1_774_000_000] {
            let (y, mo, d, h, mi, s) = local(from_local(secs));
            let t = utc(secs);
            assert_eq!((y, mo, d, h, mi, s), (t.y, t.mo, t.d, t.h, t.mi, t.s));
        }
    }

    #[test]
    fn roundtrip_days() {
        for days in [-1000i64, -1, 0, 1, 10_957, 20_000, 30_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_414), (2025, 11, 22));
    }

    #[test]
    fn formats() {
        assert_eq!(iso_utc(1_763_839_263), "2025-11-22T19:21:03Z");
        assert_eq!(backup_stamp(1_763_839_263), "20251122-192103");
        assert_eq!(mhl_name_stamp(1_763_839_263), "2025-11-22_192103Z");
    }

    #[test]
    fn parse_ffprobe_times() {
        assert_eq!(parse_iso("2025-11-22T19:21:03.000000Z"), Some(1_763_839_263));
        assert_eq!(parse_iso("2025-11-22 19:21:03"), Some(1_763_839_263));
        assert_eq!(parse_iso("2025-11-22T21:21:03+02:00"), Some(1_763_839_263));
        assert_eq!(parse_iso("garbage"), None);
    }

    #[test]
    fn a_person_reads_one_form_and_may_type_three() {
        assert_eq!(date_text(2026, 11, 28), "28 Nov 2026");
        assert_eq!(day_text("2026-01-05"), "5 Jan 2026");
        assert_eq!(day_text("?"), "?");
        assert_eq!(camera_when("2026-11-27T06:41:12"), "27 Nov 2026 06:41:12");
        assert_eq!(stored_when("not a time"), "not a time");
        let at = parse_iso("2026-11-27T10:00:00Z").unwrap();
        assert!(stored_when("2026-11-27T10:00:00Z").starts_with("27 Nov 2026 ") && when(at).ends_with(":00"));
        for typed in ["27/11/2026", "2026-11-27", "27 Nov 2026", " 27 november 2026"] {
            assert_eq!(read_date(typed).as_deref(), Some("2026-11-27"), "{typed}");
        }
        for wrong in ["31/02/2026", "27 Nox 2026", "27 Nov", ""] {
            assert_eq!(read_date(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn dates() {
        assert_eq!(parse_date("2025-05-20"), Some((2025, 5, 20)));
        assert_eq!(parse_date("2025-02-30"), None);
        assert_eq!(parse_date("20250520"), None);
    }
}
