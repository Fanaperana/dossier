//! Embeddings with Qwen3-Embedding, on their own thread beside generation, so a search query
//! gets its vector while a document is being read. Two runtimes for the same GGUF file:
//! - llama.cpp (`engine: "llama"`): on the GPU when this helper has one. Last-token pooling,
//!   as the model was trained.
//! - candle (fastembed-rs, `engine: "candle"`): pure Rust on the CPU, the fallback for CPU builds.
//!
//! The two give close but not equal vectors (other kernels, other rounding): the app keys the
//! stored vectors by runtime and embeds again after a switch.

use std::num::NonZeroU32;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use candle_core::Device;
use dossier_ai_proto::{EMBED_LLAMA, EmbedSpec, Op, Request, Response, Stats, Status};
use fastembed::Qwen3TextEmbedding;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::token::LlamaToken;

/// Qwen3-Embedding on llama.cpp. Field order is drop order: the context before its model.
pub struct LlamaEmbed {
    ctx: LlamaContext<'static>,
    /// Boxed: `ctx` points into it.
    model: Box<LlamaModel>,
    /// `<|endoftext|>`: the token whose last hidden state is the embedding.
    eos: LlamaToken,
    max_tokens: usize,
}

impl LlamaEmbed {
    pub fn load(gguf: &str, max_tokens: usize, gpu_layers: u32) -> Result<LlamaEmbed, String> {
        let b = crate::llm::backend();
        let params = LlamaModelParams::default().with_n_gpu_layers(gpu_layers);
        let model = LlamaModel::load_from_file(b, gguf, &params).map_err(|e| format!("could not load the embedding model: {e}"))?;
        let eos = match model.vocab().tokenize(b"<|endoftext|>", false, true).as_slice() {
            [t] => *t,
            _ => return Err("this embedding model is not a Qwen3 model (no <|endoftext|> token)".into()),
        };
        let model = Box::new(model);
        let n = max_tokens.max(64) as u32;
        // One text per batch, all its tokens in one micro-batch (pooling needs the whole sequence).
        let cp = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n))
            .with_n_batch(n)
            .with_n_ubatch(n)
            .with_n_seq_max(1)
            .with_embeddings(true)
            .with_pooling_type(LlamaPoolingType::Last)
            .with_n_threads(threads())
            .with_n_threads_batch(threads());
        let ctx = model.new_context(b, cp).map_err(|e| format!("{} (embedding model): {e}", dossier_ai_proto::GPU_MEMORY))?;
        // SAFETY: as in `llm::load_with`: `ctx` borrows the boxed model (stable address), both
        // live in this struct, and `ctx` is declared first, so it is dropped first.
        let ctx: LlamaContext<'static> = unsafe { std::mem::transmute::<LlamaContext<'_>, LlamaContext<'static>>(ctx) };
        Ok(LlamaEmbed { ctx, model, eos, max_tokens: n as usize })
    }

    /// The token ids of a text as the model was trained: the text, then `<|endoftext|>`
    /// (Qwen3-Embedding's tokenizer appends it), cut to the context.
    fn tokens(&self, text: &str) -> Vec<LlamaToken> {
        let mut toks = self.model.vocab().tokenize(text.as_bytes(), false, false);
        toks.truncate(self.max_tokens - 1);
        toks.push(self.eos);
        toks
    }

    pub fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        let mut out = Vec::with_capacity(texts.len());
        let mut batch = LlamaBatch::new(self.max_tokens, 1);
        for t in texts {
            let toks = self.tokens(t);
            self.ctx.clear_kv_cache();
            batch.clear();
            let last = toks.len() - 1;
            for (i, tok) in toks.iter().enumerate() {
                batch.add(*tok, i as i32, &[0], i == last).map_err(|e| e.to_string())?;
            }
            self.ctx.decode(&mut batch).map_err(|e| format!("embedding failed: {e}"))?;
            let v = self.ctx.embeddings_seq_ith(0).map_err(|e| format!("embedding failed: {e}"))?;
            out.push(normalized(v));
        }
        Ok(out)
    }
}

fn threads() -> i32 {
    std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4).min(8)
}

fn normalized(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter().map(|x| x / n).collect()
}

enum Embedder {
    Llama(LlamaEmbed),
    Candle(Box<Qwen3TextEmbedding>),
}

impl Embedder {
    fn load(spec: &EmbedSpec) -> Result<Embedder, String> {
        if spec.engine == EMBED_LLAMA {
            return LlamaEmbed::load(&spec.gguf, spec.max_tokens, spec.gpu_layers.unwrap_or(999)).map(Embedder::Llama);
        }
        Qwen3TextEmbedding::from_gguf(Path::new(&spec.gguf), Path::new(&spec.tokenizer), &Device::Cpu, spec.max_tokens).map(|m| Embedder::Candle(Box::new(m))).map_err(|e| format!("could not load the embedding model: {e}"))
    }

    fn embed(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        match self {
            Embedder::Llama(m) => m.embed(texts),
            Embedder::Candle(m) => m.embed(texts).map_err(|e| format!("embedding failed: {e}")),
        }
    }
}

pub fn run(rx: Receiver<Request>, status: Arc<Mutex<Status>>) {
    let mut loaded: Option<(EmbedSpec, Embedder)> = None;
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
                    match Embedder::load(&embed) {
                        Ok(m) => {
                            loaded = Some((embed.clone(), m));
                            load_ms = t.elapsed().as_millis() as u64;
                        }
                        Err(e) => {
                            crate::send(&Response::fail(id, e));
                            continue;
                        }
                    }
                    if let Ok(mut s) = status.lock() {
                        s.embed = Path::new(&embed.gguf).file_name().map(|f| format!("{} ({})", f.to_string_lossy(), if embed.engine == EMBED_LLAMA { "llama.cpp" } else { "candle" }));
                    }
                }
                let Some((_, m)) = loaded.as_mut() else { continue };
                let t = std::time::Instant::now();
                crate::send(&match m.embed(&texts) {
                    Ok(vectors) => Response { id, ok: true, vectors, stats: Some(Stats { load_ms, gen_ms: t.elapsed().as_millis() as u64, ..Default::default() }), ..Default::default() },
                    Err(e) => Response::fail(id, e),
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The installed Qwen3-Embedding files (the app's models folder), if any: these tests need
    /// the real model and skip without it (CI).
    fn model_files() -> Option<(String, String)> {
        let dir = std::env::var_os("DOSSIER_MODELS_DIR").map(std::path::PathBuf::from).or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("io.sparsecore.dossier").join("models")))?;
        let d = dir.join("qwen3-embedding-0.6b");
        let (g, t) = (d.join("Qwen3-Embedding-0.6B-Q8_0.gguf"), d.join("tokenizer.json"));
        (g.is_file() && t.is_file()).then(|| (g.display().to_string(), t.display().to_string()))
    }

    fn cos(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| x * y).sum()
    }

    #[test]
    fn llama_and_candle_give_nearly_the_same_vectors() {
        let Some((gguf, tok)) = model_files() else {
            eprintln!("skipped: Qwen3-Embedding is not installed");
            return;
        };
        let texts: Vec<String> = ["Passport of the United States, expires 2031-03-14", "บัตรประจำตัวประชาชน", "PG&E electricity bill, amount due $129.46"].iter().map(|s| s.to_string()).collect();
        let mut l = LlamaEmbed::load(&gguf, 1024, 999).unwrap();
        let lv = l.embed(&texts).unwrap();
        let c = Qwen3TextEmbedding::from_gguf(Path::new(&gguf), Path::new(&tok), &Device::Cpu, 1024).unwrap();
        let cv = c.embed(&texts).unwrap();
        for (a, b) in lv.iter().zip(&cv) {
            assert_eq!(a.len(), b.len());
            let c = cos(a, b);
            assert!(c > 0.97, "llama.cpp and candle vectors differ: cosine {c}");
        }
        // And they still separate the texts.
        assert!(cos(&lv[0], &lv[2]) < 0.9);
    }
}
