use thiserror::Error;

/// Every failure the core can report. Messages are safe to show: they never hold document text or keys.
#[derive(Debug, Error)]
pub enum Error {
    #[error("wrong passphrase or recovery key")]
    BadKey,
    #[error("the vault is locked")]
    Locked,
    /// Another PC holds the vault's in-use lease (`lease.rs`).
    #[error("{0}")]
    InUse(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("access denied: {0}")]
    Denied(String),
    /// A vault written by a newer Dossier (vault.json `format` or the index schema). Nothing was changed.
    #[error("{0}")]
    NewerFormat(String),
    #[error("the vault file is damaged: {0}")]
    Corrupt(String),
    #[error("local AI is not available: {0}")]
    Ai(String),
    #[error("cannot read this file: {0}")]
    Extract(String),
    /// A PDF that opens only with a password. The UI offers "Enter password…" for this text.
    #[error("this PDF is protected with a password")]
    NeedsPassword,
    #[error("wrong password for this PDF")]
    WrongPassword,
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("data error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
