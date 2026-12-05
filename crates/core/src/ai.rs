//! Local AI through Ollama: document understanding (vision or text model) and embeddings.
//! Only loopback addresses are allowed, so documents never leave the PC.

use std::collections::BTreeMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::model::Guess;

pub mod ground;

/// What Settings and every AI error say when nothing answers at the AI address.
pub const NOT_RUNNING: &str = "Local AI is not running. Start Ollama, or turn local AI off.";
/// How long a reachability answer is reused. Short, so starting Ollama is noticed quickly.
const REACH_TTL: Duration = Duration::from_secs(10);
/// Ollama on this PC accepts a connection in well under this, even on a busy PC; a closed
/// port on Windows takes about 2 s to refuse, which made every search wait.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1000);

/// The last reachability answer per AI address.
static REACH: Mutex<Vec<(String, bool, Instant)>> = Mutex::new(Vec::new());

fn remember_reach(url: &str, ok: bool) {
    if let Ok(mut r) = REACH.lock() {
        r.retain(|(u, _, _)| u != url);
        r.push((url.to_string(), ok, Instant::now()));
    }
}

/// `host:port` of an http URL (port 80 when none is given).
fn host_port(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.is_empty() {
        return None;
    }
    let has_port = if auth.starts_with('[') { auth.contains("]:") } else { auth.contains(':') };
    Some(if has_port { auth.to_string() } else { format!("{auth}:80") })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AiConfig {
    pub enabled: bool,
    pub url: String,
    pub text_model: String,
    pub vision_model: String,
    pub embed_model: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig {
            enabled: true,
            url: "http://127.0.0.1:11434".into(),
            text_model: "qwen3:8b".into(),
            vision_model: "qwen3-vl:8b-instruct".into(),
            embed_model: "nomic-embed-text".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AiStatus {
    pub reachable: bool,
    pub models: Vec<String>,
    pub text_ready: bool,
    pub vision_ready: bool,
    pub embed_ready: bool,
    pub error: Option<String>,
}

/// What an AI call returns when it was cancelled (the vault locked while it ran).
pub const CANCELLED: &str = "the vault locked while the AI was working";
/// The longest one AI call may take. A cold 8B vision model on a slow PC answers within this.
const TIMEOUT: Duration = Duration::from_secs(120);

pub struct Ai {
    cfg: AiConfig,
    agent: ureq::Agent,
    /// When set and raised, calls return [`CANCELLED`] within 100 ms instead of waiting for Ollama.
    cancel: Option<Arc<AtomicBool>>,
}

/// Is this URL on the local machine? Only loopback hosts are accepted.
pub fn is_loopback(url: &str) -> bool {
    dossier_pure::net::is_loopback(url)
}

impl Ai {
    pub fn new(cfg: AiConfig) -> Result<Ai> {
        if !is_loopback(&cfg.url) {
            return Err(Error::Invalid("the AI address must be on this PC (http://127.0.0.1 or http://localhost)".into()));
        }
        let agent = ureq::Agent::config_builder()
            // Only the loopback address checked above: no proxy from HTTP(S)_PROXY / ALL_PROXY
            // (ureq reads them by default) and no redirect, either of which could send a
            // document to another host.
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(TIMEOUT))
            .timeout_connect(Some(Duration::from_secs(2)))
            .http_status_as_error(false)
            .build()
            .into();
        Ok(Ai { cfg, agent, cancel: None })
    }

    /// Make every call of this handle give up (with [`CANCELLED`]) once `flag` is raised.
    pub fn with_cancel(mut self, flag: Arc<AtomicBool>) -> Ai {
        self.cancel = Some(flag);
        self
    }

    pub fn config(&self) -> &AiConfig {
        &self.cfg
    }

    /// Does something accept connections at the AI address? A quick TCP connect, cached for a
    /// few seconds, so callers with a fallback (search) do not wait on a stopped Ollama.
    /// Calls that need the AI (`post`) do not use it: they try, and a refused connection
    /// is reported in plain words.
    pub fn reachable(&self) -> bool {
        let url = self.cfg.url.trim_end_matches('/');
        if let Ok(r) = REACH.lock()
            && let Some((_, ok, at)) = r.iter().find(|(u, _, _)| u == url)
            && at.elapsed() < REACH_TTL
        {
            return *ok;
        }
        let ok = host_port(url)
            .and_then(|hp| hp.to_socket_addrs().ok())
            .is_some_and(|mut addrs| addrs.any(|a| a.ip().is_loopback() && TcpStream::connect_timeout(&a, CONNECT_TIMEOUT).is_ok()));
        remember_reach(url, ok);
        ok
    }

    /// A call that can be cancelled: the HTTP request runs on a helper thread and this one
    /// checks the cancel flag every 100 ms. A cancelled request is left to finish on its own
    /// (within [`TIMEOUT`]); it holds only its request, not the vault or its keys.
    pub(crate) fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let Some(cancel) = &self.cancel else { return self.post_now(path, body) };
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Ai(CANCELLED.into()));
        }
        let (tx, rx) = mpsc::channel();
        let me = Ai { cfg: self.cfg.clone(), agent: self.agent.clone(), cancel: None };
        let (path, body) = (path.to_string(), body.clone());
        std::thread::Builder::new().name("dossier-ai".into()).spawn(move || {
            let _ = tx.send(me.post_now(&path, &body));
        })?;
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(r) => return r,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Error::Ai("the AI request stopped".into())),
                Err(mpsc::RecvTimeoutError::Timeout) if cancel.load(Ordering::SeqCst) => return Err(Error::Ai(CANCELLED.into())),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn post_now(&self, path: &str, body: &Value) -> Result<Value> {
        let url = format!("{}{}", self.cfg.url.trim_end_matches('/'), path);
        let mut resp = self.agent.post(&url).send_json(body).map_err(|e| {
            // (A closed port on Windows is refused only after about 2 s: that is a connect timeout.)
            if matches!(e, ureq::Error::Io(_) | ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::Timeout(ureq::Timeout::Connect)) {
                remember_reach(self.cfg.url.trim_end_matches('/'), false);
                return Error::Ai(NOT_RUNNING.into());
            }
            Error::Ai(format!("no answer from Ollama at {}: {e}", self.cfg.url))
        })?;
        let status = resp.status().as_u16();
        if (300..400).contains(&status) {
            return Err(Error::Ai(format!("Ollama at {} answered with a redirect, which is not followed. Check the address.", self.cfg.url)));
        }
        let v: Value = resp.body_mut().read_json().map_err(|e| Error::Ai(format!("bad reply from Ollama: {e}")))?;
        if status >= 400 {
            return Err(Error::Ai(v.get("error").and_then(Value::as_str).unwrap_or("request failed").to_string()));
        }
        Ok(v)
    }

    pub fn status(&self) -> AiStatus {
        let url = format!("{}/api/tags", self.cfg.url.trim_end_matches('/'));
        let models: Result<Vec<String>> = (|| {
            if !self.reachable() {
                return Err(Error::Ai(NOT_RUNNING.into()));
            }
            let not_ollama = |_| Error::Ai(format!("Something answers at {}, but it is not Ollama. Check the address.", self.cfg.url));
            let mut r = self.agent.get(&url).call().map_err(not_ollama)?;
            let v: Value = r.body_mut().read_json().map_err(not_ollama)?;
            Ok(v["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(String::from)).collect())
        })();
        match models {
            Ok(models) => {
                let has = |m: &str| models.iter().any(|x| x == m || x.strip_suffix(":latest") == Some(m));
                AiStatus {
                    reachable: true,
                    text_ready: has(&self.cfg.text_model),
                    vision_ready: has(&self.cfg.vision_model),
                    embed_ready: has(&self.cfg.embed_model),
                    models,
                    error: None,
                }
            }
            Err(e) => {
                let error = match e {
                    Error::Ai(m) => m,
                    e => e.to_string(),
                };
                AiStatus { reachable: false, models: vec![], text_ready: false, vision_ready: false, embed_ready: false, error: Some(error) }
            }
        }
    }

    /// Classify a file and pull out its key facts. Uses the vision model when page images are
    /// given (it reads scripts that Windows OCR misses), else the text model on the OCR text.
    pub fn understand(&self, file_name: &str, text: &str, images: &[Vec<u8>], use_vision: bool) -> Result<Guess> {
        let excerpt: String = text.chars().take(6000).collect();
        let user = format!(
            "File name: {file_name}\nToday: {}\n\nText read from the file (may be empty or have OCR errors):\n\"\"\"\n{excerpt}\n\"\"\"",
            crate::today()
        );
        // The instructions go in the user turn: with a system turn, qwen3-vl starts to "think"
        // despite `think: false` and spends the whole output budget before any JSON.
        let mut msg = json!({ "role": "user", "content": format!("{}\n\n---\n{user}", system_prompt()) });
        let saw_image = use_vision && !images.is_empty();
        let model = if saw_image {
            let b64: Vec<String> = images.iter().take(1).map(|i| base64::engine::general_purpose::STANDARD.encode(i)).collect();
            msg["images"] = json!(b64);
            &self.cfg.vision_model
        } else {
            &self.cfg.text_model
        };
        let mut body = json!({
            "model": model,
            "stream": false,
            "think": false,
            "format": guess_schema(),
            "options": { "temperature": 0, "num_ctx": 8192, "num_predict": 1200 },
            "keep_alive": "15m",
            "messages": [ msg ],
        });
        let v = match self.post("/api/chat", &body) {
            Err(Error::Ai(e)) if e.contains("think") => {
                body.as_object_mut().map(|o| o.remove("think"));
                self.post("/api/chat", &body)?
            }
            r => r?,
        };
        let content = v["message"]["content"].as_str().unwrap_or_default();
        let mut g = parse_guess(content)?;
        // Dates, numbers and the country must be printed in the file, not guessed.
        ground::ground(&mut g, text, saw_image);
        Ok(g)
    }

    /// Should a file go to the vision model? Only when the text alone is not enough: photos,
    /// scans, thin text, or scripts that Windows OCR may not read (Thai, CJK, Arabic...).
    pub fn needs_vision(text: &str, from_image: bool) -> bool {
        let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
        if from_image || letters.len() < 250 {
            return true;
        }
        let non_latin = letters.iter().filter(|c| (**c as u32) > 0x024F).count();
        non_latin * 10 > letters.len()
    }

    /// One chat call to the text model (no streaming). `tools` and `format` are optional.
    /// Returns the assistant message object (`content`, maybe `tool_calls`).
    pub fn chat(&self, messages: &[Value], tools: Option<&Value>, format: Option<&Value>, max_tokens: u32) -> Result<Value> {
        let mut body = json!({
            "model": self.cfg.text_model,
            "stream": false,
            "think": false,
            "options": { "temperature": 0.2, "num_ctx": 8192, "num_predict": max_tokens },
            "keep_alive": "15m",
            "messages": messages,
        });
        if let Some(t) = tools {
            body["tools"] = t.clone();
        }
        if let Some(f) = format {
            body["format"] = f.clone();
        }
        let v = match self.post("/api/chat", &body) {
            Err(Error::Ai(e)) if e.contains("think") => {
                body.as_object_mut().map(|o| o.remove("think"));
                self.post("/api/chat", &body)?
            }
            r => r?,
        };
        Ok(v["message"].clone())
    }

    pub fn embed(&self, text: &str, query: bool) -> Result<Vec<f32>> {
        // nomic-embed-text expects these task prefixes.
        let prefix = if query { "search_query: " } else { "search_document: " };
        let input: String = text.chars().take(4000).collect();
        let v = self.post("/api/embed", &json!({ "model": self.cfg.embed_model, "input": format!("{prefix}{input}") }))?;
        let e = v["embeddings"][0].as_array().ok_or_else(|| Error::Ai("no embedding in the reply".into()))?;
        Ok(e.iter().filter_map(Value::as_f64).map(|x| x as f32).collect())
    }
}

fn system_prompt() -> String {
    let types: Vec<String> = crate::doctypes::DOC_TYPES.iter().map(|t| format!("{} ({})", t.id, t.label)).collect();
    format!(
        "You file personal documents for their owner. Documents can come from any country and language.\n\
Decide if the file is an official or personal-admin document (ID, certificate, tax, bank, bill, contract, letter, medical, school, vehicle, insurance...). \
Ordinary photos, screenshots of apps, memes, artwork and product pictures are NOT documents: set is_document false.\n\
doc_type must be one of: {}.\n\
Rules:\n\
- Dates as YYYY-MM-DD in the Gregorian calendar. Thai Buddhist-era years: subtract 543 (2567 -> 2024). Use null when a date is not on the document.\n\
- expiry_date only for a printed expiry / valid-until / due date of a licence or ID. Not for bill due dates.\n\
- country: ISO 3166-1 alpha-2 code of the issuing country (US, TH, GB...), or null.\n\
- holder: the person or business the document is about: the FULL name, given names then surname (on passports combine \"Given names\" and \"Surname\"; the machine-readable line P<USASURNAME<<GIVEN<NAMES also shows both), in Latin letters when printed, else as written. Also add fields \"surname\" and \"given_names\" when the document shows them separately.\n\
- doc_number: the main ID, passport, licence, policy or account number as printed. For bank accounts give only the last 4 digits.\n\
- title: short and specific, e.g. \"US Passport - John Doe\", \"PG&E bill March 2024\", \"W-2 2023 Acme Inc\", \"Thai ID card - Somchai\".\n\
- tags: 2 to 5 short lowercase tags that help search later, e.g. country names, year, \"proof-of-address\", \"identity\", \"income\", \"tax-2023\", the employer or bank name.\n\
- fields: up to 8 other useful facts as name/value pairs (licence class, tax year, amount due, billing period, issuing office, nationality, date of birth).\n\
- summary: one plain sentence.\n\
- confidence: 0 to 1, how sure you are about doc_type and the dates.\n\
Never invent values. Use null or empty when unsure.",
        types.join(", ")
    )
}

fn guess_schema() -> Value {
    let s = json!({ "type": ["string", "null"] });
    json!({
        "type": "object",
        "properties": {
            "is_document": { "type": "boolean" },
            "doc_type": { "type": "string" },
            "title": { "type": "string" },
            "country": s, "holder": s, "doc_number": s, "issuer": s, "issue_date": s, "expiry_date": s,
            "tags": { "type": "array", "items": { "type": "string" } },
            "fields": { "type": "array", "items": { "type": "object", "properties": { "name": { "type": "string" }, "value": { "type": "string" } }, "required": ["name", "value"] } },
            "summary": { "type": "string" },
            "confidence": { "type": "number" }
        },
        "required": ["is_document", "doc_type", "title", "country", "holder", "doc_number", "issuer", "issue_date", "expiry_date", "tags", "fields", "summary", "confidence"]
    })
}

#[derive(Deserialize)]
struct RawGuess {
    is_document: bool,
    doc_type: String,
    #[serde(default)]
    title: String,
    country: Option<String>,
    holder: Option<String>,
    doc_number: Option<String>,
    issuer: Option<String>,
    issue_date: Option<String>,
    expiry_date: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    fields: Vec<RawField>,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    confidence: f64,
}

#[derive(Deserialize)]
struct RawField {
    name: String,
    value: String,
}

/// Parse and clean the model reply. Invalid dates and countries are dropped, not guessed.
pub fn parse_guess(content: &str) -> Result<Guess> {
    let start = content.find('{').ok_or_else(|| Error::Ai("the model reply has no JSON".into()))?;
    let end = content.rfind('}').ok_or_else(|| Error::Ai("the model reply has no JSON".into()))?;
    let raw: RawGuess = serde_json::from_str(&content[start..=end]).map_err(|e| Error::Ai(format!("the model reply is not valid: {e}")))?;
    let date = |d: Option<String>| d.as_deref().and_then(crate::parse_date).map(|d| d.to_string());
    let mut fields = BTreeMap::new();
    // The model sometimes repeats core facts as extra fields: drop those.
    const CORE: &[&str] = &["title", "holder", "name", "full_name", "doc_type", "document_type", "type", "country", "issuer", "doc_number", "document_number", "number", "issue_date", "date_issued", "date_of_issue", "expiry_date", "expiration_date", "date_of_expiry", "expires", "summary"];
    for f in raw.fields.into_iter().take(10) {
        let (k, v) = (f.name.trim().to_string(), f.value.trim().to_string());
        let key = k.to_lowercase().replace([' ', '-'], "_");
        if !k.is_empty() && !v.is_empty() && v != "null" && !CORE.contains(&key.as_str()) && fields.len() < 8 {
            fields.insert(k, v);
        }
    }
    let mut tags: Vec<String> = raw.tags.iter().map(|t| crate::docs::normalize_tag(t)).filter(|t| !t.is_empty() && t.len() <= 30).collect();
    tags.dedup();
    tags.truncate(6);
    Ok(Guess {
        is_document: raw.is_document,
        doc_type: crate::doctypes::normalize(&raw.doc_type).to_string(),
        title: raw.title.trim().chars().take(120).collect(),
        country: crate::docs::clean_country(raw.country.as_deref()),
        holder: crate::docs::nonempty(raw.holder.as_deref()),
        doc_number: crate::docs::nonempty(raw.doc_number.as_deref()),
        issuer: crate::docs::nonempty(raw.issuer.as_deref()),
        issue_date: date(raw.issue_date),
        expiry_date: date(raw.expiry_date),
        tags,
        summary: raw.summary.trim().to_string(),
        fields,
        confidence: raw.confidence.clamp(0.0, 1.0),
        source: "ai".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback() {
        assert!(is_loopback("http://127.0.0.1:11434"));
        assert!(is_loopback("http://localhost:11434/"));
        assert!(!is_loopback("http://example.com:11434"));
        assert!(!is_loopback("https://127.0.0.1.evil.com"));
        assert!(is_loopback("http://[::1]:11434"));
        assert!(!is_loopback("http://[::1].evil.com:11434"));
        assert!(!is_loopback("http://127.0.0.1@evil.com/"));
        assert!(Ai::new(AiConfig { url: "http://10.0.0.5:11434".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn a_stopped_ollama_fails_fast_in_plain_words_and_is_cached() {
        assert_eq!(host_port("http://127.0.0.1:11434/").as_deref(), Some("127.0.0.1:11434"));
        assert_eq!(host_port("http://localhost").as_deref(), Some("localhost:80"));
        assert_eq!(host_port("http://[::1]:11434").as_deref(), Some("[::1]:11434"));
        // A port nothing listens on (bound, then released).
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let ai = Ai::new(AiConfig { url: format!("http://127.0.0.1:{port}"), ..Default::default() }).unwrap();
        let t = Instant::now();
        let st = ai.status();
        assert!(!st.reachable);
        assert_eq!(st.error.as_deref(), Some(NOT_RUNNING));
        assert!(t.elapsed() < Duration::from_millis(1500), "first check took {:?}", t.elapsed());
        let t = Instant::now();
        assert!(!ai.reachable());
        assert!(t.elapsed() < Duration::from_millis(50), "cached check took {:?}", t.elapsed());
        // A call that needs the AI says so in the same plain words.
        assert!(ai.embed("passport", true).unwrap_err().to_string().contains(NOT_RUNNING));
    }

    /// A loopback server that answers every request with `reply` and counts the requests.
    fn server(reply: String) -> (u16, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let h = hits.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = s.read(&mut [0u8; 8192]);
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (port, hits)
    }

    #[test]
    fn redirects_are_not_followed() {
        let body = r#"{"embeddings":[[0.5]]}"#;
        let (target, target_hits) = server(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
        // 307 keeps the method, so the POST with the document would be sent on.
        let (redir, _) = server(format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:{target}/api/embed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"));
        let ai = Ai::new(AiConfig { url: format!("http://127.0.0.1:{redir}"), ..Default::default() }).unwrap();
        assert!(ai.embed("passport", true).is_err());
        assert!(!ai.status().reachable, "a redirect is not Ollama");
        assert_eq!(target_hits.load(std::sync::atomic::Ordering::SeqCst), 0, "the AI client followed a redirect");
        assert!(ai.agent.config().proxy().is_none());
    }

    #[test]
    fn parse_cleans_values() {
        let g = parse_guess(
            r##"noise {"is_document":true,"doc_type":"National ID","title":"Thai ID","country":"Thailand","holder":"Somchai","doc_number":"1 2345","issuer":null,
            "issue_date":"2566-03-01","expiry_date":"not sure","tags":["#Thailand","Identity"],"fields":[{"name":"dob","value":"1990-01-01"},{"name":"x","value":""}],
            "summary":"An ID.","confidence":1.4}"##,
        )
        .unwrap();
        assert_eq!(g.doc_type, "national_id");
        assert_eq!(g.country.as_deref(), Some("TH"));
        assert_eq!(g.issue_date.as_deref(), Some("2023-03-01"));
        assert_eq!(g.expiry_date, None);
        assert_eq!(g.tags, vec!["thailand", "identity"]);
        assert_eq!(g.fields.len(), 1);
        assert_eq!(g.confidence, 1.0);
    }
}
