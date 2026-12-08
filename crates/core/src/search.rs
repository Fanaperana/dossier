//! Search: keywords (FTS5, bm25), meaning (embeddings, cosine) and intent ("proof of address"
//! means any type that proves an address, newest first). Ranks are merged with reciprocal rank fusion.

use std::collections::HashMap;

use crate::ai::Ai;
use crate::error::Result;
use crate::vault::Vault;

const STOP: &[&str] = &["a", "an", "the", "of", "my", "for", "to", "and", "or", "in", "on", "with", "me", "find", "show", "where", "is", "doc", "document", "documents", "file"];
const RRF_K: f64 = 60.0;

pub fn encode_vec(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn decode_vec(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 { 0.0 } else { dot / (na.sqrt() * nb.sqrt()) }
}

pub fn words(q: &str) -> Vec<String> {
    q.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'')
        .map(|w| w.trim_matches(|c| c == '-' || c == '\'').to_lowercase())
        .filter(|w| !w.is_empty() && !STOP.contains(&w.as_str()))
        .collect()
}

/// FTS5 MATCH expression: each word as a quoted prefix term, OR-ed; bm25 does the ranking.
fn fts_query(q: &str) -> Option<String> {
    let w = words(q);
    if w.is_empty() {
        return None;
    }
    Some(w.iter().map(|w| format!("\"{}\"*", w.replace('"', ""))).collect::<Vec<_>>().join(" OR "))
}

pub fn keyword(vault: &Vault, q: &str, limit: usize) -> Result<Vec<String>> {
    let Some(m) = fts_query(q) else { return Ok(vec![]) };
    let conn = vault.conn()?;
    // Column weights: title 8, holder 5, number 6, tags 6, body 1.
    let mut st = conn.prepare("SELECT id FROM documents_fts WHERE documents_fts MATCH ?1 ORDER BY bm25(documents_fts, 0, 8, 5, 6, 6, 1) LIMIT ?2")?;
    let rows = st.query_map(rusqlite::params![m, limit as i64], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Documents by cosine similarity to `qv`: at least `floor`, and within `band` of the best
/// (vectors of short documents are all fairly close). The cut-offs belong to the embedding
/// model (`Ai::semantic_cut`).
pub fn semantic(vault: &Vault, qv: &[f32], limit: usize, (floor, band): (f32, f32)) -> Result<Vec<String>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT id, embedding FROM documents WHERE embedding IS NOT NULL")?;
    let mut scored: Vec<(String, f32)> = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))?
        .filter_map(|r| r.ok())
        .map(|(id, b)| {
            let s = cosine(qv, &decode_vec(&b));
            (id, s)
        })
        .filter(|(_, s)| *s > floor)
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let best = scored.first().map(|(_, s)| *s).unwrap_or(0.0);
    Ok(scored.into_iter().take_while(|(_, s)| *s >= best - band).take(limit).map(|(id, _)| id).collect())
}

/// "proof of address", "address proof", "proof of income" -> types that prove it, newest first.
pub fn intent(vault: &Vault, q: &str) -> Result<Vec<String>> {
    let l = q.to_lowercase();
    let what = ["identity", "address", "income", "status", "education", "ownership", "nationality"]
        .into_iter()
        .find(|w| l.contains(&format!("proof of {w}")) || l.contains(&format!("{w} proof")) || l.contains(&format!("proof of my {w}")));
    let Some(what) = what.or_else(|| (l.contains("proof of id") || l.contains("photo id")).then_some("identity")) else { return Ok(vec![]) };
    let types = crate::doctypes::proving(what);
    let conn = vault.conn()?;
    let marks = types.iter().enumerate().map(|(i, _)| format!("?{}", i + 1)).collect::<Vec<_>>().join(",");
    let today = crate::today().to_string();
    // Valid first (not expired), then the newest by issue date, then by when it was added.
    let sql = format!(
        "SELECT id FROM documents WHERE doc_type IN ({marks}) ORDER BY (expiry_date IS NOT NULL AND expiry_date < '{today}'), COALESCE(issue_date, substr(added_at, 1, 10)) DESC"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(rusqlite::params_from_iter(types.iter()), |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Documents with a tag named in the query (`#tag`, or a word equal to an existing tag).
pub fn tag_hits(vault: &Vault, q: &str) -> Result<Vec<String>> {
    let conn = vault.conn()?;
    let mut out = Vec::new();
    for raw in q.split_whitespace() {
        let explicit = raw.starts_with('#');
        let t = crate::docs::normalize_tag(raw);
        if t.is_empty() || (!explicit && t.len() < 3) {
            continue;
        }
        let mut st = conn.prepare_cached("SELECT d.id FROM doc_tags dt JOIN documents d ON d.id = dt.doc_id WHERE dt.tag = ?1 ORDER BY d.added_at DESC")?;
        for id in st.query_map([&t], |r| r.get::<_, String>(0))? {
            let id = id?;
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    Ok(out)
}

/// Hybrid search. `ai` is optional: without it, keyword and intent search still work.
pub fn search(vault: &Vault, q: &str, ai: Option<&Ai>) -> Result<Vec<String>> {
    let mut lists = vec![(intent(vault, q)?, 1.5), (keyword(vault, q, 200)?, 1.0)];
    // "#travel" or a word that is exactly a tag: everything with that tag ranks high.
    let tagged = tag_hits(vault, q)?;
    if !tagged.is_empty() {
        lists.insert(0, (tagged, 2.0));
    }
    // A stopped Ollama (or a missing built-in embedding model) answers "no" at once: search
    // then uses keywords only.
    if let Some(ai) = ai.filter(|a| a.reachable()) {
        let has_vectors: i64 = vault.conn()?.query_row("SELECT count(*) FROM documents WHERE embedding IS NOT NULL", [], |r| r.get(0))?;
        if has_vectors > 0
            && let Ok(qv) = ai.embed(q, true)
        {
            lists.push((semantic(vault, &qv, 50, ai.semantic_cut())?, 0.8));
        }
    }
    let mut score: HashMap<String, f64> = HashMap::new();
    for (list, weight) in &lists {
        for (rank, id) in list.iter().enumerate() {
            *score.entry(id.clone()).or_default() += weight / (RRF_K + rank as f64 + 1.0);
        }
    }
    let mut ranked: Vec<(String, f64)> = score.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(ranked.into_iter().map(|(id, _)| id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};
    use crate::model::DocPatch;

    #[test]
    fn keyword_and_intent() {
        let (_d, v) = crate::vault::test_vault();
        let old = crate::docs::insert_for_test(&v, "Electric company statement for March", "utility_bill");
        let new = crate::docs::insert_for_test(&v, "Water company statement for May", "utility_bill");
        let pass = crate::docs::insert_for_test(&v, "Passport of Jane", "passport");
        apply(&v, &Actor::User, Change::UpdateDoc { id: old.clone(), patch: DocPatch { issue_date: Some("2024-03-01".into()), ..Default::default() } }).unwrap();
        apply(&v, &Actor::User, Change::UpdateDoc { id: new.clone(), patch: DocPatch { issue_date: Some("2024-05-01".into()), ..Default::default() } }).unwrap();
        let r = search(&v, "proof of address", None).unwrap();
        assert_eq!(r[0], new);
        assert!(!r.contains(&pass));
        assert_eq!(search(&v, "jane", None).unwrap(), vec![pass]);
        assert_eq!(keyword(&v, "elec", 10).unwrap(), vec![old.clone()]);
        apply(&v, &Actor::User, Change::SetTags { id: old.clone(), tags: vec!["japan-trip".into()] }).unwrap();
        assert_eq!(search(&v, "#japan-trip", None).unwrap()[0], old);
    }

    #[test]
    fn a_stopped_ollama_does_not_slow_search() {
        let (_d, v) = crate::vault::test_vault();
        let pass = crate::docs::insert_for_test(&v, "Passport of Jane", "passport");
        crate::docs::set_embedding(&v, &pass, &[0.1, 0.2]).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let ai = Ai::new(crate::ai::AiConfig { url: format!("http://127.0.0.1:{port}"), backend: Some("ollama".into()), ..Default::default() }).unwrap();
        assert_eq!(search(&v, "passport", Some(&ai)).unwrap(), vec![pass.clone()]);
        let t = std::time::Instant::now();
        for _ in 0..5 {
            assert_eq!(search(&v, "passport", Some(&ai)).unwrap(), vec![pass.clone()]);
        }
        assert!(t.elapsed() < std::time::Duration::from_millis(500), "5 searches took {:?}", t.elapsed());
    }

    #[test]
    fn vectors_round_trip() {
        let v = vec![0.5f32, -1.0, 2.25];
        assert_eq!(decode_vec(&encode_vec(&v)), v);
        assert!((cosine(&v, &v) - 1.0).abs() < 1e-6);
    }
}
