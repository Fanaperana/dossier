//! `dossier-ai`: Dossier's local AI helper. Runs all model inference in its own process, so a
//! crash or an out-of-memory in llama.cpp never takes the app down, and locking the vault can
//! free every byte of model memory by ending the process.
//!
//! Protocol: JSON lines on stdin/stdout (`dossier-ai-proto`). No network code: models are GGUF
//! files the app downloaded and verified. Nothing is written to disk. Errors on stderr never
//! hold document text.

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use dossier_ai_proto::{Op, Request, Response, Status};

mod embed;
mod llm;
mod prompt;

/// The id of the generation to stop at its next token (0: none).
pub static CANCEL: AtomicU64 = AtomicU64::new(0);

/// What this build runs on.
pub const BACKEND: &str = if cfg!(feature = "cuda") {
    "cuda"
} else if cfg!(feature = "vulkan") {
    "vulkan"
} else if cfg!(feature = "metal") {
    "metal"
} else {
    "cpu"
};

static OUT: Mutex<()> = Mutex::new(());

/// Write one response line.
pub fn send(r: &Response) {
    let Ok(line) = serde_json::to_string(r) else { return };
    let _g = OUT.lock();
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// The compute devices llama.cpp sees in this build (GPUs with their memory), for the app's
/// "does this model fit" hints.
fn devices() -> Vec<dossier_ai_proto::Device> {
    let _ = llm::backend();
    llama_cpp_2::list_llama_ggml_backend_devices()
        .into_iter()
        .map(|d| dossier_ai_proto::Device {
            name: d.name,
            description: d.description,
            backend: d.backend,
            memory_total: d.memory_total as u64,
            memory_free: d.memory_free as u64,
            kind: format!("{:?}", d.device_type).to_lowercase(),
        })
        .collect()
}

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("dossier-ai {} ({BACKEND})", env!("CARGO_PKG_VERSION"));
        return;
    }
    if std::env::args().any(|a| a == "--devices") {
        println!("{}", serde_json::to_string(&devices()).unwrap_or_else(|_| "[]".into()));
        return;
    }
    let status = Arc::new(Mutex::new(Status { backend: BACKEND.into(), version: env!("CARGO_PKG_VERSION").into(), ..Default::default() }));
    let (llm_tx, llm_rx): (Sender<Request>, Receiver<Request>) = channel();
    let (emb_tx, emb_rx): (Sender<Request>, Receiver<Request>) = channel();
    let st = status.clone();
    let llm_thread = std::thread::Builder::new().name("llm".into()).stack_size(16 << 20).spawn(move || llm::run(llm_rx, st)).expect("llm thread");
    let st = status.clone();
    let emb_thread = std::thread::Builder::new().name("embed".into()).spawn(move || embed::run(emb_rx, st)).expect("embed thread");

    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let req: Request = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                // The id is unknown when the line does not parse; 0 marks it.
                send(&Response::fail(0, format!("bad request: {e}")));
                continue;
            }
        };
        match &req.op {
            Op::Cancel { target } => {
                CANCEL.store(*target, Ordering::SeqCst);
                send(&Response { id: req.id, ok: true, ..Default::default() });
            }
            Op::Status => {
                let s = status.lock().map(|s| s.clone()).unwrap_or_default();
                send(&Response { id: req.id, ok: true, status: Some(s), ..Default::default() });
            }
            Op::Embed { .. } => {
                let _ = emb_tx.send(req);
            }
            Op::Unload => {
                // Both workers drop their models; the reply comes from the generation worker.
                let _ = emb_tx.send(Request { id: 0, op: Op::Unload });
                let _ = llm_tx.send(req);
            }
            Op::Load { .. } | Op::Generate { .. } => {
                let _ = llm_tx.send(req);
            }
        }
    }
    // stdin closed: the app is gone (or locked the vault). Exit at once: the system frees all
    // memory, GPU included; tearing llama.cpp down piece by piece is slower and can abort.
    CANCEL.store(u64::MAX, Ordering::SeqCst);
    drop((llm_tx, emb_tx, llm_thread, emb_thread));
    std::process::exit(0);
}
