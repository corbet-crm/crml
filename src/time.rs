// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! Days and durations, in UTC. Times are seconds since 1970-01-01.

const DAY: i64 = 86_400;

/// Days from 1970-01-01 to a civil date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `2024-03-18`.
pub fn day(epoch: i64) -> String {
    let (y, m, d) = civil_from_days(epoch.div_euclid(DAY));
    format!("{y:04}-{m:02}-{d:02}")
}

fn number(text: &str, digits: usize) -> Option<i64> {
    (text.len() == digits && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn parse_date(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let y = number(parts.next()?, 4)?;
    let m = number(parts.next()?, 2)?;
    let d = number(parts.next()?, 2)?;
    let days = days_from_civil(y, m, d);
    // a date that does not exist (the 31st of April) does not come back the same
    (parts.next().is_none() && civil_from_days(days) == (y, m, d)).then_some(days)
}

/// `2024-03-18` or `2024-03-18T12:00:00` with `Z`, an offset, or nothing (then UTC).
pub fn parse(text: &str) -> Option<i64> {
    let Some((date, rest)) = text.split_once('T') else {
        return parse_date(text).map(|d| d * DAY);
    };
    let (time, offset) = match rest.find(['Z', '+', '-']) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "Z"),
    };
    let mut parts = time.split('.').next()?.split(':');
    let h = number(parts.next()?, 2)?;
    let min = number(parts.next()?, 2)?;
    let s = number(parts.next().unwrap_or("00"), 2)?;
    if parts.next().is_some() || h > 23 || min > 59 || s > 60 {
        return None;
    }
    let shift = if offset == "Z" {
        0
    } else {
        let (hh, mm) = offset[1..].split_once(':')?;
        let v = number(hh, 2)? * 3600 + number(mm, 2)? * 60;
        if offset.starts_with('-') { -v } else { v }
    };
    Some(parse_date(date)? * DAY + h * 3600 + min * 60 + s - shift)
}

/// A span such as `90d`, `6w`, `12m` or `2y` before `now`.
pub fn before(now: i64, span: &str) -> Option<i64> {
    let at = span.len().checked_sub(1)?;
    if !span.is_char_boundary(at) {
        return None;
    }
    let (count, unit) = span.split_at(at);
    let n: i64 = count.parse().ok().filter(|n| (0..=100_000).contains(n))?;
    let months = match unit {
        "d" => return Some(now - n * DAY),
        "w" => return Some(now - n * 7 * DAY),
        "m" => n,
        "y" => n * 12,
        _ => return None,
    };
    let (y, m, d) = civil_from_days(now.div_euclid(DAY));
    let total = y * 12 + (m - 1) - months;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let last = days_from_civil(y + i64::from(m == 12), m % 12 + 1, 1) - days_from_civil(y, m, 1);
    Some(days_from_civil(y, m, d.min(last)) * DAY + now.rem_euclid(DAY))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_spans() {
        assert_eq!(
            parse("2024-03-18T12:00:00Z"),
            parse("2024-03-18T13:00:00+01:00")
        );
        assert_eq!(day(parse("2024-03-18").unwrap()), "2024-03-18");
        assert_eq!(parse("2024-04-31"), None);
        assert_eq!(parse("yesterday"), None);
        let end = parse("2024-03-31").unwrap();
        assert_eq!(day(before(end, "1m").unwrap()), "2024-02-29");
        assert_eq!(day(before(end, "1y").unwrap()), "2023-03-31");
        assert_eq!(day(before(end, "2w").unwrap()), "2024-03-17");
        assert_eq!(before(end, "soon"), None);
    }
}
