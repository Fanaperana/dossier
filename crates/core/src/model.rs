//! Types shared with the UI and the MCP server. All dates are ISO `YYYY-MM-DD` strings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Days before expiry at which a document counts as "expiring".
pub const EXPIRING_DAYS: i64 = 90;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Valid,
    Expiring,
    Expired,
    NoExpiry,
}

impl Status {
    pub fn of(expiry: Option<&str>, today: time::Date) -> Status {
        let days = expiry.and_then(crate::parse_date).map(|d| (d - today).whole_days());
        match dossier_pure::status::of_days(days) {
            dossier_pure::status::Status::Expired => Status::Expired,
            dossier_pure::status::Status::Expiring => Status::Expiring,
            dossier_pure::status::Status::Valid => Status::Valid,
            dossier_pure::status::Status::NoExpiry => Status::NoExpiry,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Valid => "valid",
            Status::Expiring => "expiring",
            Status::Expired => "expired",
            Status::NoExpiry => "no_expiry",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocSummary {
    pub id: String,
    pub title: String,
    pub doc_type: String,
    pub country: Option<String>,
    pub holder: Option<String>,
    pub doc_number: Option<String>,
    pub issuer: Option<String>,
    pub issue_date: Option<String>,
    pub expiry_date: Option<String>,
    pub status: Status,
    pub tags: Vec<String>,
    pub file_name: String,
    pub ext: String,
    pub mime: String,
    pub size: i64,
    pub pages: i64,
    pub has_thumb: bool,
    pub ai_state: String,
    pub starred: bool,
    pub source_path: Option<String>,
    pub added_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocDetail {
    #[serde(flatten)]
    pub doc: DocSummary,
    pub notes: String,
    pub summary: String,
    pub fields: BTreeMap<String, String>,
    pub text: String,
    pub ai_confidence: Option<f64>,
}

/// A partial update. `Some("")` clears an optional field.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocPatch {
    pub title: Option<String>,
    pub doc_type: Option<String>,
    pub country: Option<String>,
    pub holder: Option<String>,
    pub doc_number: Option<String>,
    pub issuer: Option<String>,
    pub issue_date: Option<String>,
    pub expiry_date: Option<String>,
    pub notes: Option<String>,
    pub summary: Option<String>,
    pub fields: Option<BTreeMap<String, String>>,
    pub starred: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocFilter {
    pub query: Option<String>,
    pub doc_type: Option<String>,
    pub country: Option<String>,
    pub tag: Option<String>,
    pub status: Option<Status>,
    pub starred: Option<bool>,
    /// Restrict to these ids (used by delegation scopes and search).
    #[serde(skip)]
    pub only: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Facet {
    pub key: String,
    pub count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Facets {
    pub total: i64,
    pub types: Vec<Facet>,
    pub countries: Vec<Facet>,
    pub tags: Vec<Facet>,
    pub expired: i64,
    pub expiring: i64,
    pub starred: i64,
    pub inbox: i64,
}

/// What the AI (or the keyword pass) believes about a file.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Guess {
    pub is_document: bool,
    pub doc_type: String,
    pub title: String,
    pub country: Option<String>,
    pub holder: Option<String>,
    pub doc_number: Option<String>,
    pub issuer: Option<String>,
    pub issue_date: Option<String>,
    pub expiry_date: Option<String>,
    pub tags: Vec<String>,
    pub summary: String,
    pub fields: BTreeMap<String, String>,
    pub confidence: f64,
    /// `ai` or `keywords`.
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub id: String,
    pub path: String,
    pub file_name: String,
    pub ext: String,
    pub size: i64,
    pub mtime: i64,
    pub state: String,
    pub score: f64,
    pub guess: Option<Guess>,
    pub has_thumb: bool,
    pub reason: Option<String>,
    pub found_at: String,
    /// Set when the same bytes are already in the vault.
    pub duplicate_of: Option<String>,
    pub excerpt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: i64,
    pub at: String,
    pub actor: String,
    pub action: String,
    pub target: Option<String>,
    pub detail: Option<String>,
}
