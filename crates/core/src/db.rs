//! The encrypted index (SQLCipher) and its schema migrations.

use std::path::Path;

use rusqlite::Connection;

use crate::crypto::Key;
use crate::error::{Error, Result};

pub const FILE_NAME: &str = "index.db";

/// Open (or create) the index with a raw 256-bit key. A wrong key fails on the first read.
pub fn open(dir: &Path, key: &Key) -> Result<Connection> {
    let conn = Connection::open(dir.join(FILE_NAME))?;
    conn.execute_batch(&key_pragma(key))?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(())).map_err(|_| Error::BadKey)?;
    check_schema(&conn)?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL; PRAGMA temp_store = MEMORY;")?;
    migrate(&conn)?;
    Ok(conn)
}

/// `PRAGMA key = "x'<hex>'";`, built in one buffer that is wiped when dropped (no `format!`
/// temporaries holding the key). The capacity is exact, so pushing never reallocates and
/// leaves no unwiped copy behind.
fn key_pragma(key: &Key) -> zeroize::Zeroizing<String> {
    const HEAD: &str = "PRAGMA key = \"x'";
    const TAIL: &str = "'\";";
    let hex_key = zeroize::Zeroizing::new(hex::encode(key.0));
    let mut s = zeroize::Zeroizing::new(String::with_capacity(HEAD.len() + hex_key.len() + TAIL.len()));
    s.push_str(HEAD);
    s.push_str(&hex_key);
    s.push_str(TAIL);
    s
}

/// The index schema version this app writes: SQLite `user_version` after the last migration.
/// A vault keeps the version it was last opened with; an older app refuses a newer one.
pub const SCHEMA_VERSION: usize = MIGRATIONS.len();

/// One entry per schema step, applied in order in its own transaction. Only append: a vault's
/// `user_version` counts the entries already applied. Old vaults are tested in `tests/upgrade.rs`.
const MIGRATIONS: &[&str] = &[
    // 1: base schema
    r#"
    CREATE TABLE documents (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        doc_type TEXT NOT NULL DEFAULT 'other',
        country TEXT,
        holder TEXT,
        doc_number TEXT,
        issuer TEXT,
        issue_date TEXT,
        expiry_date TEXT,
        notes TEXT NOT NULL DEFAULT '',
        summary TEXT NOT NULL DEFAULT '',
        file_name TEXT NOT NULL,
        ext TEXT NOT NULL,
        mime TEXT NOT NULL,
        size INTEGER NOT NULL,
        hash TEXT NOT NULL UNIQUE,
        blob TEXT NOT NULL,
        thumb TEXT,
        view TEXT,
        pages INTEGER NOT NULL DEFAULT 1,
        text TEXT NOT NULL DEFAULT '',
        source_path TEXT,
        ai_state TEXT NOT NULL DEFAULT 'pending',
        ai_confidence REAL,
        fields_json TEXT NOT NULL DEFAULT '{}',
        embedding BLOB,
        starred INTEGER NOT NULL DEFAULT 0,
        added_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE INDEX documents_type ON documents(doc_type);
    CREATE INDEX documents_expiry ON documents(expiry_date);

    CREATE VIRTUAL TABLE documents_fts USING fts5(
        id UNINDEXED, title, holder, doc_number, tags, body,
        tokenize = 'unicode61 remove_diacritics 2'
    );

    CREATE TABLE tags (
        name TEXT PRIMARY KEY,
        color TEXT
    );
    CREATE TABLE doc_tags (
        doc_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
        tag TEXT NOT NULL REFERENCES tags(name) ON DELETE CASCADE ON UPDATE CASCADE,
        PRIMARY KEY (doc_id, tag)
    );
    CREATE INDEX doc_tags_tag ON doc_tags(tag);

    CREATE TABLE sources (
        path TEXT PRIMARY KEY,
        enabled INTEGER NOT NULL DEFAULT 1,
        last_scan TEXT,
        found INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE candidates (
        id TEXT PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        size INTEGER NOT NULL,
        mtime INTEGER NOT NULL,
        hash TEXT,
        ext TEXT NOT NULL,
        state TEXT NOT NULL,
        score REAL NOT NULL DEFAULT 0,
        text TEXT NOT NULL DEFAULT '',
        guess_json TEXT,
        thumb TEXT,
        reason TEXT,
        found_at TEXT NOT NULL,
        doc_id TEXT,
        explicit INTEGER NOT NULL DEFAULT 0,
        attempts INTEGER NOT NULL DEFAULT 0,
        pages INTEGER NOT NULL DEFAULT 1
    );
    CREATE INDEX candidates_state ON candidates(state);
    CREATE INDEX candidates_hash ON candidates(hash);

    CREATE TABLE packs (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        items_json TEXT NOT NULL,
        picks_json TEXT NOT NULL DEFAULT '{}',
        builtin INTEGER NOT NULL DEFAULT 0,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE tokens (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        hash TEXT NOT NULL UNIQUE,
        scope_json TEXT NOT NULL,
        created_at TEXT NOT NULL,
        expires_at TEXT,
        last_used TEXT,
        revoked INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE audit (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at TEXT NOT NULL,
        actor TEXT NOT NULL,
        action TEXT NOT NULL,
        target TEXT,
        detail TEXT
    );

    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
    // 2: pages (notes), the link graph, and document versions
    r#"
    CREATE TABLE pages (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        icon TEXT NOT NULL DEFAULT '',
        body TEXT NOT NULL DEFAULT '',
        starred INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE TABLE page_tags (
        page_id TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
        tag TEXT NOT NULL REFERENCES tags(name) ON DELETE CASCADE ON UPDATE CASCADE,
        PRIMARY KEY (page_id, tag)
    );
    CREATE INDEX page_tags_tag ON page_tags(tag);
    CREATE VIRTUAL TABLE pages_fts USING fts5(
        id UNINDEXED, title, tags, body,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    -- [[file:id]] and [[page:id]] links found in page bodies.
    CREATE TABLE links (
        src_page TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
        dst_kind TEXT NOT NULL,
        dst_id TEXT NOT NULL,
        PRIMARY KEY (src_page, dst_kind, dst_id)
    );
    CREATE INDEX links_dst ON links(dst_kind, dst_id);
    -- Earlier files of a document (before an edit in the PDF editor, for example).
    CREATE TABLE doc_versions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        doc_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
        blob TEXT NOT NULL,
        thumb TEXT,
        size INTEGER NOT NULL,
        hash TEXT NOT NULL,
        note TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL
    );
    CREATE INDEX doc_versions_doc ON doc_versions(doc_id);
    "#,
    // 3: titles the user (or a page) chose, and files the user deleted from the vault
    r#"
    ALTER TABLE documents ADD COLUMN title_locked INTEGER NOT NULL DEFAULT 0;
    -- BLAKE3 of a deleted document's file: a sweep does not offer that file again.
    CREATE TABLE deleted_files (
        hash TEXT PRIMARY KEY,
        deleted_at TEXT NOT NULL
    );
    "#,
    // 4: a pack's person (only their documents count), icon and colour
    r#"
    ALTER TABLE packs ADD COLUMN holder TEXT;
    ALTER TABLE packs ADD COLUMN icon TEXT NOT NULL DEFAULT '';
    ALTER TABLE packs ADD COLUMN tone TEXT NOT NULL DEFAULT '';
    "#,
    // 5: the document list without reading the text. The summary columns come after `text` and
    // `embedding` in a row, so listing (and sorting by added_at) read every document's whole
    // text from disk and decrypted it; this index holds all of them (a covering index).
    // And the full-text row of each document, so an edit or import updates it without reading
    // the whole full-text table (its `id` column cannot be indexed).
    // Measured on 5,000 documents: examples/large_vault, README "Tests and measurements".
    r#"
    CREATE TABLE documents_fts_rows (
        doc_id TEXT PRIMARY KEY,
        fts_rowid INTEGER NOT NULL
    );
    DELETE FROM documents_fts WHERE id NOT IN (SELECT id FROM documents);
    INSERT INTO documents_fts_rows(doc_id, fts_rowid) SELECT id, max(rowid) FROM documents_fts GROUP BY id;
    DELETE FROM documents_fts WHERE rowid NOT IN (SELECT fts_rowid FROM documents_fts_rows);
    CREATE INDEX documents_list ON documents(added_at, id, title, doc_type, country, holder, doc_number, issuer, issue_date, expiry_date, file_name, ext, mime, size, pages, thumb, ai_state, starred, source_path, updated_at);
    "#,
];

/// The schema version of an open index (`PRAGMA user_version`).
pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// A newer app's index is refused before any write: this app's schema must not touch it.
fn check_schema(conn: &Connection) -> Result<i64> {
    let version = schema_version(conn)?;
    if version < 0 || version as usize > SCHEMA_VERSION {
        return Err(crate::keyfile::newer("index", version as u64, SCHEMA_VERSION as u64));
    }
    Ok(version)
}

fn migrate(conn: &Connection) -> Result<()> {
    let version = check_schema(conn)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
        tx.commit()?;
    }
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute("INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [key, value])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_pragma_is_one_exact_buffer() {
        let key = Key([0xAB; 32]);
        let p = key_pragma(&key);
        assert_eq!(p.as_str(), format!("PRAGMA key = \"x'{}'\";", "ab".repeat(32)));
        // Exact capacity: the buffer was never reallocated, so no unwiped copy was left behind.
        assert_eq!(p.capacity(), p.len());
    }
}
