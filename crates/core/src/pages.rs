//! Pages: Markdown (Markdoc) notes inside the vault, with tags and links to documents and
//! other pages written as `[[file:<id>|label]]` and `[[page:<id>|label]]`. Bodies are
//! stored in the encrypted index. The link graph gives backlinks and "related" items.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::DocSummary;
use crate::vault::Vault;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub body: String,
    pub tags: Vec<String>,
    pub starred: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PageSummary {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub tags: Vec<String>,
    pub starred: bool,
    pub excerpt: String,
    pub updated_at: String,
}

/// What the editor sends. An empty id creates a page.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PageInput {
    #[serde(default)]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub starred: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Link {
    pub kind: String,
    pub id: String,
}

/// All `[[file:..]]` and `[[page:..]]` targets in a body, in order, without repeats.
pub fn parse_links(body: &str) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else { break };
        let inner = &after[..end];
        if let Some((kind, target)) = inner.split_once(':') {
            let id = target.split('|').next().unwrap_or("").trim();
            let kind = kind.trim();
            if (kind == "file" || kind == "page") && !id.is_empty() && !id.contains(char::is_whitespace) {
                let l = Link { kind: kind.into(), id: id.into() };
                if !out.contains(&l) {
                    out.push(l);
                }
            }
        }
        rest = &after[end + 2..];
    }
    out
}

/// Plain text of a body for search and excerpts: link labels kept, markup dropped.
pub fn plain_text(body: &str) -> String {
    let mut s = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        s.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("]]") {
            Some(end) => {
                let inner = &after[..end];
                s.push_str(inner.split('|').nth(1).unwrap_or(inner));
                rest = &after[end + 2..];
            }
            None => {
                rest = after;
                break;
            }
        }
    }
    s.push_str(rest);
    s.lines()
        .map(|l| {
            let l = l.trim_start_matches(['#', '>', '-', '*', ' ']);
            let l = l.strip_prefix("[ ] ").or_else(|| l.strip_prefix("[x] ")).or_else(|| l.strip_prefix("[X] ")).unwrap_or(l);
            l.replace("**", "").replace('`', "")
        })
        .filter(|l| !l.starts_with("{%") && !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn page_tags(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut st = conn.prepare_cached("SELECT tag FROM page_tags WHERE page_id = ?1 ORDER BY tag")?;
    let rows = st.query_map([id], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn save(vault: &Vault, input: PageInput) -> Result<String> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("the page needs a title".into()));
    }
    let now = crate::now();
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    let id = if input.id.trim().is_empty() {
        let id = uuid::Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO pages(id, title, icon, body, starred, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![id, title, input.icon, input.body, input.starred, now],
        )?;
        id
    } else {
        let n = tx.execute(
            "UPDATE pages SET title = ?2, icon = ?3, body = ?4, starred = ?5, updated_at = ?6 WHERE id = ?1",
            params![input.id, title, input.icon, input.body, input.starred, now],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("page {}", input.id)));
        }
        input.id.clone()
    };
    let mut tags: Vec<String> = input.tags.iter().map(|t| crate::docs::normalize_tag(t)).filter(|t| !t.is_empty()).collect();
    tags.sort();
    tags.dedup();
    tx.execute("DELETE FROM page_tags WHERE page_id = ?1", [&id])?;
    for t in &tags {
        tx.execute("INSERT OR IGNORE INTO tags(name) VALUES (?1)", [t])?;
        tx.execute("INSERT OR IGNORE INTO page_tags(page_id, tag) VALUES (?1, ?2)", [&id, t])?;
    }
    tx.execute("DELETE FROM links WHERE src_page = ?1", [&id])?;
    for l in parse_links(&input.body) {
        tx.execute("INSERT OR IGNORE INTO links(src_page, dst_kind, dst_id) VALUES (?1, ?2, ?3)", params![id, l.kind, l.id])?;
    }
    reindex(&tx, &id)?;
    tx.commit()?;
    Ok(id)
}

pub(crate) fn reindex(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM pages_fts WHERE id = ?1", [id])?;
    let row: Option<(String, String)> = conn.query_row("SELECT title, body FROM pages WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if let Some((title, body)) = row {
        let tags = page_tags(conn, id)?.join(" ");
        conn.execute("INSERT INTO pages_fts(id, title, tags, body) VALUES (?1, ?2, ?3, ?4)", params![id, title, tags, plain_text(&body)])?;
    }
    Ok(())
}

pub fn delete(vault: &Vault, id: &str) -> Result<()> {
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM pages_fts WHERE id = ?1", [id])?;
    if tx.execute("DELETE FROM pages WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound(format!("page {id}")));
    }
    tx.commit()?;
    Ok(())
}

pub fn get(vault: &Vault, id: &str) -> Result<Page> {
    let conn = vault.conn()?;
    let mut p = conn
        .query_row("SELECT id, title, icon, body, starred, created_at, updated_at FROM pages WHERE id = ?1", [id], |r| {
            Ok(Page { id: r.get(0)?, title: r.get(1)?, icon: r.get(2)?, body: r.get(3)?, tags: vec![], starred: r.get(4)?, created_at: r.get(5)?, updated_at: r.get(6)? })
        })
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("page {id}")))?;
    p.tags = page_tags(&conn, id)?;
    Ok(p)
}

fn summaries(conn: &Connection, sql: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<PageSummary>> {
    let mut st = conn.prepare(sql)?;
    let rows: Vec<(String, String, String, bool, String, String)> =
        st.query_map(args, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<std::result::Result<_, _>>()?;
    rows.into_iter()
        .map(|(id, title, icon, starred, body, updated_at)| {
            let tags = page_tags(conn, &id)?;
            Ok(PageSummary { excerpt: plain_text(&body).chars().take(160).collect(), id, title, icon, tags, starred, updated_at })
        })
        .collect()
}

const PAGE_COLS: &str = "p.id, p.title, p.icon, p.starred, p.body, p.updated_at";

/// Pages, newest first; optionally only those with a tag.
pub fn list(vault: &Vault, tag: Option<&str>) -> Result<Vec<PageSummary>> {
    let conn = vault.conn()?;
    match tag {
        Some(t) => summaries(&conn, &format!("SELECT {PAGE_COLS} FROM pages p JOIN page_tags pt ON pt.page_id = p.id WHERE pt.tag = ?1 ORDER BY p.updated_at DESC"), &[&t]),
        None => summaries(&conn, &format!("SELECT {PAGE_COLS} FROM pages p ORDER BY p.updated_at DESC"), &[]),
    }
}

pub fn search(vault: &Vault, q: &str, limit: usize) -> Result<Vec<PageSummary>> {
    let words = crate::search::words(q);
    if words.is_empty() {
        return Ok(vec![]);
    }
    let m = words.iter().map(|w| format!("\"{}\"*", w.replace('"', ""))).collect::<Vec<_>>().join(" OR ");
    let conn = vault.conn()?;
    let ids: Vec<String> = {
        let mut st = conn.prepare("SELECT id FROM pages_fts WHERE pages_fts MATCH ?1 ORDER BY bm25(pages_fts, 0, 8, 6, 1) LIMIT ?2")?;
        st.query_map(params![m, limit as i64], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?
    };
    let mut out = Vec::new();
    for id in ids {
        out.extend(summaries(&conn, &format!("SELECT {PAGE_COLS} FROM pages p WHERE p.id = ?1"), &[&id])?);
    }
    Ok(out)
}

/// Things that belong with an item: linked both ways, shared tags, same holder.
#[derive(Clone, Debug, Serialize)]
pub struct Related {
    /// Pages that link to this item.
    pub backlinks: Vec<PageSummary>,
    /// Items this page links to (empty for documents).
    pub links_docs: Vec<DocSummary>,
    pub links_pages: Vec<PageSummary>,
    /// Other documents with shared tags or the same holder, best first, with why.
    pub docs: Vec<(DocSummary, String)>,
    pub pages: Vec<(PageSummary, String)>,
}

pub fn related(vault: &Vault, kind: &str, id: &str) -> Result<Related> {
    let (tags, holder): (Vec<String>, Option<String>) = match kind {
        "file" => {
            let d = crate::docs::get(vault, id)?;
            (d.doc.tags, d.doc.holder)
        }
        "page" => (get(vault, id)?.tags, None),
        _ => return Err(Error::Invalid(format!("unknown kind {kind}"))),
    };
    let conn = vault.conn()?;
    let backlinks = summaries(&conn, &format!("SELECT {PAGE_COLS} FROM pages p JOIN links l ON l.src_page = p.id WHERE l.dst_kind = ?1 AND l.dst_id = ?2 ORDER BY p.updated_at DESC"), &[&kind, &id])?;
    let (mut links_docs, mut links_pages) = (Vec::new(), Vec::new());
    if kind == "page" {
        let targets: Vec<(String, String)> = {
            let mut st = conn.prepare("SELECT dst_kind, dst_id FROM links WHERE src_page = ?1")?;
            st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?
        };
        let file_ids: Vec<String> = targets.iter().filter(|(k, _)| k == "file").map(|(_, i)| i.clone()).collect();
        if !file_ids.is_empty() {
            links_docs = crate::docs::list_with(&conn, &crate::model::DocFilter { only: Some(file_ids), ..Default::default() })?;
        }
        for (_, pid) in targets.iter().filter(|(k, _)| k == "page") {
            links_pages.extend(summaries(&conn, &format!("SELECT {PAGE_COLS} FROM pages p WHERE p.id = ?1"), &[pid])?);
        }
    }

    // Score other documents: 2 per shared tag, 3 for the same holder.
    let mut score: HashMap<String, (i32, Vec<String>)> = HashMap::new();
    for t in &tags {
        let mut st = conn.prepare_cached("SELECT doc_id FROM doc_tags WHERE tag = ?1")?;
        for d in st.query_map([t], |r| r.get::<_, String>(0))? {
            let d = d?;
            if kind == "file" && d == id {
                continue;
            }
            let e = score.entry(d).or_default();
            e.0 += 2;
            e.1.push(format!("#{t}"));
        }
    }
    // A page has no holder of its own: it takes the holders of the documents it links.
    let mut holders: Vec<String> = holder.into_iter().collect();
    for d in &links_docs {
        if let Some(h) = &d.holder
            && !holders.iter().any(|x| x.eq_ignore_ascii_case(h))
        {
            holders.push(h.clone());
        }
    }
    for h in holders.iter().filter(|h| h.len() > 2) {
        let mut st = conn.prepare_cached("SELECT id FROM documents WHERE holder = ?1 COLLATE NOCASE AND id <> ?2")?;
        for d in st.query_map(params![h, id], |r| r.get::<_, String>(0))? {
            let d = d?;
            if links_docs.iter().any(|l| l.id == d) {
                continue;
            }
            let e = score.entry(d).or_default();
            e.0 += 3;
            e.1.push("same holder".into());
        }
    }
    let mut ranked: Vec<(String, (i32, Vec<String>))> = score.into_iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(12);
    let why: HashMap<String, String> = ranked.iter().map(|(id, (_, w))| (id.clone(), w.join(", "))).collect();
    let docs = if ranked.is_empty() {
        vec![]
    } else {
        crate::docs::list_with(&conn, &crate::model::DocFilter { only: Some(ranked.iter().map(|(i, _)| i.clone()).collect()), ..Default::default() })?
            .into_iter()
            .map(|d| {
                let w = why.get(&d.id).cloned().unwrap_or_default();
                (d, w)
            })
            .collect()
    };

    let mut pscore: HashMap<String, (i32, Vec<String>)> = HashMap::new();
    for t in &tags {
        let mut st = conn.prepare_cached("SELECT page_id FROM page_tags WHERE tag = ?1")?;
        for p in st.query_map([t], |r| r.get::<_, String>(0))? {
            let p = p?;
            if kind == "page" && p == id {
                continue;
            }
            let e = pscore.entry(p).or_default();
            e.0 += 2;
            e.1.push(format!("#{t}"));
        }
    }
    let mut pr: Vec<(String, (i32, Vec<String>))> = pscore.into_iter().collect();
    pr.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
    let mut pages = Vec::new();
    for (pid, (_, w)) in pr.into_iter().take(8) {
        if let Some(p) = summaries(&conn, &format!("SELECT {PAGE_COLS} FROM pages p WHERE p.id = ?1"), &[&pid])?.pop() {
            pages.push((p, w.join(", ")));
        }
    }
    Ok(Related { backlinks, links_docs, links_pages, docs, pages })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};

    #[test]
    fn links_parse() {
        let l = parse_links("see [[file:abc|My passport]] and [[page:p1]] and [[file:abc]] [[bad]] [[file: ]]");
        assert_eq!(l, vec![Link { kind: "file".into(), id: "abc".into() }, Link { kind: "page".into(), id: "p1".into() }]);
        assert_eq!(plain_text("# Visa\n- bring [[file:abc|My passport]]\n- [x] done"), "Visa bring My passport done");
    }

    #[test]
    fn pages_tags_links_related_and_search() {
        let (_d, v) = crate::vault::test_vault();
        let pass = crate::docs::insert_for_test(&v, "Passport of Jane", "passport");
        let w2 = crate::docs::insert_for_test(&v, "W-2 Acme", "tax_form");
        apply(&v, &Actor::User, Change::SetTags { id: pass.clone(), tags: vec!["travel".into(), "identity".into()] }).unwrap();
        apply(&v, &Actor::User, Change::SetTags { id: w2.clone(), tags: vec!["tax".into()] }).unwrap();
        let body = format!("# Japan trip\nBring [[file:{pass}|passport]]. Visa form due Friday.");
        let out = apply(&v, &Actor::User, Change::SavePage { page: PageInput { title: "Japan trip".into(), body, tags: vec!["#Travel".into()], ..Default::default() } }).unwrap();
        let pid = out["id"].as_str().unwrap().to_string();

        let r = related(&v, "file", &pass).unwrap();
        assert_eq!(r.backlinks.len(), 1);
        assert_eq!(r.pages.len(), 1, "shares #travel");
        let r = related(&v, "page", &pid).unwrap();
        assert_eq!(r.links_docs[0].id, pass);
        assert!(r.docs.iter().any(|(d, why)| d.id == pass && why.contains("#travel")));
        assert!(!r.docs.iter().any(|(d, _)| d.id == w2));
        // The holder of a linked document brings in that person's other documents.
        for id in [&pass, &w2] {
            let patch = crate::model::DocPatch { holder: Some("Jane Sample".into()), ..Default::default() };
            apply(&v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch }).unwrap();
        }
        let r = related(&v, "page", &pid).unwrap();
        assert!(r.docs.iter().any(|(d, why)| d.id == w2 && why.contains("same holder")));

        assert_eq!(search(&v, "visa friday", 10).unwrap()[0].id, pid);
        assert_eq!(list(&v, Some("travel")).unwrap().len(), 1);
        apply(&v, &Actor::User, Change::DeletePage { id: pid.clone() }).unwrap();
        assert!(get(&v, &pid).is_err());
        assert!(related(&v, "file", &pass).unwrap().backlinks.is_empty());
    }
}
