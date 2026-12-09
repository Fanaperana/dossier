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
pub mod diag;
pub mod diceware;
pub mod docs;
pub mod doctypes;
pub mod error;
pub mod export;
pub mod extract;
pub mod files;
pub mod inbox;
pub mod jobs;
pub mod keyfile;
pub mod lease;
pub mod locked_pdf;
pub mod model;
pub mod packs;
pub mod pages;
pub mod platform;
pub mod rotate;
pub mod scan;
pub mod search;
pub mod tokens;
pub mod vault;
pub mod watch;
#[cfg(test)]
mod properties;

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
    let d = dossier_pure::dates::parse(s)?;
    Date::from_calendar_date(d.year, Month::try_from(d.month).ok()?, d.day).ok()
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
