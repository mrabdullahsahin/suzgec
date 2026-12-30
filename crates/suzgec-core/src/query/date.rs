//! ISO 8601 aralıkları: `2026-03`, `2026-01/2026-03`, `P1W/`, `/P1M`, `P2M/P1M`.

use chrono::{DateTime, Days, Duration, Local, LocalResult, Months, NaiveDate, NaiveDateTime, TimeZone};

/// Yarı açık aralık: `from <= t < to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub from: Option<i64>,
    pub to: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Period {
    months: u32,
    days: u64,
    secs: i64,
}

pub fn parse_range(input: &str, now: DateTime<Local>) -> Option<Range> {
    let range = match input.split_once('/') {
        None => {
            if let Some(p) = parse_period(input) {
                Range { from: Some(sub(now, p)?.timestamp()), to: None }
            } else {
                let (a, b) = parse_instant(input)?;
                Range { from: Some(a.timestamp()), to: Some(b.timestamp()) }
            }
        }
        Some(("", "")) => return None,
        Some((a, "")) => Range { from: Some(start_of(a, now)?), to: None },
        Some(("", b)) => Range { from: None, to: Some(end_of(b, now)?) },
        Some((a, b)) => match (parse_period(a), parse_period(b)) {
            // "P2M/P1M": iki ay öncesinden bir ay öncesine.
            (Some(pa), Some(pb)) => Range { from: Some(sub(now, pa)?.timestamp()), to: Some(sub(now, pb)?.timestamp()) },
            (Some(pa), None) => {
                let (_, end) = parse_instant(b)?;
                Range { from: Some(sub(end, pa)?.timestamp()), to: Some(end.timestamp()) }
            }
            (None, Some(pb)) => {
                let (start, _) = parse_instant(a)?;
                Range { from: Some(start.timestamp()), to: Some(add(start, pb)?.timestamp()) }
            }
            (None, None) => Range { from: Some(start_of(a, now)?), to: Some(end_of(b, now)?) },
        },
    };
    match (range.from, range.to) {
        (Some(a), Some(b)) if a >= b => None,
        _ => Some(range),
    }
}

fn start_of(s: &str, now: DateTime<Local>) -> Option<i64> {
    match parse_period(s) {
        Some(p) => Some(sub(now, p)?.timestamp()),
        None => Some(parse_instant(s)?.0.timestamp()),
    }
}

fn end_of(s: &str, now: DateTime<Local>) -> Option<i64> {
    match parse_period(s) {
        Some(p) => Some(sub(now, p)?.timestamp()),
        None => Some(parse_instant(s)?.1.timestamp()),
    }
}

fn sub(t: DateTime<Local>, p: Period) -> Option<DateTime<Local>> {
    t.checked_sub_months(Months::new(p.months))?
        .checked_sub_days(Days::new(p.days))?
        .checked_sub_signed(Duration::try_seconds(p.secs)?)
}

fn add(t: DateTime<Local>, p: Period) -> Option<DateTime<Local>> {
    t.checked_add_months(Months::new(p.months))?
        .checked_add_days(Days::new(p.days))?
        .checked_add_signed(Duration::try_seconds(p.secs)?)
}

fn parse_period(s: &str) -> Option<Period> {
    let rest = s.strip_prefix(['P', 'p'])?;
    let mut p = Period::default();
    let (mut num, mut in_time, mut any) = (String::new(), false, false);
    for c in rest.chars() {
        match c.to_ascii_uppercase() {
            'T' if !in_time && num.is_empty() => in_time = true,
            d if d.is_ascii_digit() => num.push(d),
            u => {
                let n: u32 = num.parse().ok().filter(|n| *n <= 100_000)?;
                num.clear();
                any = true;
                match (u, in_time) {
                    ('Y', false) => p.months += n.checked_mul(12)?,
                    ('M', false) => p.months += n,
                    ('W', false) => p.days += u64::from(n) * 7,
                    ('D', false) => p.days += u64::from(n),
                    ('H', true) => p.secs += i64::from(n) * 3600,
                    ('M', true) => p.secs += i64::from(n) * 60,
                    ('S', true) => p.secs += i64::from(n),
                    _ => return None,
                }
            }
        }
    }
    (any && num.is_empty()).then_some(p)
}

/// Verilen hassasiyetin kapsadığı [başlangıç, bitiş) çifti.
fn parse_instant(s: &str) -> Option<(DateTime<Local>, DateTime<Local>)> {
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        let t = t.with_timezone(&Local);
        return Some((t, t + Duration::seconds(1)));
    }
    let (date, time) = match s.split_once(['T', 't']) {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };
    let compact = |a: &str| a.chars().all(|c| c.is_ascii_digit());
    let parts: Vec<u32> = if compact(date) && date.len() == 8 {
        vec![date[..4].parse().ok()?, date[4..6].parse().ok()?, date[6..].parse().ok()?]
    } else {
        let p: Vec<&str> = date.split('-').collect();
        if p[0].len() != 4 || !p.iter().all(|x| !x.is_empty() && compact(x)) {
            return None;
        }
        p.iter().map(|x| x.parse().ok()).collect::<Option<_>>()?
    };
    let year = parts[0] as i32;
    let (first, next) = match (parts.len(), time) {
        (1, None) => (NaiveDate::from_ymd_opt(year, 1, 1)?, NaiveDate::from_ymd_opt(year + 1, 1, 1)?),
        (2, None) => {
            let d = NaiveDate::from_ymd_opt(year, parts[1], 1)?;
            (d, d.checked_add_months(Months::new(1))?)
        }
        (3, None) => {
            let d = NaiveDate::from_ymd_opt(year, parts[1], parts[2])?;
            (d, d.succ_opt()?)
        }
        (3, Some(t)) => {
            let d = NaiveDate::from_ymd_opt(year, parts[1], parts[2])?;
            let t: Vec<u32> = t.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
            let (h, m, sec, span) = match t[..] {
                [h] => (h, 0, 0, 3600),
                [h, m] => (h, m, 0, 60),
                [h, m, s] => (h, m, s, 1),
                _ => return None,
            };
            let start = local(d.and_hms_opt(h, m, sec)?)?;
            return Some((start, start + Duration::seconds(span)));
        }
        _ => return None,
    };
    Some((local(first.and_hms_opt(0, 0, 0)?)?, local(next.and_hms_opt(0, 0, 0)?)?))
}

/// Yaz saati geçişinde var olmayan saatler bir saat ileri kaydırılır.
fn local(t: NaiveDateTime) -> Option<DateTime<Local>> {
    match Local.from_local_datetime(&t) {
        LocalResult::Single(x) | LocalResult::Ambiguous(x, _) => Some(x),
        LocalResult::None => Local.from_local_datetime(&(t + Duration::hours(1))).earliest(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Local> {
        local(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()).unwrap()
    }
    fn r(s: &str) -> Option<(Option<String>, Option<String>)> {
        let f = |t: Option<i64>| t.map(|t| Local.timestamp_opt(t, 0).unwrap().format("%Y-%m-%d %H:%M:%S").to_string());
        parse_range(s, at("2026-12-30 12:00:00")).map(|r| (f(r.from), f(r.to)))
    }
    fn some(a: &str, b: &str) -> Option<(Option<String>, Option<String>)> {
        let f = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        Some((f(a), f(b)))
    }

    #[test]
    fn calendar_ranges() {
        assert_eq!(r("2026"), some("2026-01-01 00:00:00", "2027-01-01 00:00:00"));
        assert_eq!(r("2026-02"), some("2026-02-01 00:00:00", "2026-03-01 00:00:00"));
        assert_eq!(r("2024-02-29"), some("2024-02-29 00:00:00", "2024-03-01 00:00:00"));
        assert_eq!(r("20260203"), some("2026-02-03 00:00:00", "2026-02-04 00:00:00"));
        assert_eq!(r("2026-02-03T14"), some("2026-02-03 14:00:00", "2026-02-03 15:00:00"));
        assert_eq!(r("2026-02/2026-04"), some("2026-02-01 00:00:00", "2026-05-01 00:00:00"));
        assert_eq!(r("2026-02/"), some("2026-02-01 00:00:00", ""));
        assert_eq!(r("/2026-02"), some("", "2026-03-01 00:00:00"));
    }

    #[test]
    fn periods() {
        assert_eq!(r("P1W"), some("2026-12-23 12:00:00", ""));
        assert_eq!(r("P1W/"), some("2026-12-23 12:00:00", ""));
        assert_eq!(r("/P1M"), some("", "2026-11-30 12:00:00"));
        assert_eq!(r("P2M/P1M"), some("2026-10-30 12:00:00", "2026-11-30 12:00:00"));
        assert_eq!(r("PT6H"), some("2026-12-30 06:00:00", ""));
        assert_eq!(r("P1Y2M3DT4H"), some("2025-10-27 08:00:00", ""));
        assert_eq!(r("2026-01-10/P1W"), some("2026-01-10 00:00:00", "2026-01-17 00:00:00"));
        assert_eq!(r("P1M/2026-03"), some("2026-03-01 00:00:00", "2026-04-01 00:00:00"));
    }

    #[test]
    fn rejects_nonsense() {
        for s in ["", "/", "P", "PT", "P1", "P1X", "abc", "2026-13", "2026-02-30", "26-01", "2026-04/2026-02", "P99999999999D", "2026-1-1-1", "é2026"] {
            assert_eq!(r(s), None, "{s}");
        }
    }
}
