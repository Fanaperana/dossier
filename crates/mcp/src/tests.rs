use std::sync::{Arc, RwLock};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use dossier_core::change::{apply, Actor, Change};
use dossier_core::docs::NewDoc;
use dossier_core::model::Guess;
use dossier_core::tokens::Scope;
use dossier_core::Vault;
use serde_json::{json, Value};
use tower::ServiceExt;

const PORT: u16 = 47999;

fn add(v: &Vault, text: &str, doc_type: &str, tags: &[&str]) -> String {
    dossier_core::docs::insert(
        v,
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
            guess: Some(Guess { doc_type: doc_type.into(), title: text.into(), tags: tags.iter().map(|s| s.to_string()).collect(), source: "ai".into(), ..Default::default() }),
        },
    )
    .unwrap()
}

struct Fixture {
    _dir: tempfile::TempDir,
    shared: crate::Shared,
    token: String,
    passport: String,
    w2: String,
}

fn fixture(scope: Scope) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let (v, _) = Vault::create(dir.path(), "Test", "test passphrase").unwrap();
    let passport = add(&v, "Passport of Jane Sample", "passport", &["identity"]);
    let w2 = add(&v, "W-2 2025 Acme wages", "tax_form", &["tax", "income"]);
    let out = apply(&v, &Actor::User, Change::CreateToken { name: "accountant".into(), scope, expires_at: None }).unwrap();
    let token = out["token"].as_str().unwrap().to_string();
    Fixture { _dir: dir, shared: Arc::new(RwLock::new(Some(Arc::new(v)))), token, passport, w2 }
}

async fn rpc(f: &Fixture, token: Option<&str>, host: &str, method: &str, params: Value) -> (StatusCode, Value) {
    let mut req = Request::post("/mcp").header("content-type", "application/json").header("host", host);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let resp = crate::router(f.shared.clone(), PORT).oneshot(req.body(Body::from(body.to_string())).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn tool_text(v: &Value) -> String {
    v["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

const HOST: &str = "127.0.0.1:47999";

#[tokio::test]
async fn tax_token_never_sees_the_passport() {
    let f = fixture(Scope { tags_any: vec!["tax".into()], ..Default::default() });
    let t = Some(f.token.as_str());

    let (s, init) = rpc(&f, t, HOST, "initialize", json!({ "protocolVersion": "2025-06-18" })).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(init["result"]["serverInfo"]["name"], "dossier");

    let (_, list) = rpc(&f, t, HOST, "tools/list", json!({})).await;
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"search_documents"));
    assert!(!names.contains(&"get_document_file"), "facts-only token must not get file tools");
    assert!(!names.contains(&"update_document"));

    let (_, all) = rpc(&f, t, HOST, "tools/call", json!({ "name": "search_documents", "arguments": {} })).await;
    let text = tool_text(&all);
    assert!(text.contains(&f.w2));
    assert!(!text.contains(&f.passport) && !text.contains("Passport"));

    let (_, q) = rpc(&f, t, HOST, "tools/call", json!({ "name": "search_documents", "arguments": { "query": "passport jane" } })).await;
    assert!(!tool_text(&q).contains(&f.passport));

    let (_, get) = rpc(&f, t, HOST, "tools/call", json!({ "name": "get_document", "arguments": { "id": f.passport } })).await;
    assert_eq!(get["result"]["isError"], true);
    assert!(tool_text(&get).contains("no document"));

    let (_, file) = rpc(&f, t, HOST, "tools/call", json!({ "name": "get_document_file", "arguments": { "id": f.w2 } })).await;
    assert_eq!(file["result"]["isError"], true);

    // Every call is in the audit log under the agent's name.
    let v = f.shared.read().unwrap().clone().unwrap();
    let log = dossier_core::change::audit_log(&v, 50).unwrap();
    assert!(log.iter().any(|e| e.actor == "agent:accountant" && e.action == "mcp.get_document"));
}

#[tokio::test]
async fn file_and_write_scopes() {
    let f = fixture(Scope { tags_any: vec!["tax".into()], read_files: true, write: true, ..Default::default() });
    let t = Some(f.token.as_str());
    let (_, file) = rpc(&f, t, HOST, "tools/call", json!({ "name": "get_document_file", "arguments": { "id": f.w2 } })).await;
    assert_eq!(file["result"]["isError"], false);
    assert!(file["result"]["content"][0]["resource"]["blob"].is_string());
    let (_, upd) = rpc(&f, t, HOST, "tools/call", json!({ "name": "update_document", "arguments": { "id": f.w2, "issuer": "Acme Corporation" } })).await;
    assert_eq!(upd["result"]["isError"], false);
    let (_, upd) = rpc(&f, t, HOST, "tools/call", json!({ "name": "add_tags", "arguments": { "id": f.passport, "tags": ["tax"] } })).await;
    assert_eq!(upd["result"]["isError"], true, "cannot pull an out-of-scope document into scope");
}

#[tokio::test]
async fn refuses_bad_tokens_hosts_and_locked_vaults() {
    let f = fixture(Scope::default());
    let (s, _) = rpc(&f, None, HOST, "tools/list", json!({})).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = rpc(&f, Some("dsk_0000"), HOST, "tools/list", json!({})).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = rpc(&f, Some(&f.token), "evil.example:47999", "tools/list", json!({})).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    *f.shared.write().unwrap() = None;
    let (s, _) = rpc(&f, Some(&f.token), HOST, "tools/list", json!({})).await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
}

mod no_leak {
    use super::*;
    use proptest::prelude::*;

    const TAGS: [&str; 3] = ["tax", "travel", "home"];
    const TYPES: [&str; 3] = ["passport", "tax_form", "utility_bill"];

    proptest! {
        #![proptest_config(ProptestConfig { cases: 16, ..ProptestConfig::default() })]

        /// P14 (end to end): for random documents and a random scope, every tool a token can
        /// call returns only documents in its scope, and an out-of-scope id answers "no document".
        #[test]
        fn p14_mcp_never_leaks(
            docs in proptest::collection::vec((0usize..3, 0u8..8), 1..6),
            scope_tags in 0u8..8,
            scope_types in 0u8..8,
            read_files in any::<bool>(),
        ) {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            let pick = |mask: u8, names: &[&str; 3]| -> Vec<String> { (0..3).filter(|i| mask & (1 << i) != 0).map(|i| names[i].to_string()).collect() };
            let scope = Scope { tags_any: pick(scope_tags, &TAGS), types_any: pick(scope_types, &TYPES), read_files, write: false };
            let dir = tempfile::tempdir().unwrap();
            let (v, _) = Vault::create(dir.path(), "P", "test passphrase").unwrap();
            let mut all: Vec<(String, bool)> = Vec::new();
            for (i, (ty, tags)) in docs.iter().enumerate() {
                let tag_list = pick(*tags, &TAGS);
                let tag_refs: Vec<&str> = tag_list.iter().map(String::as_str).collect();
                let id = add(&v, &format!("Document {i} unique{i}"), TYPES[*ty], &tag_refs);
                let in_scope = dossier_pure::scope::allows(&scope.tags_any, &scope.types_any, &tag_list, TYPES[*ty]);
                all.push((id, in_scope));
            }
            let out = apply(&v, &Actor::User, Change::CreateToken { name: "p".into(), scope, expires_at: None }).unwrap();
            let f = Fixture { _dir: dir, shared: Arc::new(RwLock::new(Some(Arc::new(v)))), token: out["token"].as_str().unwrap().to_string(), passport: String::new(), w2: String::new() };
            rt.block_on(async {
                let t = Some(f.token.as_str());
                for args in [json!({}), json!({ "query": "document" }), json!({ "query": "unique1" })] {
                    let (_, r) = rpc(&f, t, HOST, "tools/call", json!({ "name": "search_documents", "arguments": args })).await;
                    let text = tool_text(&r);
                    for (id, ok) in &all {
                        if !ok { assert!(!text.contains(id.as_str()), "search leaked {id}"); }
                    }
                }
                let (_, r) = rpc(&f, t, HOST, "tools/call", json!({ "name": "list_expiring", "arguments": { "days": 100000 } })).await;
                let text = tool_text(&r);
                for (id, ok) in &all {
                    if !ok { assert!(!text.contains(id.as_str()), "list_expiring leaked {id}"); }
                }
                for (id, ok) in &all {
                    for tool in ["get_document", "read_document_text", "get_document_file"] {
                        let (_, r) = rpc(&f, t, HOST, "tools/call", json!({ "name": tool, "arguments": { "id": id } })).await;
                        if !ok {
                            assert_eq!(r["result"]["isError"], true, "{tool} on an out-of-scope document must fail");
                            assert!(!tool_text(&r).contains("Document"), "{tool} leaked content");
                        }
                    }
                }
            });
        }
    }
}
