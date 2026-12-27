//! Calendar maths in days since 1970-01-01, the one place for it.

use std::time::{SystemTime, UNIX_EPOCH};

const DAY_S: u64 = 86_400;

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil `(year, month, day)` of a day count since 1970-01-01.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Days from the front of an ISO date (`2026-11-20` or `2026-11-20T…`).
pub(crate) fn parse_day(iso: &str) -> Option<i64> {
    let mut parts = iso
        .get(..10)?
        .split('-')
        .map(|part| part.parse::<i64>().ok());
    Some(days_from_civil(
        parts.next()??,
        parts.next()??,
        parts.next()??,
    ))
}

/// Unix milliseconds of an ISO time, e.g. `2026-12-26T18:22:10.5+01:00`.
pub(crate) fn instant_ms(iso: &str) -> Option<i64> {
    let day = parse_day(iso)?;
    let number = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let seconds = number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;

    let rest = iso.get(19..)?;
    let zone_at = rest.find(['Z', '+', '-'])?;
    let (fraction, zone) = rest.split_at(zone_at);
    let digits = fraction
        .trim_start_matches('.')
        .chars()
        .chain("000".chars());
    let ms: i64 = digits.take(3).collect::<String>().parse().ok()?;

    Some((day * DAY_S as i64 + seconds - offset_s(zone)?) * 1000 + ms)
}

/// Seconds east of UTC of a zone, e.g. `+01:00` or `Z`.
fn offset_s(zone: &str) -> Option<i64> {
    if zone == "Z" {
        return Some(0);
    }
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let hours: i64 = zone.get(1..3)?.parse().ok()?;
    let minutes: i64 = zone.get(4..6)?.parse().ok()?;

    Some(sign * (hours * 3600 + minutes * 60))
}

/// Today from the clock.
pub(crate) fn clock_today() -> i64 {
    clock_now() / DAY_S as i64
}

/// Now in Unix seconds.
pub(crate) fn clock_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

/// Today. The demo can fix it with `DEMO_TODAY=YYYY-MM-DD`.
pub fn today() -> i64 {
    #[cfg(feature = "demo")]
    if let Some(day) = std::env::var("DEMO_TODAY")
        .ok()
        .and_then(|iso| parse_day(&iso))
    {
        return day;
    }
    clock_today()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-29 as days since 1970-01-01.
    const DAY: i64 = 20_786;

    #[test]
    fn days_and_dates_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 11, 29), DAY);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(DAY), (2026, 11, 29));
        // leap day
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(
            days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28),
            2
        );
    }

    #[test]
    fn years_from_day_counts() {
        assert_eq!(civil_from_days(365).0, 1971);
        // 2024-12-31 and 2025-01-01
        assert_eq!(civil_from_days(20_088).0, 2024);
        assert_eq!(civil_from_days(20_089).0, 2025);
    }

    #[test]
    fn an_instant_is_read_with_its_fraction_and_offset() {
        let ms = |iso| instant_ms(iso);
        assert_eq!(ms("1970-01-01T00:00:01Z"), Some(1_000));
        assert_eq!(ms("1970-01-01T00:00:01.25Z"), Some(1_250));
        assert_eq!(ms("1970-01-01T00:00:01.123456789Z"), Some(1_123));
        assert_eq!(ms("1970-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(ms("1969-12-31T23:30:00-00:30"), Some(0));
        assert_eq!(ms("2026-12-26T18:00:00Z"), Some(1_798_308_000_000));
        assert_eq!(ms("2026-12-26"), None);
        assert_eq!(ms(""), None);
    }

    #[test]
    fn a_day_is_read_from_the_front_of_an_iso_text() {
        assert_eq!(parse_day("2026-11-29"), Some(DAY));
        assert_eq!(parse_day("2026-11-29T12:00:00Z"), Some(DAY));
        assert_eq!(parse_day("2026-11"), None);
        assert_eq!(parse_day("not a date"), None);
    }
}
