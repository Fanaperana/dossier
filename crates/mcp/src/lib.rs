//! MCP server for delegated access (Streamable HTTP, JSON responses) on 127.0.0.1.
//!
//! Every request needs `Authorization: Bearer dsk_...`. The token's scope decides which
//! documents exist for the caller: documents outside the scope are never listed, read or
//! named. Every tool call is written to the vault audit log as `agent:<token name>`.

use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use base64::Engine;
use dossier_core::change::{self, Actor, Change};
use dossier_core::model::{DocFilter, DocPatch, DocSummary};
use dossier_core::tokens::{Scope, TokenInfo};
use dossier_core::{Error, Vault};
use serde_json::{json, Value};

/// The vault the server answers for. `None` while locked: every call then fails.
pub type Shared = Arc<RwLock<Option<Arc<Vault>>>>;

const PROTOCOL: &str = "2025-06-18";
const MAX_FILE_BYTES: usize = 15 * 1024 * 1024;

#[derive(Clone)]
struct AppState {
    vault: Shared,
    port: u16,
}

pub fn router(vault: Shared, port: u16) -> Router {
    Router::new().route("/mcp", post(handle).get(|| async { StatusCode::METHOD_NOT_ALLOWED })).with_state(AppState { vault, port })
}

/// Bind on 127.0.0.1 and serve until the task is dropped or aborted.
pub async fn serve(vault: Shared, port: u16) -> std::io::Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router(vault, port)).await
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// Refuse browsers on other sites (DNS rebinding): Host must be loopback, Origin absent or loopback.
fn local_request(h: &HeaderMap, port: u16) -> bool {
    let host_ok = h.get("host").and_then(|v| v.to_str().ok()).is_some_and(|host| host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}"));
    let origin_ok = h.get("origin").is_none_or(|v| v.to_str().is_ok_and(loopback_origin));
    host_ok && origin_ok
}

/// `http(s)://127.0.0.1`, `localhost` or `[::1]`, with any port and nothing else.
/// Exact host match: `http://localhost.evil.com` and `http://127.0.0.1.evil.com` are refused.
fn loopback_origin(origin: &str) -> bool {
    let Some(rest) = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://")) else { return false };
    let (host, port) = match rest.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((h, p)) => (format!("[{h}]"), p),
            None => return false,
        },
        None => match rest.find(':') {
            Some(i) => (rest[..i].to_string(), &rest[i..]),
            None => (rest.to_string(), ""),
        },
    };
    let port_ok = port.is_empty() || port.strip_prefix(':').is_some_and(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()));
    port_ok && ["127.0.0.1", "localhost", "[::1]"].iter().any(|h| host.eq_ignore_ascii_case(h))
}

async fn handle(State(st): State<AppState>, headers: HeaderMap, Json(req): Json<Value>) -> Response {
    if !local_request(&headers, st.port) {
        return (StatusCode::FORBIDDEN, "only local clients may connect").into_response();
    }
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
    if method.starts_with("notifications/") {
        return StatusCode::ACCEPTED.into_response();
    }
    // A locked vault cannot check a token, so it answers exactly like a bad token: a caller
    // without a valid token must not learn whether the vault is locked.
    let denied = || (StatusCode::UNAUTHORIZED, Json(rpc_error(&id, -32002, "missing, invalid, expired or revoked token, or the vault is locked"))).into_response();
    let Some(vault) = st.vault.read().ok().and_then(|v| v.clone()) else {
        return denied();
    };
    let bearer = headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|s| s.strip_prefix("Bearer ")).unwrap_or_default().trim().to_string();
    let v2 = vault.clone();
    let token = match tokio::task::spawn_blocking(move || dossier_core::tokens::verify(&v2, &bearer)).await {
        Ok(Ok(t)) => t,
        _ => return denied(),
    };
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let out = tokio::task::spawn_blocking(move || dispatch(&vault, &token, &method, &params)).await;
    let body = match out {
        Ok(Ok(result)) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Ok(Err((code, msg))) => rpc_error(&id, code, &msg),
        Err(_) => rpc_error(&id, -32603, "internal error"),
    };
    Json(body).into_response()
}

type RpcResult = Result<Value, (i64, String)>;

fn dispatch(vault: &Vault, token: &TokenInfo, method: &str, params: &Value) -> RpcResult {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "dossier", "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!("Personal document vault. Your access: {}.", token.scope.describe()),
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools(&token.scope) })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let actor = Actor::Agent { token_id: token.id.clone(), name: token.name.clone() };
            let result = call(vault, &token.scope, &actor, name, &args);
            let _ = vault.conn().map(|c| change::audit(&c, &actor, &format!("mcp.{name}"), args.get("id").and_then(Value::as_str), result.as_ref().err().map(String::as_str)));
            Ok(match result {
                Ok(content) => json!({ "content": content, "isError": false }),
                Err(msg) => json!({ "content": [{ "type": "text", "text": msg }], "isError": true }),
            })
        }
        _ => Err((-32601, format!("unknown method {method}"))),
    }
}

fn tools(scope: &Scope) -> Vec<Value> {
    let mut t = vec![
        json!({ "name": "search_documents", "description": "Search the documents you may see. Plain words or phrases like 'proof of address'. Returns facts, not file contents.",
            "inputSchema": { "type": "object", "properties": { "query": { "type": "string" }, "doc_type": { "type": "string" }, "tag": { "type": "string" }, "limit": { "type": "integer" } } } }),
        json!({ "name": "get_document", "description": "The facts of one document: type, country, holder, number, dates and tags (with file access also the summary, notes and extra fields).",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } }),
        json!({ "name": "list_expiring", "description": "Documents that expire within the given number of days (default 90), and ones already expired.",
            "inputSchema": { "type": "object", "properties": { "days": { "type": "integer" } } } }),
        json!({ "name": "check_pack", "description": "Check a document checklist (pack) such as 'visa', 'rental', 'kyc', 'us-tax': what is ready and what is missing.",
            "inputSchema": { "type": "object", "properties": { "pack_id": { "type": "string" } }, "required": ["pack_id"] } }),
        json!({ "name": "list_packs", "description": "The available checklists (packs).", "inputSchema": { "type": "object", "properties": {} } }),
    ];
    if scope.read_files {
        t.push(json!({ "name": "read_document_text", "description": "The full text read from a document (OCR or text layer).",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } }));
        t.push(json!({ "name": "get_document_file", "description": "The stored file itself, as an image or a base64 resource (max 15 MB).",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } }));
    }
    if scope.write {
        t.push(json!({ "name": "update_document", "description": "Change facts of a document. Dates as YYYY-MM-DD. Empty string clears a field.",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "string" }, "title": { "type": "string" }, "doc_type": { "type": "string" }, "country": { "type": "string" },
                "holder": { "type": "string" }, "doc_number": { "type": "string" }, "issuer": { "type": "string" }, "issue_date": { "type": "string" }, "expiry_date": { "type": "string" }, "notes": { "type": "string" } }, "required": ["id"] } }));
        t.push(json!({ "name": "add_tags", "description": "Add tags to a document.",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "string" }, "tags": { "type": "array", "items": { "type": "string" } } }, "required": ["id", "tags"] } }));
    }
    t
}

fn text(v: Value) -> Vec<Value> {
    vec![json!({ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() })]
}

fn brief(d: &DocSummary) -> Value {
    json!({ "id": d.id, "title": d.title, "doc_type": d.doc_type, "country": d.country, "holder": d.holder, "doc_number": d.doc_number,
        "issue_date": d.issue_date, "expiry_date": d.expiry_date, "status": d.status, "tags": d.tags })
}

fn msg(e: Error) -> String {
    e.to_string()
}

/// A document the caller may see, or "not found" (never "forbidden": out-of-scope ids do not exist).
fn visible(vault: &Vault, scope: &Scope, id: &str) -> Result<dossier_core::model::DocDetail, String> {
    match dossier_core::docs::get(vault, id) {
        Ok(d) if scope.allows(&d.doc) => Ok(d),
        _ => Err(format!("no document with id {id}")),
    }
}

/// Search for a facts-only token: the query matches the facts it may see (title, type, holder,
/// number, tags, country, dates), never the document text. Each query word is a prefix.
fn facts_search(vault: &Vault, q: &str) -> dossier_core::Result<Vec<String>> {
    let want = dossier_core::search::words(q);
    // "proof of address" style intents pick documents by type only.
    let mut ids = dossier_core::search::intent(vault, q)?;
    for d in dossier_core::docs::list(vault, &DocFilter::default())? {
        let facts: Vec<String> = [Some(d.title.as_str()), Some(d.doc_type.as_str()), d.holder.as_deref(), d.doc_number.as_deref(), d.country.as_deref(), d.issue_date.as_deref(), d.expiry_date.as_deref()]
            .into_iter()
            .flatten()
            .chain(d.tags.iter().map(String::as_str))
            .flat_map(dossier_core::search::words)
            .collect();
        if want.iter().any(|w| facts.iter().any(|f| f.starts_with(w.as_str()))) && !ids.contains(&d.id) {
            ids.push(d.id);
        }
    }
    Ok(ids)
}

fn arg<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn call(vault: &Vault, scope: &Scope, actor: &Actor, name: &str, a: &Value) -> Result<Vec<Value>, String> {
    match name {
        "search_documents" => {
            let mut f = DocFilter { doc_type: arg(a, "doc_type").map(String::from), tag: arg(a, "tag").map(String::from), ..Default::default() };
            if let Some(q) = arg(a, "query") {
                // Full-text search reads the document text: only for tokens that may read it.
                f.only = Some(if scope.read_files { dossier_core::search::search(vault, q, None) } else { facts_search(vault, q) }.map_err(msg)?);
            }
            let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(20).min(100) as usize;
            let docs: Vec<Value> = dossier_core::docs::list(vault, &f).map_err(msg)?.into_iter().filter(|d| scope.allows(d)).take(limit).map(|d| brief(&d)).collect();
            Ok(text(json!({ "count": docs.len(), "documents": docs })))
        }
        "get_document" => {
            let d = visible(vault, scope, arg(a, "id").unwrap_or_default())?;
            let mut v = brief(&d.doc);
            v["issuer"] = json!(d.doc.issuer);
            if scope.read_files {
                // The summary is written from the document text; notes and extra properties are free
                // text the user wrote. A facts-only token sees type, dates, holder, number and tags.
                v["summary"] = json!(d.summary);
                v["notes"] = json!(d.notes);
                v["fields"] = json!(d.fields);
            }
            v["file"] = json!({ "name": d.doc.file_name, "mime": d.doc.mime, "pages": d.doc.pages, "bytes": d.doc.size });
            Ok(text(v))
        }
        "list_expiring" => {
            let days = a.get("days").and_then(Value::as_i64).unwrap_or(90);
            let today = dossier_core::today();
            let docs: Vec<Value> = dossier_core::docs::list(vault, &DocFilter::default())
                .map_err(msg)?
                .into_iter()
                .filter(|d| scope.allows(d))
                .filter(|d| d.expiry_date.as_deref().and_then(dossier_core::parse_date).is_some_and(|e| (e - today).whole_days() <= days))
                .map(|d| brief(&d))
                .collect();
            Ok(text(json!({ "within_days": days, "documents": docs })))
        }
        "list_packs" => {
            let packs: Vec<Value> = dossier_core::packs::list(vault).map_err(msg)?.into_iter().map(|p| json!({ "id": p.id, "name": p.name, "description": p.description, "items": p.items.len() })).collect();
            Ok(text(json!(packs)))
        }
        "check_pack" => {
            let c = dossier_core::packs::check(vault, arg(a, "pack_id").unwrap_or_default(), Some(scope)).map_err(msg)?;
            let items: Vec<Value> = c.items.iter().map(|i| json!({ "item": i.item.label, "optional": i.item.optional, "count": i.item.count, "state": i.state, "problem": i.problem, "note": i.item.note, "documents": i.chosen_all.iter().map(brief).collect::<Vec<_>>() })).collect();
            Ok(text(json!({ "pack": c.pack.name, "ready": c.ready, "have": c.have, "need": c.need, "items": items })))
        }
        "read_document_text" if scope.read_files => {
            let d = visible(vault, scope, arg(a, "id").unwrap_or_default())?;
            Ok(vec![json!({ "type": "text", "text": d.text })])
        }
        "get_document_file" if scope.read_files => {
            let d = visible(vault, scope, arg(a, "id").unwrap_or_default())?;
            let (blob, _, view, _) = dossier_core::docs::blob_names(vault, &d.doc.id).map_err(msg)?;
            let use_view = view.is_some() && !d.doc.mime.starts_with("image/jpeg") && !d.doc.mime.starts_with("image/png");
            let bytes = vault.blobs.get(if use_view { view.as_deref().unwrap_or(&blob) } else { &blob }).map_err(msg)?;
            if bytes.len() > MAX_FILE_BYTES {
                return Err("the file is larger than 15 MB".into());
            }
            let b64 = base64::engine::general_purpose::STANDARD.encode(&*bytes);
            let mime = if use_view { "image/jpeg".to_string() } else { d.doc.mime.clone() };
            if mime.starts_with("image/") {
                Ok(vec![json!({ "type": "image", "data": b64, "mimeType": mime })])
            } else {
                Ok(vec![json!({ "type": "resource", "resource": { "uri": format!("dossier://doc/{}", d.doc.id), "mimeType": mime, "blob": b64 } })])
            }
        }
        "update_document" if scope.write => {
            let id = arg(a, "id").unwrap_or_default().to_string();
            visible(vault, scope, &id)?;
            let s = |k: &str| a.get(k).and_then(Value::as_str).map(String::from);
            let patch = DocPatch {
                title: s("title"),
                doc_type: s("doc_type"),
                country: s("country"),
                holder: s("holder"),
                doc_number: s("doc_number"),
                issuer: s("issuer"),
                issue_date: s("issue_date"),
                expiry_date: s("expiry_date"),
                notes: s("notes"),
                ..Default::default()
            };
            change::apply(vault, actor, Change::UpdateDoc { id: id.clone(), patch }).map_err(msg)?;
            let d = visible(vault, scope, &id).map_err(|_| "the change moved the document out of your access".to_string())?;
            Ok(text(brief(&d.doc)))
        }
        "add_tags" if scope.write => {
            let id = arg(a, "id").unwrap_or_default().to_string();
            visible(vault, scope, &id)?;
            let tags: Vec<String> = a.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            let out = change::apply(vault, actor, Change::AddTags { id, tags }).map_err(msg)?;
            Ok(text(out))
        }
        _ => Err(format!("unknown or not allowed tool {name}")),
    }
}

#[cfg(test)]
mod tests;
