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
    let mut v = json!({ "ref": d.id, "title": d.title, "type": d.doc_type, "holder": d.holder, "number": d.doc_number, "issue_date": d.issue_date, "expiry_date": d.expiry_date, "status": d.status, "tags": d.tags });
    if country {
        v["country"] = json!(d.country);
    }
    v
}

fn tools() -> Value {
    let f = |name: &str, desc: &str, props: Value, req: &[&str]| json!({ "type": "function", "function": { "name": name, "description": desc, "parameters": { "type": "object", "properties": props, "required": req } } });
    json!([
        f("search_documents", "Search the user's document vault. Words, names, numbers, or needs like 'proof of address'. Returns up to 12 documents with their facts.", json!({ "query": { "type": "string" } }), &["query"]),
        f("list_documents", "List documents. Use only the filters the user asked for. doc_type is a type id; status is one of valid, expiring (within 90 days), expired, no_expiry. With no filter it lists everything.", json!({ "doc_type": { "type": "string" }, "status": { "type": "string" }, "tag": { "type": "string" } }), &[]),
        f("list_expiring", "Which documents (of any type) are expired or expire within N days, soonest first. Only for questions about several documents; for one named document (my passport, my licence) use search_documents.", json!({ "days": { "type": "integer" } }), &[]),
        f("get_document", "All facts of one document (by its ref), including summary, extra fields and the first part of its text.", json!({ "ref": { "type": "string" } }), &["ref"]),
        f("search_pages", "Search the user's notes (pages).", json!({ "query": { "type": "string" } }), &["query"]),
        f("check_pack", "Check a checklist: visa, rental, kyc, us-tax, th-visa-ext, license-renewal. Says what is ready and missing.", json!({ "pack_id": { "type": "string" } }), &["pack_id"]),
    ])
}

/// Answer a question with a short tool loop. The model may only see the vault through tools.
pub fn ask(vault: &Vault, ai: &Ai, question: &str) -> Result<Answer> {
    let system = format!(
        "You are Dossier, the assistant inside the user's private document vault. Today is {}. \
Use the tools to find documents; never invent documents, numbers or dates. \
Prefer search_documents with a few plain words (for example passport, or proof of address); use get_document for details. \
Type ids: {}. Each result has a \"ref\" (internal, never show it) and a \"number\" (the number printed on the document). \
When you name a document, give its title. Answer in the user's language, short and practical, as Markdown. \
If something is missing or expired, say so and what to do.",
        crate::today(),
        crate::doctypes::DOC_TYPES.iter().map(|t| t.id).collect::<Vec<_>>().join(", ")
    );
    let mut messages = vec![json!({ "role": "system", "content": system }), json!({ "role": "user", "content": question })];
    let (mut seen_docs, mut seen_pages, mut steps): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let tools = tools();
    let mut nudged = false;
    for _ in 0..MAX_STEPS {
        let msg = ai.chat(&messages, Some(&tools), None, 900)?;
        let calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        messages.push(msg.clone());
        if calls.is_empty() {
            let answer = msg["content"].as_str().unwrap_or_default().trim().to_string();
            // The small model sometimes stops with nothing: ask once more, pointing at the tools.
            if answer.is_empty() && !nudged {
                nudged = true;
                messages.push(json!({ "role": "user", "content": "Use the tools (list_documents or search_documents) and then answer my question." }));
                continue;
            }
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

/// The line added under an answer whose dates or numbers are not in the documents it read.
pub const CHECK_LINE: &str = "Check this in the document";

/// Dates and numbers in an answer that none of the documents it read hold (in their stored
/// facts or their text). An 8B model can misread a question or mix up two documents; this
/// catches the values it could not have read. Years alone and small counts ("45 days") are
/// not checked.
pub fn unsupported_values(vault: &Vault, answer: &str, docs: &[String]) -> Result<Vec<String>> {
    if docs.is_empty() {
        return Ok(vec![]);
    }
    let mut known = format!("{}\n", crate::today());
    for id in docs {
        let Ok(d) = crate::docs::get(vault, id) else { continue };
        let s = &d.doc;
        for v in [Some(&s.title), s.holder.as_ref(), s.doc_number.as_ref(), s.issuer.as_ref(), s.issue_date.as_ref(), s.expiry_date.as_ref()].into_iter().flatten() {
            known.push_str(v);
            known.push('\n');
        }
        for (k, v) in &d.fields {
            known.push_str(&format!("{k}: {v}\n"));
        }
        known.push_str(&d.summary);
        known.push('\n');
        known.push_str(&d.notes);
        known.push('\n');
        known.push_str(&d.text);
        known.push('\n');
    }
    let ev = crate::ai::ground::Evidence::of(&known);
    let answer = crate::ai::ground::normalize_digits(answer);
    let mut out = Vec::new();
    let (dates, _) = crate::ai::ground::dates_in(&answer);
    let mut dates: Vec<_> = dates.into_iter().filter(|d| !ev.supports_date(*d)).collect();
    dates.sort();
    out.extend(dates.iter().map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}")));
    let date_digits: Vec<String> = dates_digits(&answer);
    for (n, _) in crate::ai::ground::number_groups(&answer) {
        if n.len() >= 5 && !date_digits.contains(&n) && !ev.has_number(&n) && !out.contains(&n) {
            out.push(n);
        }
    }
    // Document numbers with letters (A12345678, D1234567).
    for w in answer.split(|c: char| !c.is_alphanumeric()) {
        let digits = w.chars().filter(char::is_ascii_digit).count();
        if w.len() >= 6 && digits >= 4 && digits < w.len() && !ev.supports_doc_number(w) && !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
    }
    Ok(out)
}

/// Digit groups that are printed dates in a text (`2031-03-14` gives "20310314" when written
/// as 2031.03.14), so a date is not reported twice as a number.
fn dates_digits(text: &str) -> Vec<String> {
    crate::ai::ground::number_groups(text).into_iter().filter(|(_, parts)| parts.len() == 3).map(|(n, _)| n).collect()
}

/// Add the check line to an answer when it states values the documents do not hold.
fn checked(vault: &Vault, answer: String, docs: &[String]) -> String {
    match unsupported_values(vault, &answer, docs) {
        Ok(bad) if !bad.is_empty() => {
            let list = bad.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            format!("{answer}\n\n> **{CHECK_LINE}:** {list} is not in the documents I read.")
        }
        _ => answer,
    }
}

fn finish(vault: &Vault, answer: String, docs: Vec<String>, pages: Vec<String>, steps: Vec<String>) -> Result<Answer> {
    let answer = checked(vault, answer, &docs);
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
            let mut found = crate::docs::list(vault, &DocFilter { only: Some(ids), ..Default::default() })?;
            if found.is_empty() {
                // Words that are on no document (for example "expire"): give everything instead.
                found = crate::docs::list(vault, &DocFilter::default())?;
            }
            let out: Vec<Value> = found.iter().take(12).map(|d| brief(d, true)).collect();
            found.iter().take(5).for_each(|d| remember(docs, &d.id));
            Ok(json!(out))
        }
        "list_documents" => {
            let status = s("status").and_then(|v| serde_json::from_value(json!(v)).ok());
            let doc_type = s("doc_type").map(|t| crate::doctypes::normalize(&t).to_string()).filter(|t| t != "other");
            let f = DocFilter { doc_type: doc_type.clone(), tag: s("tag"), status, ..Default::default() };
            let mut found = crate::docs::list(vault, &f)?;
            let mut note = None;
            // Small models over-filter. With no match, retry with the type alone, then everything.
            if found.is_empty() && (f.status.is_some() || f.tag.is_some()) && doc_type.is_some() {
                found = crate::docs::list(vault, &DocFilter { doc_type, ..Default::default() })?;
                note = Some("no exact match; these are all documents of that type");
            }
            if found.is_empty() {
                found = crate::docs::list(vault, &DocFilter::default())?;
                note = Some("no match for those filters; this is every document");
            }
            found.iter().take(5).for_each(|d| remember(docs, &d.id));
            Ok(json!({ "note": note, "documents": found.iter().take(25).map(|d| brief(d, true)).collect::<Vec<_>>() }))
        }
        "list_expiring" => {
            let days = a.get("days").and_then(Value::as_i64).unwrap_or(90).clamp(1, 3650);
            let today = crate::today();
            let mut found: Vec<DocSummary> = crate::docs::list(vault, &DocFilter::default())?
                .into_iter()
                .filter(|d| d.expiry_date.as_deref().and_then(crate::parse_date).is_some_and(|e| (e - today).whole_days() <= days))
                .collect();
            found.sort_by(|a, b| a.expiry_date.cmp(&b.expiry_date));
            found.iter().take(8).for_each(|d| remember(docs, &d.id));
            Ok(json!({ "today": today.to_string(), "within_days": days, "documents": found.iter().map(|d| brief(d, true)).collect::<Vec<_>>() }))
        }
        "get_document" => {
            let d = crate::docs::get(vault, &s("ref").or_else(|| s("id")).unwrap_or_default())?;
            remember(docs, &d.doc.id);
            let mut v = brief(&d.doc, true);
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
                for d in &i.chosen_all {
                    remember(docs, &d.id);
                }
            }
            Ok(json!({ "pack": c.pack.name, "ready": c.ready, "items": c.items.iter().map(|i| json!({ "item": i.item.label, "optional": i.item.optional, "state": i.state, "problem": i.problem, "documents": i.chosen_all.iter().map(|d| d.title.clone()).collect::<Vec<_>>() })).collect::<Vec<_>>() }))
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
/// `form_text` is the printed text of the form (labels, instructions such as the date format).
pub fn fill_form(ai: &Ai, fields: &[FormField], facts: &str, form_text: &str) -> Result<BTreeMap<String, String>> {
    let list: Vec<Value> = fields.iter().take(150).map(|f| json!({ "name": f.name, "kind": f.kind, "options": f.options })).collect();
    let schema = json!({ "type": "object", "properties": { "values": { "type": "array", "items": { "type": "object", "properties": { "field": { "type": "string" }, "value": { "type": "string" } }, "required": ["field", "value"] } } }, "required": ["values"] });
    let rules = "Rules: \
1. The form is for ONE person: the holder of the first document in the facts. Ignore facts about anyone else. \
2. Take each value from the right kind of document: a passport number only from a passport, an ID card number only from an ID card. \
3. Write dates in the format the form text asks for (for example DD/MM/YYYY). If it does not say: MM/DD/YYYY for US forms, else DD/MM/YYYY. \
4. Nationality and country as words (United States, Thailand), not codes. \
5. Skip fields the facts do not cover; never guess. Checkboxes: \"true\" or \"false\". Dropdowns and radios: one of the options exactly.";
    let form: String = form_text.chars().take(3000).collect();
    let messages = [
        json!({ "role": "system", "content": format!("You fill in a PDF form for the user from facts in their document vault. Today is {}. {rules}", crate::today()) }),
        json!({ "role": "user", "content": format!("Form text (labels and instructions):\n{form}\n\nFacts (first document = the person this form is for):\n{facts}\n\nForm fields (JSON):\n{}", serde_json::to_string(&list)?) }),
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
    use crate::change::{apply, Actor, Change};
    use crate::model::DocPatch;

    #[test]
    fn an_answer_with_values_not_in_the_documents_gets_a_check_line() {
        let (_d, v) = crate::vault::test_vault();
        let pass = crate::docs::insert_for_test(&v, "PASSPORT UNITED STATES OF AMERICA Passport No. A12345678 Date of expiration 14 MAR 2031", "passport");
        let patch = DocPatch { expiry_date: Some("2031-03-14".into()), doc_number: Some("A12345678".into()), ..Default::default() };
        apply(&v, &Actor::User, Change::UpdateDoc { id: pass.clone(), patch }).unwrap();
        let seen = vec![pass.clone()];
        let ask = |answer: &str| super::finish(&v, answer.into(), seen.clone(), vec![], vec![]).unwrap();
        // Right values, in other printed forms: no warning, and the link stays.
        let ok = ask("Your **US passport** (A 1234 5678) expires on **14 March 2031**, in about 5 years. Renew 6 months before.");
        assert!(!ok.answer.contains(super::CHECK_LINE), "{}", ok.answer);
        assert_eq!(ok.docs.len(), 1);
        // A misread date and a wrong number: warned, links kept.
        let bad = ask("Your passport A12345679 expires on 2031-04-14.");
        assert!(bad.answer.contains(super::CHECK_LINE), "{}", bad.answer);
        assert!(bad.answer.contains("2031-04-14") && bad.answer.contains("A12345679"));
        assert_eq!(bad.docs[0].id, pass);
        // No document read: nothing to check against.
        assert!(!super::finish(&v, "Today is 2031-04-14.".into(), vec![], vec![], vec![]).unwrap().answer.contains(super::CHECK_LINE));
    }

    #[test]
    fn clip_fallback_without_ai() {
        let i = super::clip_idea(None, "\n  A12345678\n");
        assert_eq!(i.kind, "snippet");
        assert_eq!(i.title, "A12345678");
    }
}
