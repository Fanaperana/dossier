//! Local AI: document understanding (vision or text model), the assistant's chat, and
//! embeddings. Two backends behind one handle ([`Ai`]):
//! - built-in (`builtin`): the `dossier-ai` helper process with models from the registry
//!   (`models.json`). No network at all; models are downloaded only when the user asks.
//! - Ollama (`ollama`, "Use my own Ollama"): loopback addresses only (`is_loopback`), so
//!   documents never leave the PC.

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

pub mod builtin;
pub mod ground;
pub mod models;
pub mod system;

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
    /// `builtin` or `ollama`. `None` (the default): built-in when its models are installed,
    /// else Ollama (which is "off" in effect when nothing answers).
    #[serde(default)]
    pub backend: Option<String>,
    /// Ollama: its address and model names.
    pub url: String,
    pub text_model: String,
    pub vision_model: String,
    pub embed_model: String,
    /// Built-in: registry model ids per role (`models.json`).
    #[serde(default = "default_vision_id")]
    pub vision_id: String,
    #[serde(default = "default_brain_id")]
    pub brain_id: String,
    #[serde(default = "default_embed_id")]
    pub embed_id: String,
}

pub const DEFAULT_VISION: &str = "qwen3-vl-8b-instruct";
/// A separate text brain: 31/40 on the ask bench against 25/40 for the vision model, at a
/// 2.5 s model switch (docs/decisions/builtin-ai.md). Without it the vision model answers.
pub const DEFAULT_BRAIN: &str = "qwen3.5-4b";
pub const DEFAULT_EMBED: &str = "qwen3-embedding-0.6b";

fn default_vision_id() -> String {
    DEFAULT_VISION.into()
}
fn default_brain_id() -> String {
    DEFAULT_BRAIN.into()
}
fn default_embed_id() -> String {
    DEFAULT_EMBED.into()
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig {
            enabled: true,
            backend: None,
            url: "http://127.0.0.1:11434".into(),
            text_model: "qwen3:8b".into(),
            vision_model: "qwen3-vl:8b-instruct".into(),
            embed_model: "nomic-embed-text".into(),
            vision_id: default_vision_id(),
            brain_id: default_brain_id(),
            embed_id: default_embed_id(),
        }
    }
}

/// Which backend a handle uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    Builtin,
    Ollama,
}

impl Backend {
    pub fn as_str(self) -> &'static str {
        match self {
            Backend::Builtin => "builtin",
            Backend::Ollama => "ollama",
        }
    }
}

/// The backend a configuration means: the chosen one, or (no choice) built-in when the helper
/// and a vision or brain model are installed, else Ollama.
pub fn resolve_backend(cfg: &AiConfig) -> Backend {
    match cfg.backend.as_deref() {
        Some("builtin") => Backend::Builtin,
        Some("ollama") => Backend::Ollama,
        _ => {
            let have = |id: &str| models::get(id).is_some_and(models::installed);
            if builtin::helper_path().is_some() && (have(&cfg.vision_id) || have(&cfg.brain_id)) { Backend::Builtin } else { Backend::Ollama }
        }
    }
}

/// The two model roles of a chat call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Vision,
    Brain,
}

#[derive(Clone, Debug, Serialize)]
pub struct AiStatus {
    /// `builtin` or `ollama`.
    pub backend: Backend,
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
/// The built-in AI may first load a model (a 22 GB MoE brain takes about a minute).
const BUILTIN_TIMEOUT: Duration = Duration::from_secs(300);

/// Qwen3-Embedding: queries carry a task instruction, documents are embedded as they are.
const QWEN3_QUERY: &str = "Instruct: Given a search query, retrieve the personal documents (IDs, bills, letters, tax forms, certificates) that match it\nQuery: ";

pub struct Ai {
    cfg: AiConfig,
    backend: Backend,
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
        let backend = resolve_backend(&cfg);
        Ok(Ai { cfg, backend, agent, cancel: None })
    }

    /// The backend this handle uses.
    pub fn backend(&self) -> Backend {
        self.backend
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
        if self.backend == Backend::Builtin {
            // Search asks this before embedding the query: the helper and the embedding model.
            return builtin::helper_path().is_some() && models::get(&self.cfg.embed_id).is_some_and(models::installed);
        }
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
        let me = Ai { cfg: self.cfg.clone(), backend: self.backend, agent: self.agent.clone(), cancel: None };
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
        if self.backend == Backend::Builtin {
            return self.builtin_status();
        }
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
                    backend: Backend::Ollama,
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
                AiStatus { backend: Backend::Ollama, reachable: false, models: vec![], text_ready: false, vision_ready: false, embed_ready: false, error: Some(error) }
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
        if saw_image {
            let b64: Vec<String> = images.iter().take(1).map(|i| base64::engine::general_purpose::STANDARD.encode(i)).collect();
            msg["images"] = json!(b64);
        }
        let role = if saw_image { Role::Vision } else { Role::Brain };
        let v = self.complete(role, &[msg], None, Some(&guess_schema()), 1200, 0.0)?;
        let content = v["content"].as_str().unwrap_or_default();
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
        self.complete(Role::Brain, messages, tools, format, max_tokens, 0.2)
    }

    /// Ask the vision model about one image; the answer is JSON of `schema`.
    pub fn vision_json(&self, prompt: &str, image: &[u8], schema: &Value, max_tokens: u32) -> Result<String> {
        let msg = json!({ "role": "user", "content": prompt, "images": [base64::engine::general_purpose::STANDARD.encode(image)] });
        let v = self.complete(Role::Vision, &[msg], None, Some(schema), max_tokens, 0.0)?;
        Ok(v["content"].as_str().unwrap_or_default().to_string())
    }

    /// One chat turn on either backend. `messages` are Ollama-style (`role`, `content`, `images`
    /// as base64, `tool_calls`); the reply is the assistant message in the same shape.
    pub fn complete(&self, role: Role, messages: &[Value], tools: Option<&Value>, format: Option<&Value>, max_tokens: u32, temperature: f32) -> Result<Value> {
        match self.backend {
            Backend::Builtin => self.builtin_complete(role, messages, tools, format, max_tokens, temperature),
            Backend::Ollama => {
                let model = if role == Role::Vision { &self.cfg.vision_model } else { &self.cfg.text_model };
                let mut body = json!({
                    "model": model,
                    "stream": false,
                    "think": false,
                    "options": { "temperature": temperature, "num_ctx": 8192, "num_predict": max_tokens },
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
        }
    }

    pub fn embed(&self, text: &str, query: bool) -> Result<Vec<f32>> {
        if self.backend == Backend::Builtin {
            let spec = self.embed_spec()?;
            let input = if query { format!("{QWEN3_QUERY}{text}") } else { text.to_string() };
            let r = builtin::call(dossier_ai_proto::Op::Embed { embed: spec, texts: vec![input] }, self.cancel.as_deref(), TIMEOUT)?;
            return r.vectors.into_iter().next().ok_or_else(|| Error::Ai("no embedding in the reply".into()));
        }
        // nomic-embed-text expects these task prefixes.
        let prefix = if query { "search_query: " } else { "search_document: " };
        let input: String = text.chars().take(4000).collect();
        let v = self.post("/api/embed", &json!({ "model": self.cfg.embed_model, "input": format!("{prefix}{input}") }))?;
        let e = v["embeddings"][0].as_array().ok_or_else(|| Error::Ai("no embedding in the reply".into()))?;
        Ok(e.iter().filter_map(Value::as_f64).map(|x| x as f32).collect())
    }

    /// Which embedding model makes this handle's vectors. Vectors of another model do not
    /// compare (other size, other space): the worker re-embeds when this changes. The built-in
    /// runtimes give close but unequal vectors, so llama.cpp's carry their own key.
    pub fn embed_key(&self) -> String {
        match self.backend {
            Backend::Builtin if embed_engine() == dossier_ai_proto::EMBED_LLAMA => format!("builtin:{}@llama", self.cfg.embed_id),
            Backend::Builtin => format!("builtin:{}", self.cfg.embed_id),
            Backend::Ollama => format!("ollama:{}", self.cfg.embed_model),
        }
    }

    /// Semantic search cut-offs for this embedding model: (minimum cosine, band below the best).
    /// Measured with `examples/search_eval.rs` (docs/decisions/builtin-ai.md).
    pub fn semantic_cut(&self) -> (f32, f32) {
        match self.backend {
            // nomic vectors of short documents are all fairly close: keep only the ones near the best.
            Backend::Ollama => (0.5, 0.06),
            Backend::Builtin => (0.35, 0.08),
        }
    }

    fn entry(&self, id: &str) -> Result<&'static models::ModelEntry> {
        let m = models::get(id).ok_or_else(|| Error::Ai(format!("unknown model {id}")))?;
        if !models::installed(m) {
            return Err(Error::Ai(format!("{} is not downloaded yet. Download it in Settings.", m.name)));
        }
        Ok(m)
    }

    /// The brain model, or the vision model when the brain is not downloaded (it can answer too).
    fn brain_id(&self) -> &str {
        let installed = |id: &str| models::get(id).is_some_and(models::installed);
        if !installed(&self.cfg.brain_id) && installed(&self.cfg.vision_id) { &self.cfg.vision_id } else { &self.cfg.brain_id }
    }

    fn llm_spec(&self, role: Role) -> Result<dossier_ai_proto::LlmSpec> {
        let m = self.entry(if role == Role::Vision { &self.cfg.vision_id } else { self.brain_id() })?;
        let path = |k: &str| models::file_path(m, k).map(|p| p.display().to_string());
        let mmproj = path("mmproj");
        if role == Role::Vision && mmproj.is_none() {
            return Err(Error::Ai(format!("{} cannot read images", m.name)));
        }
        let model = path("model").ok_or_else(|| Error::Ai(format!("{} is not downloaded yet", m.name)))?;
        let gpu_layers = fitted_layers(&model);
        Ok(dossier_ai_proto::LlmSpec { model, mmproj, n_ctx: m.n_ctx, gpu_layers, cpu_moe: m.cpu_moe, image_max_tokens: m.image_max_tokens })
    }

    fn embed_spec(&self) -> Result<dossier_ai_proto::EmbedSpec> {
        let m = self.entry(&self.cfg.embed_id)?;
        let path = |k: &str| models::file_path(m, k).map(|p| p.display().to_string()).ok_or_else(|| Error::Ai(format!("{} is not downloaded yet", m.name)));
        Ok(dossier_ai_proto::EmbedSpec { gguf: path("model")?, tokenizer: path("tokenizer")?, max_tokens: m.n_ctx as usize, engine: embed_engine().into(), gpu_layers: embed_gpu_layers() })
    }

    fn builtin_complete(&self, role: Role, messages: &[Value], tools: Option<&Value>, format: Option<&Value>, max_tokens: u32, temperature: f32) -> Result<Value> {
        use dossier_ai_proto::{Message, ToolCall};
        let llm = self.llm_spec(role)?;
        let messages: Vec<Message> = messages
            .iter()
            .map(|m| Message {
                role: m["role"].as_str().unwrap_or("user").to_string(),
                content: m["content"].as_str().unwrap_or_default().to_string(),
                images: m["images"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect(),
                tool_calls: m["tool_calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| {
                        let f = &c["function"];
                        let args = f["arguments"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(|| f["arguments"].clone());
                        Some(ToolCall { name: f["name"].as_str()?.to_string(), arguments: args })
                    })
                    .collect(),
            })
            .collect();
        let mut llm = llm;
        let mut crashed = false;
        let r = loop {
            let op = dossier_ai_proto::Op::Generate { llm: llm.clone(), messages: messages.clone(), tools: tools.cloned(), schema: format.cloned(), max_tokens, temperature };
            match builtin::call(op, self.cancel.as_deref(), BUILTIN_TIMEOUT) {
                // A crash (out of memory in llama.cpp aborts the helper): once more as it was,
                // in a new helper; a second crash counts as "does not fit".
                Err(Error::Ai(e)) if e.starts_with(builtin::CRASHED) && !crashed => crashed = true,
                // Does not fit in GPU memory: a new helper with fewer layers on the GPU, the
                // rest on the CPU. The count that works is remembered for this run of the app.
                Err(Error::Ai(e)) if (e.starts_with(dossier_ai_proto::GPU_MEMORY) || e.starts_with(builtin::CRASHED)) && fewer_layers(llm.gpu_layers).is_some() => {
                    builtin::stop();
                    crashed = false;
                    llm.gpu_layers = fewer_layers(llm.gpu_layers);
                    remember_layers(&llm.model, llm.gpu_layers);
                }
                r => break r?,
            }
        };
        // Timings only (never text), for benchmarks: DOSSIER_AI_DEBUG=1.
        if std::env::var_os("DOSSIER_AI_DEBUG").is_some()
            && let Some(st) = &r.stats
        {
            eprintln!("[ai] {:?} gpu_layers={:?} load={}ms prompt={}tok/{}ms gen={}tok/{}ms", role, llm.gpu_layers, st.load_ms, st.prompt_tokens, st.prompt_ms, st.gen_tokens, st.gen_ms);
        }
        let mut msg = json!({ "role": "assistant", "content": r.content });
        if !r.tool_calls.is_empty() {
            msg["tool_calls"] = r.tool_calls.iter().map(|c| json!({ "function": { "name": c.name, "arguments": c.arguments } })).collect();
        }
        Ok(msg)
    }

    fn builtin_status(&self) -> AiStatus {
        let helper = builtin::helper_path().is_some();
        let have = |id: &str| models::get(id).filter(|m| models::installed(m));
        let models: Vec<String> = models::registry().iter().filter(|m| models::installed(m)).map(|m| m.id.clone()).collect();
        let vision = have(&self.cfg.vision_id).is_some_and(|m| m.file("mmproj").is_some());
        let (text, embed) = (have(self.brain_id()).is_some(), have(&self.cfg.embed_id).is_some());
        let error = if !helper {
            Some(builtin::NO_HELPER.to_string())
        } else if !text && !vision {
            Some("The built-in AI has no models yet. Download them in Settings.".to_string())
        } else {
            None
        };
        AiStatus { backend: Backend::Builtin, reachable: helper, models, text_ready: helper && text, vision_ready: helper && vision, embed_ready: helper && embed, error }
    }
}

/// The runtime of built-in embeddings: llama.cpp when the helper runs on a GPU, else candle
/// (the CPU path measured in stage 1). `DOSSIER_AI_EMBED=llama|candle` overrides it (benchmarks).
pub fn embed_engine() -> &'static str {
    use dossier_ai_proto::{EMBED_CANDLE, EMBED_LLAMA};
    match std::env::var("DOSSIER_AI_EMBED").as_deref() {
        Ok("llama") => EMBED_LLAMA,
        Ok("candle") => EMBED_CANDLE,
        _ if system::helper_has_gpu() => EMBED_LLAMA,
        _ => EMBED_CANDLE,
    }
}

/// GPU layers of the llama.cpp embedding model (`None`: all). `DOSSIER_AI_EMBED_GPU_LAYERS`
/// overrides it (benchmarks).
/// GPU layers for the embedding model: none by default. On the GPU it squeezed the vision model
/// (filing 8.0 s/file against 6.7 s with the embedding on the CPU, same search accuracy;
/// docs/decisions/builtin-ai.md). `DOSSIER_AI_EMBED_GPU_LAYERS` overrides it.
fn embed_gpu_layers() -> Option<u32> {
    Some(std::env::var("DOSSIER_AI_EMBED_GPU_LAYERS").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// GPU layer counts tried, most first, when a model does not fit (`None`: all layers).
fn fewer_layers(now: Option<u32>) -> Option<u32> {
    const STEPS: [u32; 7] = [30, 24, 18, 12, 8, 4, 0];
    STEPS.into_iter().find(|s| now.is_none_or(|n| *s < n))
}

/// GPU layers that fitted, per model file, for this run of the app.
static FITTED: Mutex<Vec<(String, Option<u32>)>> = Mutex::new(Vec::new());

fn fitted_layers(model: &str) -> Option<u32> {
    FITTED.lock().ok().and_then(|f| f.iter().find(|(m, _)| m == model).and_then(|(_, n)| *n))
}

fn remember_layers(model: &str, n: Option<u32>) {
    if let Ok(mut f) = FITTED.lock() {
        f.retain(|(m, _)| m != model);
        f.push((model.to_string(), n));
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
        let ai = Ai::new(AiConfig { url: format!("http://127.0.0.1:{port}"), backend: Some("ollama".into()), ..Default::default() }).unwrap();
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
        let ai = Ai::new(AiConfig { url: format!("http://127.0.0.1:{redir}"), backend: Some("ollama".into()), ..Default::default() }).unwrap();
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
