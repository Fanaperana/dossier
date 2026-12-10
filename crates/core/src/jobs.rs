//! The background worker: sweep sources, read queued files (OCR), ask the local AI what they
//! are, fill the Inbox, and keep search vectors up to date. One thread; the GPU is the limit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::ai::{Ai, AiConfig};
use crate::error::Result;
use crate::model::Guess;
use crate::vault::Vault;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Progress {
    /// `idle`, `sweeping`, `reading`, `understanding`, `indexing`, `paused`.
    pub phase: String,
    pub queued: i64,
    pub done: u64,
    pub current: Option<String>,
    pub swept_files: u64,
    pub last_error: Option<String>,
    pub ai_ready: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Progress(Progress),
    /// Data changed: the UI should reload `inbox` or `documents`.
    Changed { what: &'static str },
}

pub type Notify = Arc<dyn Fn(Event) + Send + Sync>;

struct Shared {
    vault: Arc<Vault>,
    /// Raised by `signal_stop` (lock). Also cancels the worker's AI call in flight.
    stop: Arc<AtomicBool>,
    paused: AtomicBool,
    sweep: AtomicBool,
    /// Set when the AI settings change, so the next step uses them instead of the cached handle.
    ai_changed: AtomicBool,
    wake: Mutex<bool>,
    cv: Condvar,
    progress: Mutex<Progress>,
    notify: Notify,
}

pub struct Jobs {
    shared: Arc<Shared>,
    handle: Mutex<Option<JoinHandle<()>>>,
    watch_stop: Arc<AtomicBool>,
    watch_handle: Mutex<Option<JoinHandle<()>>>,
}

pub fn ai_config(vault: &Vault) -> AiConfig {
    vault
        .conn()
        .ok()
        .and_then(|c| crate::db::get_setting(&c, "ai").ok().flatten())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn setting_bool(vault: &Vault, key: &str, default: bool) -> bool {
    vault.conn().ok().and_then(|c| crate::db::get_setting(&c, key).ok().flatten()).map(|v| v == "true").unwrap_or(default)
}

impl Jobs {
    pub fn start(vault: Arc<Vault>, notify: Notify) -> Jobs {
        let shared = Arc::new(Shared {
            vault,
            stop: Arc::new(AtomicBool::new(false)),
            paused: AtomicBool::new(false),
            sweep: AtomicBool::new(false),
            ai_changed: AtomicBool::new(false),
            wake: Mutex::new(false),
            cv: Condvar::new(),
            progress: Mutex::new(Progress { phase: "idle".into(), ..Default::default() }),
            notify,
        });
        let s = shared.clone();
        let handle = std::thread::Builder::new().name("dossier-jobs".into()).spawn(move || run(&s)).ok();
        let watch_stop = Arc::new(AtomicBool::new(false));
        let (v, stop, s2) = (shared.vault.clone(), watch_stop.clone(), shared.clone());
        let watch_handle = std::thread::Builder::new()
            .name("dossier-watch".into())
            .spawn(move || {
                crate::watch::run(v, stop, move || {
                    if let Ok(mut w) = s2.wake.lock() {
                        *w = true;
                    }
                    s2.cv.notify_all();
                })
            })
            .ok();
        Jobs { shared, handle: Mutex::new(handle), watch_stop, watch_handle: Mutex::new(watch_handle) }
    }

    pub fn wake(&self) {
        if let Ok(mut w) = self.shared.wake.lock() {
            *w = true;
        }
        self.shared.cv.notify_all();
    }

    /// The AI settings changed: drop the cached AI handle and read the settings again.
    pub fn reload_ai(&self) {
        self.shared.ai_changed.store(true, Ordering::SeqCst);
        self.wake();
    }

    pub fn sweep_now(&self) {
        self.shared.sweep.store(true, Ordering::SeqCst);
        self.wake();
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::SeqCst);
        self.wake();
    }

    pub fn progress(&self) -> Progress {
        self.shared.progress.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Tell the worker to stop, without waiting: it stops at its next check, and an AI call
    /// in flight returns at once. Lock calls this, shows Locked, then joins with [`Jobs::stop`]
    /// off the UI thread.
    pub fn signal_stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.watch_stop.store(true, Ordering::SeqCst);
        self.wake();
    }

    /// Stop the worker and wait for it.
    pub fn stop(&self) {
        self.signal_stop();
        if let Some(h) = self.watch_handle.lock().ok().and_then(|mut h| h.take()) {
            let _ = h.join();
        }
        self.wake();
        if let Some(h) = self.handle.lock().ok().and_then(|mut h| h.take()) {
            let _ = h.join();
        }
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        self.stop();
    }
}

fn set(s: &Shared, f: impl FnOnce(&mut Progress)) {
    let snap = {
        let Ok(mut p) = s.progress.lock() else { return };
        f(&mut p);
        p.clone()
    };
    (s.notify)(Event::Progress(snap));
}

fn run(s: &Shared) {
    let mut ai: Option<(Ai, bool, bool, Instant)> = None;
    loop {
        if s.stop.load(Ordering::SeqCst) {
            return;
        }
        if s.paused.load(Ordering::SeqCst) {
            let queued = queued_count(&s.vault);
            set(s, |p| {
                p.phase = "paused".into();
                p.queued = queued;
            });
            wait(s, Duration::from_secs(3600));
            continue;
        }
        // Refresh the AI handle and its status every 60 s (every 10 s while it is not ready, so
        // a busy or just-started Ollama is picked up soon).
        let changed = s.ai_changed.swap(false, Ordering::SeqCst);
        let every = |ok: bool| Duration::from_secs(if ok { 60 } else { 10 });
        if changed || ai.as_ref().is_none_or(|(_, ok, _, t)| t.elapsed() > every(*ok)) {
            let cfg = ai_config(&s.vault);
            ai = if cfg.enabled {
                Ai::new(cfg).ok().map(|a| a.with_cancel(s.stop.clone())).map(|a| {
                    let st = a.status();
                    let ok = st.reachable && (st.text_ready || st.vision_ready);
                    if ok && st.embed_ready
                        && let Err(e) = sync_embed_key(&s.vault, &a)
                    {
                        fail(s, &e);
                    }
                    (a, ok, st.vision_ready, Instant::now())
                })
            } else {
                None
            };
            let ready = ai.as_ref().is_some_and(|a| a.1);
            set(s, |p| p.ai_ready = ready);
        }
        let ai_ref = ai.as_ref().filter(|a| a.1).map(|(a, _, vision, _)| (a, *vision));

        if s.sweep.swap(false, Ordering::SeqCst) {
            set(s, |p| {
                p.phase = "sweeping".into();
                p.swept_files = 0;
            });
            let cancel = || s.stop.load(Ordering::SeqCst);
            let mut last = Instant::now();
            let r = crate::scan::sweep(&s.vault, &cancel, |n| {
                if last.elapsed() > Duration::from_millis(250) {
                    last = Instant::now();
                    set(s, |p| p.swept_files = n);
                }
            });
            if let Err(e) = r {
                fail(s, &e);
            }
            (s.notify)(Event::Changed { what: "sources" });
            continue;
        }

        let step = process_one(s, ai_ref).and_then(|did| if did { Ok(true) } else { ai_one_document(s, ai_ref) }).and_then(|did| if did { Ok(true) } else { embed_one(s, ai_ref) });
        match step {
            Ok(true) => continue,
            Ok(false) => {
                set(s, |p| {
                    p.phase = "idle".into();
                    p.current = None;
                    p.queued = 0;
                });
                wait(s, Duration::from_secs(30));
            }
            Err(e) => {
                fail(s, &e);
                wait(s, Duration::from_secs(5));
            }
        }
    }
}

/// A worker error: shown on the Sources card and kept (scrubbed) for "Copy diagnostics".
fn fail(s: &Shared, e: &impl std::fmt::Display) {
    let msg = e.to_string();
    crate::diag::record("worker", &msg);
    set(s, |p| p.last_error = Some(msg));
}

fn stopping(s: &Shared) -> bool {
    s.stop.load(Ordering::SeqCst)
}

fn wait(s: &Shared, d: Duration) {
    let Ok(guard) = s.wake.lock() else { return };
    let (mut g, _) = s.cv.wait_timeout_while(guard, d, |woken| !*woken).unwrap_or_else(|e| e.into_inner());
    *g = false;
}

/// Files still waiting to be read: the same number the Sources card shows (`inbox::counts`).
fn queued_count(v: &Vault) -> i64 {
    crate::inbox::counts(v).map(|c| c.queued).unwrap_or(0)
}

fn letters(t: &str) -> usize {
    t.chars().filter(|c| c.is_alphanumeric()).count()
}

/// Read one queued file and decide where it goes. Returns false when the queue is empty.
fn process_one(s: &Shared, ai: Option<(&Ai, bool)>) -> Result<bool> {
    let v = &s.vault;
    let row: Option<(String, String, String, bool)> = v
        .conn()?
        .query_row("SELECT id, path, ext, explicit FROM candidates WHERE state = 'queued' AND attempts < 3 ORDER BY explicit DESC, found_at LIMIT 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    let Some((id, path, ext, explicit)) = row else { return Ok(false) };
    let queued = queued_count(v);
    let name = std::path::Path::new(&path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    set(s, |p| {
        p.phase = "reading".into();
        p.current = Some(name.clone());
        p.queued = queued;
    });
    v.conn()?.execute("UPDATE candidates SET attempts = attempts + 1 WHERE id = ?1", [&id])?;
    let outcome = read_candidate(s, &id, &path, &name, &ext, explicit, ai);
    if stopping(s) {
        // Locked while this file was read: it stays queued, and the attempt does not count.
        v.conn()?.execute("UPDATE candidates SET attempts = max(attempts - 1, 0) WHERE id = ?1 AND state = 'queued'", [&id])?;
        return Ok(false);
    }
    if let Err(e) = outcome {
        crate::diag::record("read", &e.to_string());
        v.conn()?.execute("UPDATE candidates SET state = 'error', reason = ?2 WHERE id = ?1", params![id, e.to_string()])?;
    }
    // The file just read has left the queue: count again, so the sidebar and the Sources card
    // (both "files still queued") agree while the worker waits or is paused.
    let queued = queued_count(v);
    set(s, |p| {
        p.done += 1;
        p.queued = queued;
    });
    (s.notify)(Event::Changed { what: "inbox" });
    Ok(true)
}

fn read_candidate(s: &Shared, id: &str, path: &str, name: &str, ext: &str, explicit: bool, ai: Option<(&Ai, bool)>) -> Result<()> {
    let v = &s.vault;
    let bytes = std::fs::read(path)?;
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let existing: Option<String> = v.conn()?.query_row("SELECT id FROM documents WHERE hash = ?1", [&hash], |r| r.get(0)).optional()?;
    if let Some(doc) = existing {
        v.conn()?.execute("UPDATE candidates SET state = 'duplicate', hash = ?2, doc_id = ?3, reason = 'already in the vault' WHERE id = ?1", params![id, hash, doc])?;
        return Ok(());
    }
    // The user deleted this file's document: a sweep does not offer it again. A file added by
    // hand (explicit) goes on as usual.
    if !explicit && crate::docs::was_deleted(&*v.conn()?, &hash)? {
        v.conn()?.execute("UPDATE candidates SET state = 'ignored', hash = ?2, reason = ?3 WHERE id = ?1", params![id, hash, crate::docs::DELETED_REASON])?;
        return Ok(());
    }
    let twin: Option<String> = v.conn()?.query_row("SELECT path FROM candidates WHERE hash = ?1 AND id <> ?2 AND state = 'pending'", params![hash, id], |r| r.get(0)).optional()?;
    if let Some(other) = twin {
        v.conn()?.execute("UPDATE candidates SET state = 'duplicate', hash = ?2, reason = ?3 WHERE id = ?1", params![id, hash, format!("same file as {other}")])?;
        return Ok(());
    }
    let mut ex = crate::extract::extract(&bytes, ext)?;
    if let Some((ai, true)) = ai {
        crate::extract::read_thin_photo(ai, ext, &mut ex);
    }
    let (score, kw_type) = crate::doctypes::keyword_guess(&ex.text);
    let n = letters(&ex.text);
    let mut guess = Guess {
        is_document: score >= 0.35,
        doc_type: kw_type.unwrap_or("other").into(),
        title: crate::docs::stem(name),
        confidence: f64::from(score),
        source: "keywords".into(),
        ..Default::default()
    };
    // Photos with almost no text and no document words skip the AI: they are not documents.
    let worth_ai = explicit || score >= 0.15 || n >= 40 || !crate::extract::IMAGE_EXTS.contains(&ext);
    if !worth_ai {
        store(v, id, &hash, &ex, score, &guess, "not_doc", Some("no text found"))?;
        return Ok(());
    }
    if let Some((ai, vision)) = ai {
        set(s, |p| p.phase = "understanding".into());
        let use_vision = vision && Ai::needs_vision(&ex.text, ex.method == "ocr");
        match ai.understand(name, &ex.text, &ex.page_images, use_vision) {
            Ok(g) => guess = g,
            // Cancelled by a lock: store nothing; the file stays queued.
            Err(_) if stopping(s) => return Ok(()),
            Err(e) => fail(s, &e),
        }
    }
    if !explicit && !guess.is_document {
        let why = if guess.source == "ai" { "the AI says this is not a document" } else { "no document words found" };
        store(v, id, &hash, &ex, score, &guess, "not_doc", Some(why))?;
        return Ok(());
    }
    store(v, id, &hash, &ex, score, &guess, "pending", None)?;
    let auto = setting_bool(v, "auto_import", false) && guess.source == "ai" && guess.confidence >= 0.85;
    if explicit || auto {
        let doc = crate::change::apply(v, &crate::change::Actor::System, crate::change::Change::ImportCandidate { id: id.into() })?;
        if let (Some(doc_id), Some((ai, _))) = (doc["doc_id"].as_str(), ai) {
            embed_doc(v, ai, doc_id)?;
        }
        (s.notify)(Event::Changed { what: "documents" });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn store(v: &Vault, id: &str, hash: &str, ex: &crate::extract::Extracted, score: f32, g: &Guess, state: &str, reason: Option<&str>) -> Result<()> {
    // Thumbnails of non-documents are not kept: there is no reason to store private photos.
    // Written under the index lock, so a delete of the same thumbnail cannot run in between
    // (`docs::delete` checks and deletes under the same lock).
    let conn = v.conn()?;
    let thumb = if state == "pending" { ex.thumb.as_deref().map(|t| v.blobs.put(t)).transpose()? } else { None };
    let text = if state == "pending" { ex.text.as_str() } else { "" };
    conn.execute(
        "UPDATE candidates SET state = ?2, hash = ?3, score = ?4, text = ?5, guess_json = ?6, thumb = ?7, reason = ?8, pages = ?9 WHERE id = ?1",
        params![id, state, hash, f64::from(score).max(g.confidence), text, serde_json::to_string(g)?, thumb, reason, ex.pages],
    )?;
    Ok(())
}

/// Documents added while the AI was off get understood later.
fn ai_one_document(s: &Shared, ai: Option<(&Ai, bool)>) -> Result<bool> {
    let Some((ai, vision)) = ai else { return Ok(false) };
    let v = &s.vault;
    let row: Option<(String, String, String)> = v.conn()?.query_row("SELECT id, file_name, ext FROM documents WHERE ai_state = 'pending' LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let Some((id, name, ext)) = row else { return Ok(false) };
    set(s, |p| {
        p.phase = "understanding".into();
        p.current = Some(name.clone());
    });
    let (blob, _, _, _) = crate::docs::blob_names(v, &id)?;
    let bytes = v.blobs.get(&blob)?;
    let detail = crate::docs::get(v, &id)?;
    let ex = crate::extract::extract(&bytes, &ext).ok();
    let from_image = ex.as_ref().is_some_and(|e| e.method == "ocr");
    let images = ex.map(|e| e.page_images).unwrap_or_default();
    match ai.understand(&name, &detail.text, &images, vision && Ai::needs_vision(&detail.text, from_image)) {
        Ok(g) => {
            crate::docs::apply_guess(v, &id, &g, None)?;
            embed_doc(v, ai, &id)?;
        }
        Err(_) if stopping(s) => return Ok(false),
        Err(e) => {
            crate::docs::set_ai_state(v, &id, "failed")?;
            fail(s, &e);
        }
    }
    (s.notify)(Event::Changed { what: "documents" });
    Ok(true)
}

fn embed_one(s: &Shared, ai: Option<(&Ai, bool)>) -> Result<bool> {
    let Some((ai, _)) = ai else { return Ok(false) };
    let id: Option<String> = s.vault.conn()?.query_row("SELECT id FROM documents WHERE embedding IS NULL AND ai_state <> 'pending' LIMIT 1", [], |r| r.get(0)).optional()?;
    let Some(id) = id else { return Ok(false) };
    set(s, |p| p.phase = "indexing".into());
    if embed_doc(&s.vault, ai, &id).is_err() && !stopping(s) {
        // Mark with an empty vector so a missing embed model does not loop forever.
        crate::docs::set_embedding(&s.vault, &id, &[])?;
    }
    Ok(true)
}

/// The vectors in the vault are from one embedding model. When the model changes (another
/// backend or another embedding model: other size, other space) every vector is dropped and the
/// worker embeds the documents again in the background (`embed_one`). Vaults from before this
/// key were embedded by Ollama: they keep their vectors when Ollama is still in use.
pub fn sync_embed_key(v: &Vault, ai: &Ai) -> Result<bool> {
    let key = ai.embed_key();
    let conn = v.conn()?;
    let old = crate::db::get_setting(&conn, "embed_key")?;
    let keep = match &old {
        Some(k) => *k == key,
        None => ai.backend() == crate::ai::Backend::Ollama,
    };
    if !keep {
        conn.execute("UPDATE documents SET embedding = NULL", [])?;
    }
    if old.as_deref() != Some(key.as_str()) {
        crate::db::set_setting(&conn, "embed_key", &key)?;
    }
    Ok(!keep)
}

pub fn embed_doc(v: &Vault, ai: &Ai, id: &str) -> Result<()> {
    let d = crate::docs::get(v, id)?;
    let label = crate::doctypes::get(&d.doc.doc_type).map(|t| t.label).unwrap_or("Document");
    let country = d.doc.country.as_deref().and_then(crate::countries::name).unwrap_or("");
    let fields: Vec<String> = d.fields.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    let text = format!(
        "{}. {label}. {country}. {} {}. Tags: {}. {} {}\n{}",
        d.doc.title,
        d.doc.holder.as_deref().unwrap_or(""),
        d.doc.issuer.as_deref().unwrap_or(""),
        d.doc.tags.join(", "),
        d.summary,
        fields.join("; "),
        d.text.chars().take(1500).collect::<String>()
    );
    let vec = ai.embed(&text, false)?;
    crate::docs::set_embedding(v, id, &vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared(v: &Arc<Vault>) -> Shared {
        Shared {
            vault: v.clone(),
            stop: Arc::new(AtomicBool::new(false)),
            paused: AtomicBool::new(false),
            sweep: AtomicBool::new(false),
            ai_changed: AtomicBool::new(false),
            wake: Mutex::new(false),
            cv: Condvar::new(),
            progress: Mutex::new(Progress::default()),
            notify: Arc::new(|_| {}),
        }
    }

    fn state_of(v: &Vault, path: &std::path::Path) -> (String, Option<String>) {
        v.conn().unwrap().query_row("SELECT state, reason FROM candidates WHERE path = ?1", [path.display().to_string()], |r| Ok((r.get(0).unwrap(), r.get(1).unwrap()))).unwrap()
    }

    #[test]
    fn a_deleted_file_is_not_offered_again_but_can_be_added_by_hand() {
        use crate::change::{apply, Actor, Change};
        let (_d, v) = crate::vault::test_vault();
        let v = Arc::new(v);
        let s = shared(&v);
        let src = tempfile::tempdir().unwrap();
        let body = "Electricity bill. Account number 5501234567. Amount due 129.46. Billing period, service address, due date. ".repeat(12);
        // Paths as the scanner stores them (macOS /var is /private/var; CI temp folders use short names).
        let root = crate::scan::dunce(src.path());
        let first = root.join("bill.txt");
        std::fs::write(&first, &body).unwrap();
        crate::scan::add_source(&v, &src.path().display().to_string()).unwrap();
        crate::scan::sweep(&v, &|| false, |_| {}).unwrap();
        while process_one(&s, None).unwrap() {}
        let cand: String = v.conn().unwrap().query_row("SELECT id FROM candidates WHERE path = ?1", [first.display().to_string()], |r| r.get(0)).unwrap();
        let doc = apply(&v, &Actor::User, Change::ImportCandidate { id: cand }).unwrap()["doc_id"].as_str().unwrap().to_string();
        apply(&v, &Actor::User, Change::DeleteDoc { id: doc }).unwrap();
        // Not back in "To review", and a copy of the same file found by a sweep is skipped too.
        assert_eq!(state_of(&v, &first), ("ignored".into(), Some(crate::docs::DELETED_REASON.into())));
        let copy = root.join("bill (copy).txt");
        std::fs::write(&copy, &body).unwrap();
        crate::scan::sweep(&v, &|| false, |_| {}).unwrap();
        while process_one(&s, None).unwrap() {}
        assert_eq!(state_of(&v, &first).0, "ignored");
        assert_eq!(state_of(&v, &copy), ("ignored".into(), Some(crate::docs::DELETED_REASON.into())));
        assert_eq!(crate::inbox::counts(&v).unwrap().pending, 0);
        // Added by hand (drop / Add files): it goes in, and is no longer remembered as deleted.
        crate::inbox::add_files(&v, &[copy.display().to_string()], &|| false).unwrap();
        while process_one(&s, None).unwrap() {}
        assert_eq!(state_of(&v, &copy).0, "imported");
        let hash = blake3::hash(body.as_bytes()).to_hex().to_string();
        assert!(!crate::docs::was_deleted(&v.conn().unwrap(), &hash).unwrap());
    }

    /// A fake Ollama: `/api/tags` lists the text model at once; any other request hangs for
    /// `hang` and then gets no answer.
    fn slow_ollama(hang: Duration) -> u16 {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut s = s;
                    let mut buf = [0u8; 4096];
                    let n = s.read(&mut buf).unwrap_or(0);
                    if String::from_utf8_lossy(&buf[..n]).starts_with("GET /api/tags") {
                        let body = r#"{"models":[{"name":"qwen3:8b"}]}"#;
                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    } else {
                        std::thread::sleep(hang);
                    }
                });
            }
        });
        port
    }

    /// Lock must not wait for an AI call: the worker's call is cancelled, so `stop` (the join
    /// that runs after "locked" is shown) returns in well under a second, not after the
    /// AI timeout. The file stays queued for the next unlock, with its attempt given back.
    #[test]
    fn stop_cancels_an_ai_call_in_flight() {
        let (_d, v) = crate::vault::test_vault();
        let v = Arc::new(v);
        let port = slow_ollama(Duration::from_secs(10));
        let cfg = AiConfig { url: format!("http://127.0.0.1:{port}"), backend: Some("ollama".into()), ..Default::default() };
        crate::db::set_setting(&v.conn().unwrap(), "ai", &serde_json::to_string(&cfg).unwrap()).unwrap();
        let src = tempfile::tempdir().unwrap();
        let p = src.path().join("letter.txt");
        std::fs::write(&p, "Dear tenant, the rent for the flat at 12 Example Road goes up next month. ".repeat(8)).unwrap();
        crate::scan::queue_path(&v, &p.display().to_string(), "txt", 10, 0, true).unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let tx = Mutex::new(tx);
        let jobs = Jobs::start(
            v.clone(),
            Arc::new(move |ev| {
                if let Event::Progress(p) = ev
                    && p.phase == "understanding"
                {
                    let _ = tx.lock().unwrap().send(());
                }
            }),
        );
        rx.recv_timeout(Duration::from_secs(20)).expect("the worker reached the AI call");
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        jobs.stop();
        println!("stop took {:?} with an AI call in flight", t.elapsed());
        assert!(t.elapsed() < Duration::from_secs(2), "stop waited {:?} for the AI call", t.elapsed());
        let (state, attempts): (String, i64) = v.conn().unwrap().query_row("SELECT state, attempts FROM candidates", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((state.as_str(), attempts), ("queued", 0));
    }

    #[test]
    fn a_new_embedding_model_clears_the_vectors_once() {
        let (_d, v) = crate::vault::test_vault();
        let a = crate::docs::insert_for_test(&v, "Passport of Jane", "passport");
        let b = crate::docs::insert_for_test(&v, "Water bill", "utility_bill");
        crate::docs::set_embedding(&v, &a, &[0.1; 768]).unwrap();
        crate::docs::set_embedding(&v, &b, &[0.2; 768]).unwrap();
        let vectors = || -> i64 { v.conn().unwrap().query_row("SELECT count(*) FROM documents WHERE embedding IS NOT NULL", [], |r| r.get(0)).unwrap() };
        let ollama = Ai::new(AiConfig { backend: Some("ollama".into()), ..Default::default() }).unwrap();
        let builtin = Ai::new(AiConfig { backend: Some("builtin".into()), ..Default::default() }).unwrap();
        // A vault from before the key, still on Ollama: its vectors stay.
        assert!(!sync_embed_key(&v, &ollama).unwrap());
        assert_eq!(vectors(), 2);
        // Switched to the built-in model: all vectors go, once; the worker embeds them again.
        assert!(sync_embed_key(&v, &builtin).unwrap());
        assert_eq!(vectors(), 0);
        crate::docs::set_embedding(&v, &a, &[0.3; 1024]).unwrap();
        assert!(!sync_embed_key(&v, &builtin).unwrap());
        assert_eq!(vectors(), 1);
        let empty: Vec<String> = v.conn().unwrap().prepare("SELECT id FROM documents WHERE embedding IS NULL").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(empty, vec![b.clone()], "left for the worker to embed again");
        // Another Ollama embedding model is another space too.
        assert!(sync_embed_key(&v, &Ai::new(AiConfig { backend: Some("ollama".into()), embed_model: "mxbai-embed-large".into(), ..Default::default() }).unwrap()).unwrap());
        assert_eq!(vectors(), 0);
    }

    #[test]
    fn the_worker_count_matches_the_inbox_count_after_each_file() {
        let (_d, v) = crate::vault::test_vault();
        let v = Arc::new(v);
        let src = tempfile::tempdir().unwrap();
        for name in ["a.txt", "b.txt", "c.txt"] {
            let p = src.path().join(name);
            std::fs::write(&p, format!("Utility bill for {name}, account 1234, amount due, billing period, service address. ").repeat(5)).unwrap();
            crate::scan::queue_path(&v, &p.display().to_string(), "txt", 10, 0, false).unwrap();
        }
        let s = shared(&v);
        assert!(process_one(&s, None).unwrap());
        let shown = s.progress.lock().unwrap().queued;
        assert_eq!(shown, crate::inbox::counts(&v).unwrap().queued);
        assert_eq!(shown, 2);
    }
}
