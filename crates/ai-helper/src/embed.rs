//! Embeddings with Qwen3-Embedding on candle (fastembed-rs), on the CPU, beside generation:
//! a search query gets its vector while a document is being read.

use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use candle_core::Device;
use dossier_ai_proto::{EmbedSpec, Op, Request, Response, Stats, Status};
use fastembed::Qwen3TextEmbedding;

pub fn run(rx: Receiver<Request>, status: Arc<Mutex<Status>>) {
    let mut loaded: Option<(EmbedSpec, Qwen3TextEmbedding)> = None;
    while let Ok(req) = rx.recv() {
        let id = req.id;
        match req.op {
            Op::Unload => {
                loaded = None;
                if let Ok(mut s) = status.lock() {
                    s.embed = None;
                }
            }
            Op::Embed { embed, texts } => {
                let t = std::time::Instant::now();
                let mut load_ms = 0;
                if loaded.as_ref().is_none_or(|(s, _)| s != &embed) {
                    loaded = None;
                    match Qwen3TextEmbedding::from_gguf(Path::new(&embed.gguf), Path::new(&embed.tokenizer), &Device::Cpu, embed.max_tokens) {
                        Ok(m) => {
                            loaded = Some((embed.clone(), m));
                            load_ms = t.elapsed().as_millis() as u64;
                        }
                        Err(e) => {
                            crate::send(&Response::fail(id, format!("could not load the embedding model: {e}")));
                            continue;
                        }
                    }
                    if let Ok(mut s) = status.lock() {
                        s.embed = Path::new(&embed.gguf).file_name().map(|f| f.to_string_lossy().into_owned());
                    }
                }
                let Some((_, m)) = &loaded else { continue };
                let t = std::time::Instant::now();
                crate::send(&match m.embed(&texts) {
                    Ok(vectors) => Response { id, ok: true, vectors, stats: Some(Stats { load_ms, gen_ms: t.elapsed().as_millis() as u64, ..Default::default() }), ..Default::default() },
                    Err(e) => Response::fail(id, format!("embedding failed: {e}")),
                });
            }
            _ => {}
        }
    }
}
