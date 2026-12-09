//! Documents in the vault: queries and the changes that `change::apply` calls.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::{Error, Result};
use crate::model::{DocDetail, DocFilter, DocPatch, DocSummary, Facet, Facets, Guess, Status};
use crate::vault::Vault;

/// Everything needed to add a file to the vault.
pub struct NewDoc {
    pub file_name: String,
    pub ext: String,
    pub mime: String,
    pub bytes: Vec<u8>,
    pub thumb: Option<Vec<u8>>,
    pub view: Option<Vec<u8>>,
    pub pages: i64,
    pub text: String,
    pub source_path: Option<String>,
    pub guess: Option<Guess>,
}

const SUMMARY_COLS: &str = "id, title, doc_type, country, holder, doc_number, issuer, issue_date, expiry_date, file_name, ext, mime, size, pages, thumb IS NOT NULL, ai_state, starred, source_path, added_at, updated_at";

fn summary_from_row(r: &Row, today: time::Date) -> rusqlite::Result<DocSummary> {
    let expiry: Option<String> = r.get(8)?;
    Ok(DocSummary {
        id: r.get(0)?,
        title: r.get(1)?,
        doc_type: r.get(2)?,
        country: r.get(3)?,
        holder: r.get(4)?,
        doc_number: r.get(5)?,
        issuer: r.get(6)?,
        issue_date: r.get(7)?,
        status: Status::of(expiry.as_deref(), today),
        expiry_date: expiry,
        tags: Vec::new(),
        file_name: r.get(9)?,
        ext: r.get(10)?,
        mime: r.get(11)?,
        size: r.get(12)?,
        pages: r.get(13)?,
        has_thumb: r.get(14)?,
        ai_state: r.get(15)?,
        starred: r.get(16)?,
        source_path: r.get(17)?,
        added_at: r.get(18)?,
        updated_at: r.get(19)?,
    })
}

pub fn tags_of(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut st = conn.prepare_cached("SELECT tag FROM doc_tags WHERE doc_id = ?1 ORDER BY tag")?;
    let rows = st.query_map([id], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Add a document. Returns its id, or the id of the existing document with the same bytes.
pub fn insert(vault: &Vault, nd: NewDoc) -> Result<String> {
    let hash = blake3::hash(&nd.bytes).to_hex().to_string();
    if let Some(id) = vault.conn()?.query_row("SELECT id FROM documents WHERE hash = ?1", [&hash], |r| r.get::<_, String>(0)).optional()? {
        return Ok(id);
    }
    // Encrypt and write blobs before taking the index lock: this is the slow part.
    let blob = vault.blobs.put(&nd.bytes)?;
    let thumb = nd.thumb.as_deref().map(|t| vault.blobs.put(t)).transpose()?;
    let view = nd.view.as_deref().map(|v| vault.blobs.put(v)).transpose()?;
    let g = nd.guess.unwrap_or_default();
    let id = uuid::Uuid::new_v4().to_string();
    let now = crate::now();
    let title = if g.title.trim().is_empty() { stem(&nd.file_name) } else { g.title.trim().to_string() };
    // A title given with the file (a page saved as Word, a part cut from a PDF, a paste the user
    // named) is the user's: the AI may fill in facts later but not rename it. Inbox files
    // (with a source path) and AI titles stay open to a better AI title.
    let title_locked = g.source != "ai" && !g.title.trim().is_empty() && nd.source_path.is_none();
    let ai_state = if g.source == "ai" { "done" } else { "pending" };
    let conn = vault.conn()?;
    // A delete of a document with the same bytes may have removed the blob since `put` above
    // (it checks "still used?" and deletes under this lock). Under the lock, put it back if
    // so: a no-op existence check when nothing raced.
    for data in [Some(&nd.bytes), nd.thumb.as_ref(), nd.view.as_ref()].into_iter().flatten() {
        vault.blobs.put(data)?;
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO documents (id, title, doc_type, country, holder, doc_number, issuer, issue_date, expiry_date, summary, file_name, ext, mime, size, hash, blob, thumb, view, pages, text, source_path, ai_state, ai_confidence, fields_json, added_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?25)",
        params![
            id,
            title,
            crate::doctypes::normalize(&g.doc_type),
            clean_country(g.country.as_deref()),
            nonempty(g.holder.as_deref()),
            nonempty(g.doc_number.as_deref()),
            nonempty(g.issuer.as_deref()),
            g.issue_date.as_deref().and_then(crate::parse_date).map(|d| d.to_string()),
            g.expiry_date.as_deref().and_then(crate::parse_date).map(|d| d.to_string()),
            g.summary,
            nd.file_name,
            nd.ext,
            nd.mime,
            nd.bytes.len() as i64,
            hash,
            blob,
            thumb,
            view,
            nd.pages,
            nd.text,
            nd.source_path,
            ai_state,
            (g.source == "ai").then_some(g.confidence),
            serde_json::to_string(&g.fields)?,
            now,
        ],
    )?;
    write_tags(&tx, &id, &g.tags)?;
    reindex(&tx, &id)?;
    tx.execute("UPDATE documents SET title_locked = ?2 WHERE id = ?1", params![id, title_locked])?;
    // Added again on purpose: a later sweep may offer this file again.
    tx.execute("DELETE FROM deleted_files WHERE hash = ?1", [&hash])?;
    tx.commit()?;
    Ok(id)
}

/// Apply an AI result to an existing document without overwriting what the user typed.
pub fn apply_guess(vault: &Vault, id: &str, g: &Guess, embedding: Option<&[f32]>) -> Result<()> {
    let conn = vault.conn()?;
    let cur = get_with(&conn, id)?;
    let keep = |old: &Option<String>, new: &Option<String>| old.clone().filter(|s| !s.is_empty()).or_else(|| new.clone().filter(|s| !s.trim().is_empty()));
    let doc_type = if cur.doc.doc_type == "other" { crate::doctypes::normalize(&g.doc_type).to_string() } else { cur.doc.doc_type.clone() };
    let locked: bool = conn.query_row("SELECT title_locked FROM documents WHERE id = ?1", [id], |r| r.get(0))?;
    let plain = cur.doc.title.trim().is_empty() || cur.doc.title == stem(&cur.doc.file_name);
    let title = if !locked && plain && !g.title.trim().is_empty() { g.title.trim().to_string() } else { cur.doc.title.clone() };
    let mut fields = g.fields.clone();
    fields.extend(cur.fields.clone());
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE documents SET title = ?2, doc_type = ?3, country = ?4, holder = ?5, doc_number = ?6, issuer = ?7, issue_date = ?8, expiry_date = ?9,
         summary = CASE WHEN summary = '' THEN ?10 ELSE summary END, fields_json = ?11, ai_state = 'done', ai_confidence = ?12,
         embedding = COALESCE(?13, embedding), updated_at = ?14 WHERE id = ?1",
        params![
            id,
            title,
            doc_type,
            clean_country(keep(&cur.doc.country, &g.country).as_deref()),
            keep(&cur.doc.holder, &g.holder),
            keep(&cur.doc.doc_number, &g.doc_number),
            keep(&cur.doc.issuer, &g.issuer),
            keep(&cur.doc.issue_date, &g.issue_date).as_deref().and_then(crate::parse_date).map(|d| d.to_string()),
            keep(&cur.doc.expiry_date, &g.expiry_date).as_deref().and_then(crate::parse_date).map(|d| d.to_string()),
            g.summary,
            serde_json::to_string(&fields)?,
            g.confidence,
            embedding.map(crate::search::encode_vec),
            crate::now(),
        ],
    )?;
    let mut tags = cur.doc.tags.clone();
    tags.extend(g.tags.iter().cloned());
    write_tags(&tx, id, &tags)?;
    reindex(&tx, id)?;
    tx.commit()?;
    Ok(())
}

pub fn set_ai_state(vault: &Vault, id: &str, state: &str) -> Result<()> {
    vault.conn()?.execute("UPDATE documents SET ai_state = ?2 WHERE id = ?1", [id, state])?;
    Ok(())
}

pub fn set_embedding(vault: &Vault, id: &str, v: &[f32]) -> Result<()> {
    vault.conn()?.execute("UPDATE documents SET embedding = ?2 WHERE id = ?1", params![id, crate::search::encode_vec(v)])?;
    Ok(())
}

pub fn list(vault: &Vault, f: &DocFilter) -> Result<Vec<DocSummary>> {
    let conn = vault.conn()?;
    list_with(&conn, f)
}

pub(crate) fn list_with(conn: &Connection, f: &DocFilter) -> Result<Vec<DocSummary>> {
    let today = crate::today();
    let mut sql = format!("SELECT {SUMMARY_COLS} FROM documents d WHERE 1=1");
    let mut args: Vec<String> = Vec::new();
    if let Some(t) = &f.doc_type {
        args.push(t.clone());
        sql += &format!(" AND doc_type = ?{}", args.len());
    }
    if let Some(c) = &f.country {
        args.push(c.clone());
        sql += &format!(" AND country = ?{}", args.len());
    }
    if let Some(tag) = &f.tag {
        args.push(tag.clone());
        sql += &format!(" AND EXISTS (SELECT 1 FROM doc_tags t WHERE t.doc_id = d.id AND t.tag = ?{})", args.len());
    }
    if f.starred == Some(true) {
        sql += " AND starred = 1";
    }
    sql += " ORDER BY added_at DESC";
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(rusqlite::params_from_iter(args.iter()), |r| summary_from_row(r, today))?;
    let mut out: Vec<DocSummary> = rows.collect::<std::result::Result<_, _>>()?;
    if let Some(s) = f.status {
        out.retain(|d| d.status == s);
    }
    if let Some(only) = &f.only {
        let rank: std::collections::HashMap<&str, usize> = only.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
        out.retain(|d| rank.contains_key(d.id.as_str()));
        out.sort_by_key(|d| rank[d.id.as_str()]);
    }
    if out.len() > 64 {
        // Many rows: all tags in one pass instead of one query per document.
        let mut by_doc: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
        let mut st = conn.prepare_cached("SELECT doc_id, tag FROM doc_tags ORDER BY doc_id, tag")?;
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, tag) = row?;
            by_doc.entry(id).or_default().push(tag);
        }
        for d in &mut out {
            d.tags = by_doc.remove(&d.id).unwrap_or_default();
        }
    } else {
        for d in &mut out {
            d.tags = tags_of(conn, &d.id)?;
        }
    }
    Ok(out)
}

pub fn get(vault: &Vault, id: &str) -> Result<DocDetail> {
    get_with(&*vault.conn()?, id)
}

pub(crate) fn get_with(conn: &Connection, id: &str) -> Result<DocDetail> {
    let today = crate::today();
    let (mut doc, notes, summary, fields, text, conf) = conn
        .query_row(&format!("SELECT {SUMMARY_COLS}, notes, summary, fields_json, text, ai_confidence FROM documents WHERE id = ?1"), [id], |r| {
            Ok((summary_from_row(r, today)?, r.get::<_, String>(20)?, r.get::<_, String>(21)?, r.get::<_, String>(22)?, r.get::<_, String>(23)?, r.get::<_, Option<f64>>(24)?))
        })
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("document {id}")))?;
    doc.tags = tags_of(conn, id)?;
    let fields: BTreeMap<String, String> = serde_json::from_str(&fields).unwrap_or_default();
    Ok(DocDetail { doc, notes, summary, fields, text, ai_confidence: conf })
}

/// The stored file names of a document: (original blob, thumbnail, viewable image).
pub fn blob_names(vault: &Vault, id: &str) -> Result<(String, Option<String>, Option<String>, String)> {
    vault
        .conn()?
        .query_row("SELECT blob, thumb, view, mime FROM documents WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("document {id}")))
}

pub fn update(vault: &Vault, id: &str, p: &DocPatch) -> Result<()> {
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    let exists: bool = tx.query_row("SELECT count(*) FROM documents WHERE id = ?1", [id], |r| r.get::<_, i64>(0))? > 0;
    if !exists {
        return Err(Error::NotFound(format!("document {id}")));
    }
    let set = |col: &str, v: Option<String>| -> Result<()> {
        tx.execute(&format!("UPDATE documents SET {col} = ?2 WHERE id = ?1"), params![id, v])?;
        Ok(())
    };
    if let Some(t) = &p.title {
        if t.trim().is_empty() {
            return Err(Error::Invalid("the title cannot be empty".into()));
        }
        set("title", Some(t.trim().to_string()))?;
        // A title the user typed is never replaced by a later AI run.
        tx.execute("UPDATE documents SET title_locked = 1 WHERE id = ?1", [id])?;
    }
    if let Some(t) = &p.doc_type {
        set("doc_type", Some(crate::doctypes::normalize(t).to_string()))?;
    }
    if let Some(c) = &p.country {
        // Empty clears it; a value that is not a country is refused, so a typo never wipes the old one.
        let code = clean_country(Some(c));
        if code.is_none() && !c.trim().is_empty() {
            return Err(Error::Invalid(format!("{} is not a country (use a code such as US or a name such as Thailand)", c.trim())));
        }
        set("country", code)?;
    }
    for (col, v) in [("holder", &p.holder), ("doc_number", &p.doc_number), ("issuer", &p.issuer)] {
        if let Some(v) = v {
            set(col, nonempty(Some(v)))?;
        }
    }
    for (col, v) in [("issue_date", &p.issue_date), ("expiry_date", &p.expiry_date)] {
        if let Some(v) = v {
            let d = if v.trim().is_empty() { None } else { Some(crate::parse_date(v).ok_or_else(|| Error::Invalid(format!("{v} is not a date (use YYYY-MM-DD)")))?.to_string()) };
            set(col, d)?;
        }
    }
    if let Some(n) = &p.notes {
        tx.execute("UPDATE documents SET notes = ?2 WHERE id = ?1", params![id, n])?;
    }
    if let Some(s) = &p.summary {
        tx.execute("UPDATE documents SET summary = ?2 WHERE id = ?1", params![id, s])?;
    }
    if let Some(f) = &p.fields {
        let f: BTreeMap<_, _> = f.iter().filter(|(k, _)| !k.trim().is_empty()).collect();
        tx.execute("UPDATE documents SET fields_json = ?2 WHERE id = ?1", params![id, serde_json::to_string(&f)?])?;
    }
    if let Some(s) = p.starred {
        tx.execute("UPDATE documents SET starred = ?2 WHERE id = ?1", params![id, s])?;
    }
    tx.execute("UPDATE documents SET updated_at = ?2 WHERE id = ?1", params![id, crate::now()])?;
    reindex(&tx, id)?;
    tx.commit()?;
    Ok(())
}

/// Lower-case, no leading `#`, spaces become `-`. Empty tags are dropped.
pub fn normalize_tag(t: &str) -> String {
    dossier_pure::tags::normalize(t)
}

fn write_tags(conn: &Connection, id: &str, tags: &[String]) -> Result<Vec<String>> {
    let mut clean: Vec<String> = tags.iter().map(|t| normalize_tag(t)).filter(|t| !t.is_empty() && t.chars().count() <= 40).collect();
    clean.sort();
    clean.dedup();
    conn.execute("DELETE FROM doc_tags WHERE doc_id = ?1", [id])?;
    for t in &clean {
        conn.execute("INSERT OR IGNORE INTO tags(name) VALUES (?1)", [t])?;
        conn.execute("INSERT OR IGNORE INTO doc_tags(doc_id, tag) VALUES (?1, ?2)", [id, t])?;
    }
    Ok(clean)
}

pub fn set_tags(vault: &Vault, id: &str, tags: &[String]) -> Result<Vec<String>> {
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    if tx.query_row("SELECT count(*) FROM documents WHERE id = ?1", [id], |r| r.get::<_, i64>(0))? == 0 {
        return Err(Error::NotFound(format!("document {id}")));
    }
    let out = write_tags(&tx, id, tags)?;
    tx.execute("UPDATE documents SET updated_at = ?2 WHERE id = ?1", params![id, crate::now()])?;
    reindex(&tx, id)?;
    tx.commit()?;
    Ok(out)
}

pub fn rename_tag(vault: &Vault, from: &str, to: &str) -> Result<String> {
    let to = normalize_tag(to);
    if to.is_empty() {
        return Err(Error::Invalid("the tag name cannot be empty".into()));
    }
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    let ids: Vec<String> = {
        let mut st = tx.prepare("SELECT doc_id FROM doc_tags WHERE tag = ?1")?;
        st.query_map([from], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?
    };
    tx.execute("INSERT OR IGNORE INTO tags(name, color) SELECT ?2, color FROM tags WHERE name = ?1", [from, &to])?;
    tx.execute("INSERT OR IGNORE INTO doc_tags(doc_id, tag) SELECT doc_id, ?2 FROM doc_tags WHERE tag = ?1", [from, &to])?;
    tx.execute("INSERT OR IGNORE INTO page_tags(page_id, tag) SELECT page_id, ?2 FROM page_tags WHERE tag = ?1", [from, &to])?;
    let pages: Vec<String> = {
        let mut st = tx.prepare("SELECT page_id FROM page_tags WHERE tag = ?1")?;
        st.query_map([&to], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?
    };
    tx.execute("DELETE FROM tags WHERE name = ?1 AND name <> ?2", [from, &to])?;
    for id in &ids {
        reindex(&tx, id)?;
    }
    for p in &pages {
        crate::pages::reindex(&tx, p)?;
    }
    tx.commit()?;
    Ok(to)
}

pub fn delete_tag(vault: &Vault, name: &str) -> Result<()> {
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    let ids: Vec<String> = {
        let mut st = tx.prepare("SELECT doc_id FROM doc_tags WHERE tag = ?1")?;
        st.query_map([name], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?
    };
    tx.execute("DELETE FROM tags WHERE name = ?1", [name])?;
    for id in &ids {
        reindex(&tx, id)?;
    }
    tx.commit()?;
    Ok(())
}

/// Delete a document and its blobs (when no other document uses them).
pub fn delete(vault: &Vault, id: &str) -> Result<()> {
    let names: Vec<String> = {
        let conn = vault.conn()?;
        let (blob, thumb, view): (String, Option<String>, Option<String>) = conn
            .query_row("SELECT blob, thumb, view FROM documents WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("document {id}")))?;
        let old: Vec<(String, Option<String>)> = {
            let mut st = conn.prepare("SELECT blob, thumb FROM doc_versions WHERE doc_id = ?1")?;
            st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?
        };
        let tx = conn.unchecked_transaction()?;
        // Remember the file (and its earlier versions) so a sweep does not offer it again.
        // Adding it by hand still works: `inbox::add_files`, drop or paste.
        let now = crate::now();
        tx.execute("INSERT OR IGNORE INTO deleted_files(hash, deleted_at) SELECT hash, ?2 FROM documents WHERE id = ?1", params![id, now])?;
        tx.execute("INSERT OR IGNORE INTO deleted_files(hash, deleted_at) SELECT hash, ?2 FROM doc_versions WHERE doc_id = ?1", params![id, now])?;
        unindex(&tx, id)?;
        tx.execute("DELETE FROM documents WHERE id = ?1", [id])?;
        tx.execute("UPDATE candidates SET state = 'ignored', doc_id = NULL, reason = ?2 WHERE doc_id = ?1", params![id, DELETED_REASON])?;
        tx.commit()?;
        let mut names: Vec<String> = [Some(blob), thumb, view].into_iter().flatten().collect();
        names.extend(old.into_iter().flat_map(|(b, t)| [Some(b), t]).flatten());
        names
    };
    // "Still used?" and the delete happen under one hold of the index lock; writers that
    // reference a blob (`insert`, `files::replace_file`, the worker's thumbnails) write the
    // file again under the same lock, so a blob is never removed between their check and row.
    let conn = vault.conn()?;
    for n in names {
        let used: i64 = conn.query_row(
            "SELECT (SELECT count(*) FROM documents WHERE blob = ?1 OR thumb = ?1 OR view = ?1) + (SELECT count(*) FROM doc_versions WHERE blob = ?1 OR thumb = ?1) + (SELECT count(*) FROM candidates WHERE thumb = ?1)",
            [&n],
            |r| r.get(0),
        )?;
        if used == 0 {
            vault.blobs.delete(&n)?;
        }
    }
    Ok(())
}

/// Rebuild the full-text row of one document.
/// Remove a document's full-text row. Found through `documents_fts_rows` (its FTS rowid): the
/// FTS `id` column is not indexed, so `DELETE … WHERE id = ?` read the whole full-text table on
/// every import and edit (42 ms per import at 5,000 documents, growing with the vault).
fn unindex(conn: &Connection, id: &str) -> Result<()> {
    let row: Option<i64> = conn.query_row("SELECT fts_rowid FROM documents_fts_rows WHERE doc_id = ?1", [id], |r| r.get(0)).optional()?;
    if let Some(r) = row {
        conn.execute("DELETE FROM documents_fts WHERE rowid = ?1", [r])?;
        conn.execute("DELETE FROM documents_fts_rows WHERE doc_id = ?1", [id])?;
    }
    Ok(())
}

pub(crate) fn reindex(conn: &Connection, id: &str) -> Result<()> {
    unindex(conn, id)?;
    let n = conn.execute(
        "INSERT INTO documents_fts(id, title, holder, doc_number, tags, body)
         SELECT d.id, d.title || ' ' || d.doc_type || ' ' || COALESCE(d.country, '') || ' ' || COALESCE(d.issuer, ''), COALESCE(d.holder, ''), COALESCE(d.doc_number, ''),
                COALESCE((SELECT group_concat(tag, ' ') FROM doc_tags WHERE doc_id = d.id), ''),
                d.summary || ' ' || d.notes || ' ' || d.file_name || ' ' || d.fields_json || ' ' || d.text
         FROM documents d WHERE d.id = ?1",
        [id],
    )?;
    if n == 1 {
        conn.execute("INSERT OR REPLACE INTO documents_fts_rows(doc_id, fts_rowid) VALUES (?1, ?2)", params![id, conn.last_insert_rowid()])?;
    }
    Ok(())
}

pub fn facets(vault: &Vault) -> Result<Facets> {
    let conn = vault.conn()?;
    let group = |sql: &str| -> Result<Vec<Facet>> {
        let mut st = conn.prepare(sql)?;
        let rows = st.query_map([], |r| Ok(Facet { key: r.get(0)?, count: r.get(1)? }))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    };
    let today = crate::today();
    let expiries: Vec<Option<String>> = {
        let mut st = conn.prepare("SELECT expiry_date FROM documents")?;
        st.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?
    };
    let statuses: Vec<Status> = expiries.iter().map(|e| Status::of(e.as_deref(), today)).collect();
    Ok(Facets {
        total: expiries.len() as i64,
        types: group("SELECT doc_type, count(*) FROM documents GROUP BY doc_type ORDER BY count(*) DESC")?,
        countries: group("SELECT country, count(*) FROM documents WHERE country IS NOT NULL GROUP BY country ORDER BY count(*) DESC")?,
        tags: group(
            "SELECT t.name, (SELECT count(*) FROM doc_tags WHERE tag = t.name) + (SELECT count(*) FROM page_tags WHERE tag = t.name) AS n FROM tags t WHERE n > 0 ORDER BY t.name",
        )?,
        expired: statuses.iter().filter(|s| **s == Status::Expired).count() as i64,
        expiring: statuses.iter().filter(|s| **s == Status::Expiring).count() as i64,
        starred: conn.query_row("SELECT count(*) FROM documents WHERE starred = 1", [], |r| r.get(0))?,
        inbox: conn.query_row("SELECT count(*) FROM candidates WHERE state = 'pending'", [], |r| r.get(0))?,
    })
}

/// The Inbox note on a file whose document was deleted.
pub const DELETED_REASON: &str = "you deleted this from the vault";

/// Was a file with these bytes deleted from the vault?
pub fn was_deleted(conn: &Connection, hash: &str) -> Result<bool> {
    Ok(conn.query_row("SELECT count(*) FROM deleted_files WHERE hash = ?1", [hash], |r| r.get::<_, i64>(0))? > 0)
}

pub fn stem(file_name: &str) -> String {
    std::path::Path::new(file_name).file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ")).unwrap_or_else(|| file_name.to_string()).trim().to_string()
}

/// A value, or None for blanks and fillers like "N/A" that models write for missing facts.
pub fn nonempty(v: Option<&str>) -> Option<String> {
    const EMPTY: &[&str] = &["null", "unknown", "n/a", "na", "none", "-", "--", "not applicable", "not available"];
    v.map(str::trim).filter(|s| !s.is_empty() && !EMPTY.iter().any(|e| s.eq_ignore_ascii_case(e))).map(String::from)
}

/// Keep only a valid ISO 3166 alpha-2 shape (two letters), upper-case.
pub fn clean_country(v: Option<&str>) -> Option<String> {
    let v = v?.trim().to_uppercase();
    let v = crate::countries::to_alpha2(&v)?;
    Some(v.to_string())
}

#[cfg(test)]
pub(crate) fn insert_for_test(vault: &Vault, text: &str, doc_type: &str) -> String {
    insert(
        vault,
        NewDoc {
            file_name: format!("{doc_type}.txt"),
            ext: "txt".into(),
            mime: "text/plain".into(),
            bytes: text.as_bytes().to_vec(),
            thumb: None,
            view: None,
            pages: 1,
            text: text.into(),
            source_path: None,
            guess: Some(Guess { doc_type: doc_type.into(), title: format!("Test {doc_type}"), source: "keywords".into(), ..Default::default() }),
        },
    )
    .expect("insert test doc")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};

    /// One full-text row per document, found by its mapped rowid: edits replace it, a delete
    /// removes it, and search follows.
    #[test]
    fn full_text_rows_follow_edits_and_deletes() {
        let (_d, v) = crate::vault::test_vault();
        let a = insert_for_test(&v, "Water bill from the city", "utility_bill");
        let b = insert_for_test(&v, "Passport of Jane", "passport");
        let fts_rows = |id: &str| v.conn().unwrap().query_row("SELECT count(*) FROM documents_fts WHERE id = ?1", [id], |r| r.get::<_, i64>(0)).unwrap();
        for title in ["Zebra statement", "Quokka statement"] {
            apply(&v, &Actor::User, Change::UpdateDoc { id: a.clone(), patch: crate::model::DocPatch { title: Some(title.into()), ..Default::default() } }).unwrap();
        }
        apply(&v, &Actor::User, Change::SetTags { id: a.clone(), tags: vec!["home".into()] }).unwrap();
        assert_eq!((fts_rows(&a), fts_rows(&b)), (1, 1));
        assert_eq!(crate::search::keyword(&v, "quokka", 10).unwrap(), vec![a.clone()]);
        assert!(crate::search::keyword(&v, "zebra", 10).unwrap().is_empty(), "the old title is gone");
        apply(&v, &Actor::User, Change::DeleteDoc { id: a.clone() }).unwrap();
        assert_eq!(fts_rows(&a), 0);
        let mapped: i64 = v.conn().unwrap().query_row("SELECT count(*) FROM documents_fts_rows", [], |r| r.get(0)).unwrap();
        assert_eq!(mapped, 1);
        assert_eq!(crate::search::keyword(&v, "passport", 10).unwrap(), vec![b]);
    }

    /// Deleting a document while the same bytes are imported again: the import must never end
    /// up pointing at a blob the delete removed.
    #[test]
    fn delete_racing_an_import_of_the_same_bytes_keeps_the_blob() {
        let (_d, v) = crate::vault::test_vault();
        let v = std::sync::Arc::new(v);
        let nd = |text: &str, name: &str| NewDoc {
            file_name: name.into(),
            ext: "txt".into(),
            mime: "text/plain".into(),
            bytes: text.as_bytes().to_vec(),
            thumb: None,
            view: None,
            pages: 1,
            text: text.into(),
            source_path: None,
            guess: None,
        };
        let mut lost = 0;
        for i in 0..150 {
            let text = format!("Fake lease agreement number {i} for Jane Fakeperson");
            let first = insert(&v, nd(&text, "a.txt")).unwrap();
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
            let (v1, b1) = (v.clone(), barrier.clone());
            let del = std::thread::spawn(move || {
                b1.wait();
                delete(&v1, &first).unwrap();
            });
            let (v2, b2, t2) = (v.clone(), barrier.clone(), text.clone());
            let add = std::thread::spawn(move || {
                b2.wait();
                insert(&v2, nd(&t2, "b.txt"))
            });
            del.join().unwrap();
            let id = add.join().unwrap().unwrap();
            // The import may have found the first document just before it was deleted; then
            // there is nothing to check. Otherwise its file must be readable.
            let row: Option<String> = v.conn().unwrap().query_row("SELECT blob FROM documents WHERE id = ?1", [&id], |r| r.get(0)).optional().unwrap();
            if let Some(blob) = row
                && v.blobs.get(&blob).is_err()
            {
                lost += 1;
            }
            let _ = delete(&v, &id);
        }
        assert_eq!(lost, 0, "{lost} imports lost their file to a concurrent delete");
    }

    #[test]
    fn update_tags_and_filters() {
        let (_d, v) = crate::vault::test_vault();
        let id = insert_for_test(&v, "electricity bill service address 12 Main St", "utility_bill");
        let patch = DocPatch { country: Some("usa".into()), expiry_date: Some("2020-01-01".into()), ..Default::default() };
        apply(&v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch }).unwrap();
        apply(&v, &Actor::User, Change::SetTags { id: id.clone(), tags: vec!["#Proof of Address".into(), "home".into()] }).unwrap();
        let d = get(&v, &id).unwrap();
        assert_eq!(d.doc.country.as_deref(), Some("US"));
        assert_eq!(d.doc.status, Status::Expired);
        assert_eq!(d.doc.tags, vec!["home", "proof-of-address"]);
        let f = DocFilter { tag: Some("home".into()), ..Default::default() };
        assert_eq!(list(&v, &f).unwrap().len(), 1);
        let bad = DocPatch { issue_date: Some("someday".into()), ..Default::default() };
        assert!(apply(&v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch: bad }).is_err());
        let typo = DocPatch { country: Some("Narnia".into()), ..Default::default() };
        assert!(apply(&v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch: typo }).is_err());
        assert_eq!(get(&v, &id).unwrap().doc.country.as_deref(), Some("US"));
        let clear = DocPatch { country: Some(String::new()), ..Default::default() };
        apply(&v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch: clear }).unwrap();
        assert_eq!(get(&v, &id).unwrap().doc.country, None);
        apply(&v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch: DocPatch { country: Some("US".into()), ..Default::default() } }).unwrap();
        apply(&v, &Actor::User, Change::RenameTag { from: "home".into(), to: "House".into() }).unwrap();
        assert_eq!(get(&v, &id).unwrap().doc.tags, vec!["house", "proof-of-address"]);
        assert_eq!(facets(&v).unwrap().expired, 1);
        assert!(crate::change::audit_log(&v, 10).unwrap().len() >= 3);
    }

    #[test]
    fn the_ai_does_not_rename_a_chosen_title() {
        let (_d, v) = crate::vault::test_vault();
        let ai = Guess { title: "Visa checklist - Jane Sample".into(), doc_type: "letter".into(), source: "ai".into(), confidence: 0.9, ..Default::default() };
        let new = |name: &str, title: &str, source_path: Option<&str>| {
            let guess = Some(Guess { title: title.into(), source: "keywords".into(), ..Default::default() });
            let nd = NewDoc { file_name: name.into(), ext: "docx".into(), mime: "x".into(), bytes: name.as_bytes().to_vec(), thumb: None, view: None, pages: 1, text: String::new(), source_path: source_path.map(String::from), guess };
            insert(&v, nd).unwrap()
        };
        // "Save to vault as Word" from a page titled "Untitled": the page title stays.
        let page = new("Untitled.docx", "Untitled", None);
        apply_guess(&v, &page, &ai, None).unwrap();
        assert_eq!(get(&v, &page).unwrap().doc.title, "Untitled");
        assert_eq!(get(&v, &page).unwrap().doc.doc_type, "letter", "the AI still fills in the facts");
        // A file from the Inbox named only by its file name gets the AI title.
        let swept = new("scan_0001.docx", "scan 0001", Some("C:/x/scan_0001.docx"));
        apply_guess(&v, &swept, &ai, None).unwrap();
        assert_eq!(get(&v, &swept).unwrap().doc.title, "Visa checklist - Jane Sample");
        // Added with no title: it is named after the file, and the AI may name it.
        let pasted = new("Pasted file.docx", "", None);
        apply_guess(&v, &pasted, &ai, None).unwrap();
        assert_eq!(get(&v, &pasted).unwrap().doc.title, "Visa checklist - Jane Sample");
        // A title the user typed (even the file name) stays.
        let typed = new("notes.docx", "", None);
        apply(&v, &Actor::User, Change::UpdateDoc { id: typed.clone(), patch: DocPatch { title: Some("notes".into()), ..Default::default() } }).unwrap();
        apply_guess(&v, &typed, &ai, None).unwrap();
        assert_eq!(get(&v, &typed).unwrap().doc.title, "notes");
    }

    #[test]
    fn same_bytes_are_one_document() {
        let (_d, v) = crate::vault::test_vault();
        let a = insert_for_test(&v, "same", "other");
        let b = insert_for_test(&v, "same", "other");
        assert_eq!(a, b);
        apply(&v, &Actor::User, Change::DeleteDoc { id: a.clone() }).unwrap();
        assert!(get(&v, &a).is_err());
    }
}
