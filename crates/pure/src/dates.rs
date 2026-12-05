//! Dates as printed on documents: ISO, day/month or month/day, month names, and Thai
//! Buddhist-era years (2567 = 2024).

/// A calendar date. The parser only returns dates that exist (P3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ymd {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

pub const MIN_YEAR: i32 = 1900;
pub const MAX_YEAR: i32 = 2200;
/// Years above this are Buddhist era and lose 543.
const BUDDHIST_FROM: i32 = 2400;

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

fn month_of(p: &str) -> Option<u8> {
    if let Ok(n) = p.parse::<u8>() {
        return (1..=12).contains(&n).then_some(n);
    }
    const NAMES: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let l = p.to_ascii_lowercase();
    NAMES.iter().position(|n| l.starts_with(n)).map(|i| i as u8 + 1)
}

/// Parse a printed date. Ambiguous `01/02/2030` is read as day/month.
pub fn parse(s: &str) -> Option<Ymd> {
    let s = s.trim().trim_end_matches('.');
    if s.is_empty() {
        return None;
    }
    let cleaned: String = s.chars().map(|c| if c == ',' { ' ' } else { c }).collect();
    let parts: Vec<&str> = cleaned.split(|c: char| c == '-' || c == '/' || c == '.' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
    if parts.len() != 3 {
        return None;
    }
    let num = |p: &str| if p.len() <= 4 && p.bytes().all(|b| b.is_ascii_digit()) { p.parse::<i32>().ok() } else { None };
    let (y, m, d) = if parts[0].len() == 4 {
        (num(parts[0])?, month_of(parts[1])?, num(parts[2])?)
    } else if parts[2].len() == 4 {
        let y = num(parts[2])?;
        match (num(parts[0]), num(parts[1]), month_of(parts[0]), month_of(parts[1])) {
            (None, Some(d), Some(m), _) => (y, m, d),
            (Some(d), None, _, Some(m)) => (y, m, d),
            (Some(a), Some(b), _, _) => {
                if a > 12 {
                    (y, u8::try_from(b).ok()?, a)
                } else if b > 12 {
                    (y, u8::try_from(a).ok()?, b)
                } else {
                    (y, u8::try_from(b).ok()?, a)
                }
            }
            _ => return None,
        }
    } else {
        return None;
    };
    let y = if y > BUDDHIST_FROM { y - 543 } else { y };
    if !(MIN_YEAR..=MAX_YEAR).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    let d = u8::try_from(d).ok()?;
    (d >= 1 && d <= days_in_month(y, m)).then_some(Ymd { year: y, month: m, day: d })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iso(s: &str) -> Option<String> {
        parse(s).map(|d| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day))
    }

    #[test]
    fn formats() {
        assert_eq!(iso("2030-01-15").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("15/01/2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("01/15/2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("15 JAN 2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("January 15, 2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("15/01/2573").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("2024-02-29").as_deref(), Some("2024-02-29"));
        assert_eq!(iso("2023-02-29"), None);
        assert_eq!(iso("2030-02-30"), None);
        assert_eq!(iso("soon"), None);
        assert_eq!(iso("99999999/1/2030"), None);
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// P3: the parser never panics, and whatever it returns is a real calendar date in range,
    /// for every input of up to 10 bytes: a symbolic date-like prefix, then digits and separators.
    #[kani::proof]
    #[kani::unwind(12)]
    fn p3_only_real_dates() {
        let (buf, len) = crate::any_buf::<10>(&[b"", b"2024-", b"29/02/", b"31 Jan ", b"2567-"], b"0129-/ ");
        let s = core::str::from_utf8(&buf[..len]).unwrap();
        let r = parse(s);
        kani::cover!(r.is_some(), "some input is a date");
        kani::cover!(r.is_none() && s.len() >= 8, "some long input is rejected");
        if let Some(d) = r {
            assert!((MIN_YEAR..=MAX_YEAR).contains(&d.year));
            assert!((1..=12).contains(&d.month));
            assert!(d.day >= 1 && d.day <= days_in_month(d.year, d.month));
        }
    }

    /// P3b: the month length table agrees with the leap-year rule for every year in range.
    #[kani::proof]
    fn p3_february() {
        let y: i32 = kani::any();
        kani::assume((MIN_YEAR..=MAX_YEAR).contains(&y));
        assert_eq!(days_in_month(y, 2) == 29, is_leap(y));
        assert!(days_in_month(y, 2) >= 28);
    }
}
