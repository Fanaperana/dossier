//! The Inbox: files found by a sweep (or added by hand) that wait for a yes or no.
//! States: `queued` (not read yet), `pending` (in the Inbox), `imported`, `ignored`,
//! `not_doc` (AI or OCR found no document), `duplicate` (already in the vault), `error`.

use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;

use crate::docs::NewDoc;
use crate::error::{Error, Result};
use crate::model::{Candidate, Guess};
use crate::vault::Vault;

const COLS: &str = "id, path, ext, size, mtime, state, score, guess_json, thumb IS NOT NULL, reason, found_at, doc_id, substr(text, 1, 400)";

fn from_row(r: &Row) -> rusqlite::Result<Candidate> {
    let path: String = r.get(1)?;
    let guess: Option<String> = r.get(7)?;
    Ok(Candidate {
        id: r.get(0)?,
        // A synced vault holds paths written by Windows and by macOS/Linux.
        file_name: crate::scan::file_name(&path),
        path,
        ext: r.get(2)?,
        size: r.get(3)?,
        mtime: r.get(4)?,
        state: r.get(5)?,
        score: r.get(6)?,
        guess: guess.and_then(|g| serde_json::from_str::<Guess>(&g).ok()),
        has_thumb: r.get(8)?,
        reason: r.get(9)?,
        found_at: r.get(10)?,
        duplicate_of: r.get(11)?,
        excerpt: r.get(12)?,
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct InboxCounts {
    pub queued: i64,
    pub pending: i64,
    pub imported: i64,
    pub ignored: i64,
    pub not_doc: i64,
    pub duplicate: i64,
    pub error: i64,
}

pub fn counts(vault: &Vault) -> Result<InboxCounts> {
    let conn = vault.conn()?;
    let c = |s: &str| -> Result<i64> { Ok(conn.query_row("SELECT count(*) FROM candidates WHERE state = ?1", [s], |r| r.get(0))?) };
    Ok(InboxCounts { queued: c("queued")?, pending: c("pending")?, imported: c("imported")?, ignored: c("ignored")?, not_doc: c("not_doc")?, duplicate: c("duplicate")?, error: c("error")? })
}

pub fn list(vault: &Vault, state: &str, limit: i64) -> Result<Vec<Candidate>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare(&format!("SELECT {COLS} FROM candidates WHERE state = ?1 ORDER BY score DESC, found_at DESC LIMIT ?2"))?;
    let rows = st.query_map(params![state, limit], from_row)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn get(vault: &Vault, id: &str) -> Result<(Candidate, String)> {
    let conn = vault.conn()?;
    conn.query_row(&format!("SELECT {COLS}, text FROM candidates WHERE id = ?1"), [id], |r| Ok((from_row(r)?, r.get::<_, String>(13)?)))
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("inbox item {id}")))
}

pub fn thumb_name(vault: &Vault, id: &str) -> Result<Option<String>> {
    Ok(vault.conn()?.query_row("SELECT thumb FROM candidates WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten())
}

pub fn set_state(vault: &Vault, id: &str, state: &str) -> Result<()> {
    let n = vault.conn()?.execute("UPDATE candidates SET state = ?2 WHERE id = ?1 AND state <> 'imported'", [id, state])?;
    if n == 0 {
        return Err(Error::NotFound(format!("inbox item {id}")));
    }
    Ok(())
}

/// Queue files the user chose by hand. They skip the "is it a document" filter and are added
/// to the vault as soon as they are read. A folder is walked with the sweep's rules, subfolders
/// included, and its files go through the filter like a sweep's. Returns the files queued.
/// `cancel` stops a long folder walk (the vault locked); what was queued so far stays.
pub fn add_files(vault: &Vault, paths: &[String], cancel: &dyn Fn() -> bool) -> Result<usize> {
    let mut n = 0;
    for p in paths {
        let path = std::path::Path::new(p);
        let meta = std::fs::metadata(path).map_err(|_| Error::NotFound(p.clone()))?;
        if meta.is_dir() {
            let vault_dir = crate::scan::dunce(vault.dir());
            // The canonical root, so the walk's vault check matches through a junction or subst drive.
            let root = crate::scan::dunce(path);
            if root.starts_with(&vault_dir) {
                return Err(Error::Invalid("the vault folder cannot be added".into()));
            }
            let walked = crate::scan::walk(&root, &vault_dir, cancel, |f| {
                if crate::scan::queue_path(vault, &f.path.display().to_string(), &f.ext, f.size as i64, f.mtime, false)? {
                    n += 1;
                }
                Ok(())
            })?;
            if walked.cancelled {
                return Ok(n);
            }
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !crate::extract::supported(&ext) {
            return Err(Error::Invalid(format!("{} is not a supported file type", path.display())));
        }
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        crate::scan::queue_path(vault, p, &ext, meta.len() as i64, mtime, true)?;
        n += 1;
    }
    Ok(n)
}

/// Copy an Inbox file into the vault (encrypted). The original file is not changed.
pub fn import(vault: &Vault, id: &str) -> Result<String> {
    let (c, text) = get(vault, id)?;
    if let Some(doc) = &c.duplicate_of
        && (c.state == "imported" || c.state == "duplicate")
    {
        return Ok(doc.clone());
    }
    let bytes = std::fs::read(&c.path).map_err(|_| Error::NotFound(format!("the file {} was moved or deleted", c.path)))?;
    let stored_hash: Option<String> = vault.conn()?.query_row("SELECT hash FROM candidates WHERE id = ?1", [id], |r| r.get(0))?;
    let hash = blake3::hash(&bytes).to_hex().to_string();
    if stored_hash.as_deref().is_some_and(|h| h != hash) {
        // The file changed after it was read: read it again before import.
        vault.conn()?.execute("UPDATE candidates SET state = 'queued', explicit = 1 WHERE id = ?1", [id])?;
        return Err(Error::Invalid("the file changed since it was read; it is queued again".into()));
    }
    let mut thumb = match thumb_name(vault, id)? {
        Some(n) => Some(vault.blobs.get(&n)?.to_vec()),
        None => None,
    };
    let mut text = text;
    // Skipped files keep no text or thumbnail in the Inbox (also after their document is deleted
    // and they come back). Added by hand, they need both: read the file again.
    if text.trim().is_empty()
        && let Ok(ex) = crate::extract::extract(&bytes, &c.ext)
    {
        text = ex.text;
        thumb = thumb.or(ex.thumb);
    }
    let view = viewable_copy(&bytes, &c.ext);
    let pages: i64 = vault.conn()?.query_row("SELECT pages FROM candidates WHERE id = ?1", [id], |r| r.get(0))?;
    let guess = c.guess.clone();
    let doc_id = crate::docs::insert(
        vault,
        NewDoc {
            file_name: c.file_name.clone(),
            ext: c.ext.clone(),
            mime: crate::extract::mime_of(&c.ext).into(),
            bytes,
            thumb,
            view,
            pages,
            text,
            source_path: Some(c.path.clone()),
            guess,
        },
    )?;
    vault.conn()?.execute("UPDATE candidates SET state = 'imported', doc_id = ?2, hash = ?3 WHERE id = ?1", params![id, doc_id, hash])?;
    Ok(doc_id)
}

/// A JPEG copy for images the web view cannot show (HEIC, TIFF).
fn viewable_copy(bytes: &[u8], ext: &str) -> Option<Vec<u8>> {
    if !matches!(ext, "heic" | "heif" | "tif" | "tiff") {
        return None;
    }
    crate::platform::decode_image(bytes).and_then(|i| i.jpeg(2000)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skipped_file_added_by_hand_gets_its_text() {
        let (_d, v) = crate::vault::test_vault();
        let src = tempfile::tempdir().unwrap();
        let path = src.path().join("handbook.txt");
        let body = "Employee handbook of Example Logistics for Alex Testman. ".repeat(30);
        std::fs::write(&path, &body).unwrap();
        let hash = blake3::hash(body.as_bytes()).to_hex().to_string();
        v.conn()
            .unwrap()
            .execute(
                "INSERT INTO candidates(id, path, size, mtime, ext, state, found_at, explicit, hash, text, reason) VALUES ('c1', ?1, ?2, 0, 'txt', 'not_doc', ?3, 0, ?4, '', 'no document words found')",
                params![path.display().to_string(), body.len() as i64, crate::now(), hash],
            )
            .unwrap();
        let doc = import(&v, "c1").unwrap();
        assert!(crate::docs::get(&v, &doc).unwrap().text.contains("Example Logistics"));
    }

    /// Regression: a dropped folder added nothing, because only plain files were queued.
    #[test]
    fn a_dropped_folder_queues_its_files_and_subfolders_like_a_sweep() {
        let (_d, v) = crate::vault::test_vault();
        let src = tempfile::tempdir().unwrap();
        let s = src.path();
        std::fs::create_dir_all(s.join("Taxes").join("2025")).unwrap();
        std::fs::create_dir(s.join("node_modules")).unwrap();
        std::fs::write(s.join("lease.pdf"), vec![b'x'; 4000]).unwrap();
        std::fs::write(s.join("Taxes").join("w2.pdf"), vec![b'x'; 4000]).unwrap();
        std::fs::write(s.join("Taxes").join("2025").join("1099.docx"), vec![b'x'; 4000]).unwrap();
        std::fs::write(s.join("tool.exe"), vec![0u8; 5000]).unwrap();
        std::fs::write(s.join("node_modules").join("readme.pdf"), vec![b'x'; 4000]).unwrap();
        let alone = tempfile::tempdir().unwrap();
        let file = alone.path().join("passport.pdf");
        std::fs::write(&file, vec![b'x'; 4000]).unwrap();

        let n = add_files(&v, &[s.display().to_string(), file.display().to_string()], &|| false).unwrap();
        assert_eq!(n, 4, "three files in the folder tree, one file on its own");
        let explicit: Vec<(String, bool)> = {
            let conn = v.conn().unwrap();
            let mut st = conn.prepare("SELECT path, explicit FROM candidates ORDER BY path").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect()
        };
        let flag = |name: &str| explicit.iter().find(|(p, _)| p.ends_with(name)).map(|(_, e)| *e);
        assert_eq!(flag("passport.pdf"), Some(true), "a file dropped on its own skips the document filter");
        assert_eq!(flag("1099.docx"), Some(false), "files from a folder go through it, like a sweep");
        assert_eq!((flag("w2.pdf"), flag("lease.pdf")), (Some(false), Some(false)));
        assert_eq!((flag("tool.exe"), flag("readme.pdf")), (None, None), "unsupported types and skipped folders stay out");

        assert_eq!(add_files(&v, &[s.display().to_string()], &|| false).unwrap(), 0, "a second drop queues nothing unchanged");
        assert!(add_files(&v, &[v.dir().display().to_string()], &|| false).is_err(), "the vault folder cannot be added");
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("deed.pdf"), vec![b'x'; 4000]).unwrap();
        assert_eq!(add_files(&v, &[other.path().display().to_string()], &|| true).unwrap(), 0, "a lock stops the walk");
    }
}
