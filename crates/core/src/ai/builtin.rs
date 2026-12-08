//! The built-in AI: the `dossier-ai` helper process (see `crates/ai-helper`), started on the
//! first AI call and spoken to over its stdin/stdout. It gets only the text and images of the
//! job, never a key. If it crashes, the call fails and the next call starts a new one. Locking
//! the vault ends it (`stop`), which frees all model memory, and an AI call cancelled by a lock
//! ends it at once rather than letting it finish with document text in memory.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dossier_ai_proto::{Op, Request, Response};

use crate::error::{Error, Result};

/// What every built-in AI error says when the helper program is missing.
/// The start of the error when the helper exits during a call.
pub const CRASHED: &str = "the built-in AI stopped";
pub const NO_HELPER: &str = "The built-in AI program (dossier-ai) is missing. Reinstall Dossier, or use your own Ollama in Settings.";

struct Proc {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    waiting: Arc<Mutex<HashMap<u64, Sender<Response>>>>,
    /// Cleared by the reader when the helper's stdout closes (it exited or crashed).
    alive: Arc<AtomicBool>,
}

static HELPER: Mutex<Option<Arc<Proc>>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The helper program: `DOSSIER_AI_HELPER`, else next to the app (`dossier-ai[.exe]`, also with
/// the Tauri sidecar's target-triple suffix), else this checkout's build output (development).
pub fn helper_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DOSSIER_AI_HELPER").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let exe = std::env::consts::EXE_SUFFIX;
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        candidates.push(dir.join(format!("dossier-ai{exe}")));
        if let Some(t) = target_triple() {
            candidates.push(dir.join(format!("dossier-ai-{t}{exe}")));
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    for t in [&["ai", "release"][..], &["release"][..]] {
        candidates.push(t.iter().fold(root.join("target"), |p, s| p.join(s)).join(format!("dossier-ai{exe}")));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn target_triple() -> Option<&'static str> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some("x86_64-pc-windows-msvc")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("aarch64-apple-darwin")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("x86_64-apple-darwin")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("x86_64-unknown-linux-gnu")
    } else {
        None
    }
}

fn start() -> Result<Arc<Proc>> {
    let path = helper_path().ok_or_else(|| Error::Ai(NO_HELPER.into()))?;
    let mut cmd = Command::new(&path);
    // The helper's stderr is dropped: llama.cpp messages are not for users. DOSSIER_AI_DEBUG=1
    // shows them (benchmarks with test documents only).
    let stderr = if std::env::var_os("DOSSIER_AI_DEBUG").is_some() { Stdio::inherit() } else { Stdio::null() };
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(stderr);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window for the helper.
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| Error::Ai(format!("could not start the built-in AI: {e}")))?;
    let stdin = child.stdin.take().ok_or_else(|| Error::Ai("could not talk to the built-in AI".into()))?;
    let stdout = child.stdout.take().ok_or_else(|| Error::Ai("could not talk to the built-in AI".into()))?;
    let waiting: Arc<Mutex<HashMap<u64, Sender<Response>>>> = Arc::default();
    let alive = Arc::new(AtomicBool::new(true));
    let (w, a) = (waiting.clone(), alive.clone());
    std::thread::Builder::new().name("dossier-ai-reader".into()).spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            let Ok(r) = serde_json::from_str::<Response>(&line) else { continue };
            if let Some(tx) = w.lock().ok().and_then(|mut w| w.remove(&r.id)) {
                let _ = tx.send(r);
            }
        }
        // Exited or crashed: every waiting call gets "stopped" (its sender is dropped).
        a.store(false, Ordering::SeqCst);
        if let Ok(mut w) = w.lock() {
            w.clear();
        }
    })?;
    Ok(Arc::new(Proc { child: Mutex::new(child), stdin: Mutex::new(stdin), waiting, alive }))
}

/// The running helper, started if needed (again after a crash).
fn proc() -> Result<Arc<Proc>> {
    let mut h = HELPER.lock().map_err(|_| Error::Ai("the built-in AI is unavailable".into()))?;
    if let Some(p) = h.as_ref().filter(|p| p.alive.load(Ordering::SeqCst)) {
        return Ok(p.clone());
    }
    if let Some(old) = h.take() {
        kill(&old);
    }
    let p = start()?;
    *h = Some(p.clone());
    Ok(p)
}

fn kill(p: &Proc) {
    p.alive.store(false, Ordering::SeqCst);
    if let Ok(mut c) = p.child.lock() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// End the helper and free all its memory (models, document text of a call in flight).
/// The next AI call starts a new one. Called when the vault locks.
pub fn stop() {
    let old = HELPER.lock().ok().and_then(|mut h| h.take());
    if let Some(p) = old {
        kill(&p);
    }
}

/// Is a helper running now?
pub fn running() -> bool {
    HELPER.lock().ok().and_then(|h| h.as_ref().map(|p| p.alive.load(Ordering::SeqCst))).unwrap_or(false)
}

/// Send one request and wait for its answer. When `cancel` is raised the helper is ended
/// (locking: its memory holds the job's text) and [`super::CANCELLED`] is returned.
pub fn call(op: Op, cancel: Option<&AtomicBool>, timeout: Duration) -> Result<Response> {
    if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
        return Err(Error::Ai(super::CANCELLED.into()));
    }
    let p = proc()?;
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let (tx, rx) = channel();
    p.waiting.lock().map_err(|_| Error::Ai("the built-in AI is unavailable".into()))?.insert(id, tx);
    let line = serde_json::to_string(&Request { id, op })?;
    let sent = p.stdin.lock().map_err(|_| std::io::Error::other("lock")).and_then(|mut s| {
        s.write_all(line.as_bytes())?;
        s.write_all(b"\n")?;
        s.flush()
    });
    if sent.is_err() {
        kill(&p);
        return Err(Error::Ai("the built-in AI stopped; it restarts on the next try".into()));
    }
    let start = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(r) if r.ok => return Ok(r),
            Ok(r) => return Err(Error::Ai(r.error.unwrap_or_else(|| "the built-in AI failed".into()))),
            Err(RecvTimeoutError::Disconnected) => return Err(Error::Ai(format!("{CRASHED} (out of memory or a crash); it restarts on the next try"))),
            Err(RecvTimeoutError::Timeout) => {
                if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
                    stop();
                    return Err(Error::Ai(super::CANCELLED.into()));
                }
                if start.elapsed() > timeout {
                    if let Ok(mut w) = p.waiting.lock() {
                        w.remove(&id);
                    }
                    let _ = send_only(&p, Op::Cancel { target: id });
                    return Err(Error::Ai(format!("the built-in AI did not answer within {} s", timeout.as_secs())));
                }
            }
        }
    }
}

fn send_only(p: &Proc, op: Op) -> std::io::Result<()> {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let line = serde_json::to_string(&Request { id, op }).map_err(std::io::Error::other)?;
    let mut s = p.stdin.lock().map_err(|_| std::io::Error::other("lock"))?;
    s.write_all(line.as_bytes())?;
    s.write_all(b"\n")?;
    s.flush()
}
