//! Dossier core: an encrypted, local-first vault for personal documents.
//!
//! Every change goes through [`change::apply`], which also writes the audit log. Reads are plain
//! functions in the domain modules. Nothing here talks to the network except [`ai`], which only
//! calls Ollama on localhost.

pub mod ai;
pub mod assistant;
pub mod backup;
pub mod blobs;
pub mod change;
pub mod countries;
pub mod crypto;
pub mod db;
pub mod docs;
pub mod doctypes;
pub mod error;
pub mod export;
pub mod extract;
pub mod files;
pub mod inbox;
pub mod jobs;
pub mod keyfile;
pub mod model;
pub mod packs;
pub mod pages;
pub mod scan;
pub mod search;
pub mod tokens;
pub mod vault;
pub mod watch;
#[cfg(windows)]
pub mod winrt;

pub use error::{Error, Result};
pub use vault::Vault;

use time::{format_description::well_known::Rfc3339, Date, Month, OffsetDateTime};

/// Current UTC time, RFC 3339.
pub fn now() -> String {
    OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_default()
}

/// Today's local date (UTC if the offset is unknown).
pub fn today() -> Date {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc()).date()
}

/// Parse the date formats found on documents. Buddhist-era years (Thailand, e.g. 2567) are
/// converted to the Gregorian year. Ambiguous `01/02/2030` is read as day/month.
pub fn parse_date(s: &str) -> Option<Date> {
    let s = s.trim().trim_end_matches('.');
    if s.is_empty() {
        return None;
    }
    let cleaned: String = s.chars().map(|c| if c == ',' { ' ' } else { c }).collect();
    let parts: Vec<&str> = cleaned.split(|c: char| c == '-' || c == '/' || c == '.' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
    if parts.len() != 3 {
        return None;
    }
    let num = |p: &str| p.parse::<i32>().ok();
    let (y, m, d) = if parts[0].len() == 4 {
        (num(parts[0])?, month_of(parts[1])?, num(parts[2])?)
    } else if parts[2].len() == 4 {
        let y = num(parts[2])?;
        match (num(parts[0]), num(parts[1]), month_of(parts[0]), month_of(parts[1])) {
            // "JAN 01 2030"
            (None, Some(d), Some(m), _) => (y, m, d),
            // "01 JAN 2030"
            (Some(d), None, _, Some(m)) => (y, m, d),
            (Some(a), Some(b), _, _) => {
                if a > 12 {
                    (y, b as u8, a)
                } else if b > 12 {
                    (y, a as u8, b)
                } else {
                    (y, b as u8, a)
                }
            }
            _ => return None,
        }
    } else {
        return None;
    };
    let y = if y > 2400 { y - 543 } else { y };
    if !(1900..=2200).contains(&y) {
        return None;
    }
    Date::from_calendar_date(y, Month::try_from(m).ok()?, u8::try_from(d).ok()?).ok()
}

fn month_of(p: &str) -> Option<u8> {
    if let Ok(n) = p.parse::<u8>() {
        return (1..=12).contains(&n).then_some(n);
    }
    const NAMES: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let l = p.to_lowercase();
    NAMES.iter().position(|n| l.starts_with(n)).map(|i| i as u8 + 1)
}

#[cfg(test)]
mod tests {
    use super::parse_date;

    #[test]
    fn dates() {
        let iso = |s: &str| parse_date(s).map(|d| d.to_string());
        assert_eq!(iso("2030-01-15").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("15/01/2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("01/15/2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("15 JAN 2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("January 15, 2030").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("15/01/2573").as_deref(), Some("2030-01-15"));
        assert_eq!(iso("2030-02-30"), None);
        assert_eq!(iso("soon"), None);
    }
}
