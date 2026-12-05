//! Files that arrive as bytes (paste, drop, the PDF editor) and file versions.
//! An edit never destroys the old file: it becomes a version that can be restored.

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::change::{audit, Actor};
use crate::docs::NewDoc;
use crate::error::{Error, Result};
use crate::model::Guess;
use crate::vault::Vault;

const MAX_BYTES: usize = 80 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct Version {
    pub id: i64,
    pub size: i64,
    pub note: String,
    pub created_at: String,
    pub has_thumb: bool,
}

fn ext_of(name: &str) -> String {
    std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Add bytes (a pasted screenshot, a dropped file, a page exported as DOCX) to the vault.
/// Text is read now; the AI fills in the facts later in the background (`ai_state = pending`).
/// `hint` lets the caller set a title and tags it already knows.
pub fn import_bytes(vault: &Vault, actor: &Actor, file_name: &str, bytes: Vec<u8>, hint: Option<Guess>) -> Result<String> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err(Error::Invalid("the file is empty or larger than 80 MB".into()));
    }
    let ext = ext_of(file_name);
    if !crate::extract::supported(&ext) {
        return Err(Error::Invalid(format!(".{ext} files are not supported")));
    }
    let ex = crate::extract::extract(&bytes, &ext)?;
    let (score, kw) = crate::doctypes::keyword_guess(&ex.text);
    let mut guess = hint.unwrap_or_default();
    if guess.doc_type.is_empty() {
        guess.doc_type = kw.unwrap_or("other").into();
    }
    guess.confidence = guess.confidence.max(f64::from(score));
    guess.source = "keywords".into();
    let id = crate::docs::insert(
        vault,
        NewDoc {
            file_name: file_name.to_string(),
            ext: ext.clone(),
            mime: crate::extract::mime_of(&ext).into(),
            thumb: ex.thumb.clone(),
            view: ex.view.clone(),
            pages: ex.pages,
            text: ex.text,
            source_path: None,
            guess: Some(guess),
            bytes,
        },
    )?;
    audit(&*vault.conn()?, actor, "doc.import", Some(&id), Some(file_name))?;
    Ok(id)
}

/// Replace a document's file with an edited one. The old file is kept as a version.
pub fn replace_file(vault: &Vault, actor: &Actor, id: &str, bytes: Vec<u8>, note: &str) -> Result<()> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err(Error::Invalid("the file is empty or larger than 80 MB".into()));
    }
    let (ext, old_blob, old_thumb, old_size, old_hash): (String, String, Option<String>, i64, String) = vault
        .conn()?
        .query_row("SELECT ext, blob, thumb, size, hash FROM documents WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("document {id}")))?;
    let hash = blake3::hash(&bytes).to_hex().to_string();
    if hash == old_hash {
        return Ok(());
    }
    let other: Option<String> = vault.conn()?.query_row("SELECT title FROM documents WHERE hash = ?1", [&hash], |r| r.get(0)).optional()?;
    if let Some(t) = other {
        return Err(Error::Invalid(format!("the same file is already in the vault as \"{t}\"")));
    }
    let ex = crate::extract::extract(&bytes, &ext)?;
    let blob = vault.blobs.put(&bytes)?;
    let thumb = ex.thumb.as_deref().map(|t| vault.blobs.put(t)).transpose()?;
    let view = ex.view.as_deref().map(|v| vault.blobs.put(v)).transpose()?;
    let conn = vault.conn()?;
    // Under the index lock, write again any blob a concurrent delete removed (see `docs::delete`).
    for data in [Some(&bytes), ex.thumb.as_ref(), ex.view.as_ref()].into_iter().flatten() {
        vault.blobs.put(data)?;
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO doc_versions(doc_id, blob, thumb, size, hash, note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, old_blob, old_thumb, old_size, old_hash, note, crate::now()],
    )?;
    tx.execute(
        "UPDATE documents SET blob = ?2, thumb = ?3, view = ?4, size = ?5, hash = ?6, pages = ?7, text = ?8, embedding = NULL, updated_at = ?9 WHERE id = ?1",
        params![id, blob, thumb, view, bytes.len() as i64, hash, ex.pages, ex.text, crate::now()],
    )?;
    crate::docs::reindex(&tx, id)?;
    audit(&tx, actor, "doc.edit", Some(id), Some(note))?;
    tx.commit()?;
    Ok(())
}

pub fn versions(vault: &Vault, id: &str) -> Result<Vec<Version>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT id, size, note, created_at, thumb IS NOT NULL FROM doc_versions WHERE doc_id = ?1 ORDER BY id DESC")?;
    let rows = st.query_map([id], |r| Ok(Version { id: r.get(0)?, size: r.get(1)?, note: r.get(2)?, created_at: r.get(3)?, has_thumb: r.get(4)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Blob name of a version (for preview and download).
pub fn version_blob(vault: &Vault, id: &str, version: i64) -> Result<String> {
    vault
        .conn()?
        .query_row("SELECT blob FROM doc_versions WHERE doc_id = ?1 AND id = ?2", params![id, version], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("version {version}")))
}

/// Make a version current again. The current file becomes a version, so nothing is lost.
pub fn restore_version(vault: &Vault, id: &str, version: i64) -> Result<()> {
    let blob = version_blob(vault, id, version)?;
    let bytes = vault.blobs.get(&blob)?.to_vec();
    replace_file(vault, &Actor::System, id, bytes, &format!("before restoring version {version}"))?;
    vault.conn()?.execute("DELETE FROM doc_versions WHERE id = ?1", [version])?;
    Ok(())
}

/// Delete every earlier version of a document, and their files when nothing else uses them.
/// The current file stays. Used after a redaction, so the unredacted original is really gone.
/// Returns how many versions were removed.
pub fn delete_versions(vault: &Vault, id: &str) -> Result<usize> {
    let conn = vault.conn()?;
    let exists: i64 = conn.query_row("SELECT count(*) FROM documents WHERE id = ?1", [id], |r| r.get(0))?;
    if exists == 0 {
        return Err(Error::NotFound(format!("document {id}")));
    }
    let old: Vec<(String, Option<String>)> = {
        let mut st = conn.prepare("SELECT blob, thumb FROM doc_versions WHERE doc_id = ?1")?;
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?
    };
    let n = conn.execute("DELETE FROM doc_versions WHERE doc_id = ?1", [id])?;
    // As in `docs::delete`: "still used?" and the delete under one hold of the index lock.
    for name in old.into_iter().flat_map(|(b, t)| [Some(b), t]).flatten() {
        let used: i64 = conn.query_row(
            "SELECT (SELECT count(*) FROM documents WHERE blob = ?1 OR thumb = ?1 OR view = ?1) + (SELECT count(*) FROM doc_versions WHERE blob = ?1 OR thumb = ?1) + (SELECT count(*) FROM candidates WHERE thumb = ?1)",
            [&name],
            |r| r.get(0),
        )?;
        if used == 0 {
            vault.blobs.delete(&name)?;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Change};

    #[test]
    fn import_replace_and_restore() {
        let (_d, v) = crate::vault::test_vault();
        let id = import_bytes(&v, &Actor::User, "note.txt", b"Electricity bill amount due service address".to_vec(), None).unwrap();
        let d = crate::docs::get(&v, &id).unwrap();
        assert_eq!(d.doc.doc_type, "utility_bill");
        assert_eq!(d.doc.ai_state, "pending");
        replace_file(&v, &Actor::User, &id, b"Edited text".to_vec(), "edit").unwrap();
        assert_eq!(crate::docs::get(&v, &id).unwrap().text, "Edited text");
        let vs = versions(&v, &id).unwrap();
        assert_eq!(vs.len(), 1);
        apply(&v, &Actor::User, Change::RestoreVersion { doc_id: id.clone(), version: vs[0].id }).unwrap();
        assert!(crate::docs::get(&v, &id).unwrap().text.starts_with("Electricity"));
        assert_eq!(versions(&v, &id).unwrap().len(), 1, "the edited file is now the version");
        assert!(import_bytes(&v, &Actor::User, "x.exe", vec![1], None).is_err());
    }

    #[test]
    fn delete_versions_removes_the_old_files() {
        let (_d, v) = crate::vault::test_vault();
        let id = import_bytes(&v, &Actor::User, "id.txt", b"Card number 4111 unredacted".to_vec(), None).unwrap();
        let first = crate::docs::blob_names(&v, &id).unwrap().0;
        replace_file(&v, &Actor::User, &id, b"Card number [redacted]".to_vec(), "redacted").unwrap();
        replace_file(&v, &Actor::User, &id, b"Card number [redacted] signed".to_vec(), "signed").unwrap();
        assert_eq!(versions(&v, &id).unwrap().len(), 2);
        assert!(v.blobs.get(&first).is_ok());
        let out = apply(&v, &Actor::User, Change::DeleteVersions { doc_id: id.clone() }).unwrap();
        assert_eq!(out["deleted"], 2);
        assert!(versions(&v, &id).unwrap().is_empty());
        assert!(v.blobs.get(&first).is_err(), "the unredacted file is gone from the vault");
        assert_eq!(crate::docs::get(&v, &id).unwrap().text, "Card number [redacted] signed", "the current file stays");
        let log = crate::change::audit_log(&v, 5).unwrap();
        assert!(log.iter().any(|e| e.action == "doc.versions.delete"));
        assert!(apply(&v, &Actor::User, Change::DeleteVersions { doc_id: "nope".into() }).is_err());
    }
}
