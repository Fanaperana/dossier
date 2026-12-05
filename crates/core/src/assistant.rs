//! The local assistant: answers questions about the vault with tools ("Ask Dossier"),
//! writes page text, fills PDF forms from vault facts, and suggests what to do with a paste.
//! Everything runs on the local text model through Ollama.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::ai::Ai;
use crate::error::{Error, Result};
use crate::model::{DocFilter, DocSummary};
use crate::vault::Vault;

const MAX_STEPS: usize = 6;

#[derive(Clone, Debug, Serialize)]
pub struct Answer {
    pub answer: String,
    /// Documents and pages the assistant looked at or named, most relevant first.
    pub docs: Vec<DocSummary>,
    pub pages: Vec<crate::pages::PageSummary>,
    pub steps: Vec<String>,
}

fn brief(d: &DocSummary, country: bool) -> Value {
    let mut v = json!({ "id": d.id, "title": d.title, "type": d.doc_type, "holder": d.holder, "issue_date": d.issue_date, "expiry_date": d.expiry_date, "status": d.status, "tags": d.tags });
    if country {
        v["country"] = json!(d.country);
    }
    v
}

fn tools() -> Value {
    let f = |name: &str, desc: &str, props: Value, req: &[&str]| json!({ "type": "function", "function": { "name": name, "description": desc, "parameters": { "type": "object", "properties": props, "required": req } } });
    json!([
        f("search_documents", "Search the user's document vault. Words, names, numbers, or needs like 'proof of address'. Returns up to 12 documents with their facts.", json!({ "query": { "type": "string" } }), &["query"]),
        f("list_documents", "List documents filtered by type id (passport, national_id, drivers_license, tax_form, bank_statement, utility_bill, ...), country code, tag or status (valid, expiring, expired, no_expiry).", json!({ "doc_type": { "type": "string" }, "country": { "type": "string" }, "tag": { "type": "string" }, "status": { "type": "string" } }), &[]),
        f("get_document", "All facts of one document, including summary, extra fields and the first part of its text.", json!({ "id": { "type": "string" } }), &["id"]),
        f("search_pages", "Search the user's notes (pages).", json!({ "query": { "type": "string" } }), &["query"]),
        f("check_pack", "Check a checklist: visa, rental, kyc, us-tax, th-visa-ext, license-renewal. Says what is ready and missing.", json!({ "pack_id": { "type": "string" } }), &["pack_id"]),
    ])
}

/// Answer a question with a short tool loop. The model may only see the vault through tools.
pub fn ask(vault: &Vault, ai: &Ai, question: &str) -> Result<Answer> {
    let system = format!(
        "You are Dossier, the assistant inside the user's private document vault. Today is {}. \
Use the tools to find documents; never invent documents, numbers or dates. \
When you name a document, give its title. Answer in the user's language, short and practical, as Markdown. \
If something is missing or expired, say so and what to do.",
        crate::today()
    );
    let mut messages = vec![json!({ "role": "system", "content": system }), json!({ "role": "user", "content": question })];
    let (mut seen_docs, mut seen_pages, mut steps): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let tools = tools();
    for _ in 0..MAX_STEPS {
        let msg = ai.chat(&messages, Some(&tools), None, 900)?;
        let calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        messages.push(msg.clone());
        if calls.is_empty() {
            let answer = msg["content"].as_str().unwrap_or_default().trim().to_string();
            return finish(vault, answer, seen_docs, seen_pages, steps);
        }
        for c in calls {
            let name = c["function"]["name"].as_str().unwrap_or_default().to_string();
            let args = c["function"]["arguments"].clone();
            let args = if let Some(s) = args.as_str() { serde_json::from_str(s).unwrap_or(json!({})) } else { args };
            steps.push(format!("{name} {}", args.as_object().map(|o| o.values().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default()));
            let result = run_tool(vault, &name, &args, &mut seen_docs, &mut seen_pages).unwrap_or_else(|e| json!({ "error": e.to_string() }));
            messages.push(json!({ "role": "tool", "tool_name": name, "content": result.to_string() }));
        }
    }
    finish(vault, "I could not finish in a few steps. Try a more specific question.".into(), seen_docs, seen_pages, steps)
}

fn finish(vault: &Vault, answer: String, docs: Vec<String>, pages: Vec<String>, steps: Vec<String>) -> Result<Answer> {
    // Documents the answer names come first.
    let mut all = crate::docs::list(vault, &DocFilter { only: Some(docs), ..Default::default() })?;
    let lower = answer.to_lowercase();
    all.sort_by_key(|d| !lower.contains(&d.title.to_lowercase()));
    let mut ps = Vec::new();
    for id in pages {
        if let Ok(p) = crate::pages::get(vault, &id) {
            ps.push(crate::pages::PageSummary { id: p.id, title: p.title, icon: p.icon, tags: p.tags, starred: p.starred, excerpt: String::new(), updated_at: p.updated_at });
        }
    }
    Ok(Answer { answer, docs: all.into_iter().take(8).collect(), pages: ps, steps })
}

fn remember(list: &mut Vec<String>, id: &str) {
    if !list.iter().any(|x| x == id) {
        list.push(id.to_string());
    }
}

fn run_tool(vault: &Vault, name: &str, a: &Value, docs: &mut Vec<String>, pages: &mut Vec<String>) -> Result<Value> {
    let s = |k: &str| a.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()).map(String::from);
    match name {
        "search_documents" => {
            let q = s("query").unwrap_or_default();
            let ids = crate::search::search(vault, &q, None)?;
            let found = crate::docs::list(vault, &DocFilter { only: Some(ids), ..Default::default() })?;
            let out: Vec<Value> = found.iter().take(12).map(|d| brief(d, true)).collect();
            found.iter().take(5).for_each(|d| remember(docs, &d.id));
            Ok(json!(out))
        }
        "list_documents" => {
            let status = s("status").and_then(|v| serde_json::from_value(json!(v)).ok());
            let f = DocFilter { doc_type: s("doc_type").map(|t| crate::doctypes::normalize(&t).to_string()), country: s("country").and_then(|c| crate::docs::clean_country(Some(&c))), tag: s("tag"), status, ..Default::default() };
            let found = crate::docs::list(vault, &f)?;
            found.iter().take(5).for_each(|d| remember(docs, &d.id));
            Ok(json!(found.iter().take(20).map(|d| brief(d, true)).collect::<Vec<_>>()))
        }
        "get_document" => {
            let d = crate::docs::get(vault, &s("id").unwrap_or_default())?;
            remember(docs, &d.doc.id);
            let mut v = brief(&d.doc, true);
            v["number"] = json!(d.doc.doc_number);
            v["issuer"] = json!(d.doc.issuer);
            v["summary"] = json!(d.summary);
            v["fields"] = json!(d.fields);
            v["notes"] = json!(d.notes);
            v["text_start"] = json!(d.text.chars().take(1200).collect::<String>());
            Ok(v)
        }
        "search_pages" => {
            let found = crate::pages::search(vault, &s("query").unwrap_or_default(), 6)?;
            found.iter().for_each(|p| remember(pages, &p.id));
            Ok(json!(found.iter().map(|p| json!({ "id": p.id, "title": p.title, "tags": p.tags, "excerpt": p.excerpt })).collect::<Vec<_>>()))
        }
        "check_pack" => {
            let c = crate::packs::check(vault, &s("pack_id").unwrap_or_default(), None)?;
            for i in &c.items {
                if let Some(d) = &i.chosen {
                    remember(docs, &d.id);
                }
            }
            Ok(json!({ "pack": c.pack.name, "ready": c.ready, "items": c.items.iter().map(|i| json!({ "item": i.item.label, "optional": i.item.optional, "state": i.state, "problem": i.problem, "document": i.chosen.as_ref().map(|d| d.title.clone()) })).collect::<Vec<_>>() }))
        }
        _ => Err(Error::Invalid(format!("unknown tool {name}"))),
    }
}

/// The facts of some documents as compact text, for writing and form filling.
pub fn facts_of(vault: &Vault, ids: &[String]) -> Result<String> {
    let mut out = String::new();
    for id in ids {
        let d = crate::docs::get(vault, id)?;
        out.push_str(&format!(
            "- {} ({}){}{}{}{}{}{}\n",
            d.doc.title,
            crate::doctypes::get(&d.doc.doc_type).map(|t| t.label).unwrap_or("Document"),
            d.doc.holder.as_ref().map(|h| format!("; holder: {h}")).unwrap_or_default(),
            d.doc.doc_number.as_ref().map(|n| format!("; number: {n}")).unwrap_or_default(),
            d.doc.country.as_ref().map(|c| format!("; country: {c}")).unwrap_or_default(),
            d.doc.issue_date.as_ref().map(|c| format!("; issued: {c}")).unwrap_or_default(),
            d.doc.expiry_date.as_ref().map(|c| format!("; expires: {c}")).unwrap_or_default(),
            d.fields.iter().map(|(k, v)| format!("; {k}: {v}")).collect::<String>(),
        ));
    }
    Ok(out)
}

/// Write Markdown for a page. `context` holds the current page text and linked document facts.
pub fn write(ai: &Ai, instruction: &str, context: &str) -> Result<String> {
    let messages = [
        json!({ "role": "system", "content": "You write notes inside a personal document vault. Output Markdown only: headings, short paragraphs, lists and checklists (- [ ] item). No preamble, no closing remarks. Use only facts from the context; write [missing] for anything unknown." }),
        json!({ "role": "user", "content": format!("Context:\n{context}\n\nTask: {instruction}") }),
    ];
    let msg = ai.chat(&messages, None, None, 1500)?;
    Ok(msg["content"].as_str().unwrap_or_default().trim().to_string())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    /// text, checkbox, dropdown, radio
    pub kind: String,
    #[serde(default)]
    pub options: Vec<String>,
}

/// Map PDF form fields to values from the facts. Unknown fields are left out.
pub fn fill_form(ai: &Ai, fields: &[FormField], facts: &str) -> Result<BTreeMap<String, String>> {
    let list: Vec<Value> = fields.iter().take(150).map(|f| json!({ "name": f.name, "kind": f.kind, "options": f.options })).collect();
    let schema = json!({ "type": "object", "properties": { "values": { "type": "array", "items": { "type": "object", "properties": { "field": { "type": "string" }, "value": { "type": "string" } }, "required": ["field", "value"] } } }, "required": ["values"] });
    let messages = [
        json!({ "role": "system", "content": format!("You fill in a PDF form for the user from facts in their document vault. Today is {}. Rules: only use the facts; skip fields you cannot fill; dates in the format the field name suggests (else MM/DD/YYYY for US forms, DD/MM/YYYY otherwise); for checkboxes answer \"true\" or \"false\"; for dropdowns and radios pick one of the options exactly.", crate::today()) }),
        json!({ "role": "user", "content": format!("Facts:\n{facts}\n\nForm fields (JSON):\n{}", serde_json::to_string(&list)?) }),
    ];
    let msg = ai.chat(&messages, None, Some(&schema), 2000)?;
    let content = msg["content"].as_str().unwrap_or_default();
    let v: Value = serde_json::from_str(content).map_err(|e| Error::Ai(format!("the form answer is not valid: {e}")))?;
    let names: std::collections::HashSet<&str> = fields.iter().map(|f| f.name.as_str()).collect();
    let mut out = BTreeMap::new();
    for item in v["values"].as_array().into_iter().flatten() {
        let (Some(f), Some(val)) = (item["field"].as_str(), item["value"].as_str()) else { continue };
        if names.contains(f) && !val.trim().is_empty() && !val.contains("[missing]") {
            out.insert(f.to_string(), val.trim().to_string());
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ClipIdea {
    /// `note` (keep as a page), `document` (file it in the vault), `snippet` (append to a page).
    pub kind: String,
    pub title: String,
    pub tags: Vec<String>,
    pub summary: String,
}

/// Suggest where pasted text belongs. Without AI this falls back to simple rules.
pub fn clip_idea(ai: Option<&Ai>, text: &str) -> ClipIdea {
    let first: String = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("Pasted note").trim().chars().take(70).collect();
    let fallback = ClipIdea { kind: if text.len() > 280 { "note".into() } else { "snippet".into() }, title: first.clone(), tags: vec![], summary: String::new() };
    let Some(ai) = ai else { return fallback };
    let schema = json!({ "type": "object", "properties": { "kind": { "type": "string", "enum": ["note", "document", "snippet"] }, "title": { "type": "string" }, "tags": { "type": "array", "items": { "type": "string" } }, "summary": { "type": "string" } }, "required": ["kind", "title", "tags", "summary"] });
    let messages = [
        json!({ "role": "system", "content": "The user pasted text into their personal document vault. Decide: 'document' if it is the text of an official or admin document (ID data, a bill, a letter from an office, tax data), 'note' if it is longer text worth keeping as a note, 'snippet' if it is a short piece (a number, an address, a link). Give a short title, 1-4 lowercase tags and one plain sentence." }),
        json!({ "role": "user", "content": text.chars().take(4000).collect::<String>() }),
    ];
    match ai.chat(&messages, None, Some(&schema), 300).ok().and_then(|m| serde_json::from_str::<ClipIdea>(m["content"].as_str().unwrap_or_default()).ok()) {
        Some(mut idea) => {
            idea.tags = idea.tags.iter().map(|t| crate::docs::normalize_tag(t)).filter(|t| !t.is_empty()).take(4).collect();
            if idea.title.trim().is_empty() {
                idea.title = first;
            }
            idea
        }
        None => fallback,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clip_fallback_without_ai() {
        let i = super::clip_idea(None, "\n  A12345678\n");
        assert_eq!(i.kind, "snippet");
        assert_eq!(i.title, "A12345678");
    }
}
