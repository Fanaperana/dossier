//! Generation and vision on llama.cpp: one model in memory at a time, one request at a time.

use std::ffi::CString;
use std::num::NonZeroU32;
use std::pin::pin;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use base64::Engine;
use dossier_ai_proto::{LlmSpec, Message, Op, Request, Response, Stats, Status};
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::{KvCacheType, LlamaContextParams};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::mtmd::{MtmdBitmap, MtmdContext, MtmdContextParams, MtmdInputText};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::data::LlamaTokenData;
use llama_cpp_2::token::data_array::LlamaTokenDataArray;
use llama_cpp_2::token::logit_bias::LlamaLogitBias;
use serde_json::Value;

use crate::prompt::{self, Style};

pub(crate) fn backend() -> &'static LlamaBackend {
    static B: OnceLock<LlamaBackend> = OnceLock::new();
    B.get_or_init(|| {
        let b = LlamaBackend::init().expect("llama.cpp backend");
        // llama.cpp logs go nowhere: they could echo prompt pieces. DOSSIER_AI_LOG=1 keeps them
        // on stderr, for debugging with test documents only.
        if std::env::var_os("DOSSIER_AI_LOG").is_none() {
            llama_cpp_2::send_logs_to_tracing(llama_cpp_2::LogOptions::default().with_logs_enabled(false));
        }
        b
    })
}

fn threads() -> i32 {
    std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4).min(8)
}

/// A loaded model with its context. Field order is drop order: the context and the vision
/// context go before the model they point into.
struct Loaded {
    ctx: LlamaContext<'static>,
    mtmd: Option<MtmdContext>,
    /// Boxed: `ctx` points into it, so its address must not move.
    model: Box<LlamaModel>,
    n_batch: u32,
    spec: LlmSpec,
    style: Style,
    name: String,
}

/// Load a model with `spec.gpu_layers` layers on the GPU (all when `None`). When the context
/// does not fit, the error starts with [`dossier_ai_proto::GPU_MEMORY`]: the app then starts a
/// new helper with fewer layers (a failed context leaks its KV buffer inside llama.cpp, so
/// trying again in the same process does not work).
fn load(spec: &LlmSpec) -> Result<Loaded, String> {
    load_with(spec, spec.gpu_layers.unwrap_or(999))
}

fn load_with(spec: &LlmSpec, gpu_layers: u32) -> Result<Loaded, String> {
    let b = backend();
    let mut params = pin!(LlamaModelParams::default().with_n_gpu_layers(gpu_layers));
    // MoE split (like llama.cpp `--n-cpu-moe N`): the expert weights of layers 0..N stay in RAM.
    // The pattern must outlive the load.
    let moe = spec.cpu_moe.filter(|&n| n > 0).map(|n| {
        let layers: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        CString::new(format!(r"blk\.({})\.ffn_(up|down|gate)_(ch|)exps", layers.join("|"))).expect("pattern")
    });
    if let Some(p) = &moe {
        params.as_mut().add_cpu_buft_override(p);
    }
    let model = LlamaModel::load_from_file(b, &spec.model, &params).map_err(|e| format!("could not load the model: {e}"))?;
    if model.vocab().tokenize(b"<|im_start|>", false, true).len() != 1 {
        return Err("this model is not a Qwen chat model (no <|im_start|> token)".into());
    }
    let template = model.meta_val_str("tokenizer.chat_template").unwrap_or_default();
    let style = Style::from_template(&template);
    let mtmd = match &spec.mmproj {
        Some(p) => {
            let mut mp = MtmdContextParams { use_gpu: gpu_layers > 0, print_timings: false, n_threads: threads(), media_marker: CString::new(prompt::MEDIA).expect("marker"), ..Default::default() };
            if let Some(n) = spec.image_max_tokens {
                mp.image_max_tokens = n as i32;
            }
            let m = MtmdContext::init_from_file(p, &model, &mp).map_err(|e| format!("could not load the vision projector: {e}"))?;
            if !m.support_vision() {
                return Err("the projector file does not read images".into());
            }
            Some(m)
        }
        None => None,
    };
    let model = Box::new(model);
    // The context (KV cache, compute buffers) comes after the vision projector: a projector
    // that does not fit aborts inside llama.cpp, a context that does not fit is an error, so
    // the fit loop above can try again with fewer layers on the GPU.
    // Bigger batches for MoE with experts in RAM (each batch streams the experts once).
    let n_batch: u32 = std::env::var("DOSSIER_AI_BATCH").ok().and_then(|v| v.parse().ok()).unwrap_or(if spec.cpu_moe.is_some() { 2048 } else { 256 });
    let cp = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(spec.n_ctx.max(2048)))
        .with_n_batch(n_batch)
        .with_n_ubatch(n_batch)
        .with_n_threads(threads())
        .with_n_threads_batch(threads())
        // An 8-bit KV cache: half the memory of f16, no measurable loss on these tasks.
        .with_type_k(KvCacheType::Q8_0)
        .with_type_v(KvCacheType::Q8_0);
    let ctx = model.new_context(b, cp).map_err(|e| format!("{} ({gpu_layers} layers on the GPU): {e}", dossier_ai_proto::GPU_MEMORY))?;
    // SAFETY: `ctx` borrows `*model`, which is boxed (a stable address) and outlives it: both
    // live in `Loaded`, where `ctx` is declared (and so dropped) before `model`, and neither
    // is moved out on its own.
    let ctx: LlamaContext<'static> = unsafe { std::mem::transmute::<LlamaContext<'_>, LlamaContext<'static>>(ctx) };
    let name = std::path::Path::new(&spec.model).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Loaded { ctx, mtmd, model, n_batch, spec: spec.clone(), style, name })
}

pub fn run(rx: Receiver<Request>, status: Arc<Mutex<Status>>) {
    let mut loaded: Option<Loaded> = None;
    let set_status = |l: &Option<Loaded>| {
        if let Ok(mut s) = status.lock() {
            s.llm = l.as_ref().map(|l| l.name.clone());
            s.vision = l.as_ref().is_some_and(|l| l.mtmd.is_some());
        }
    };
    while let Ok(req) = rx.recv() {
        let id = req.id;
        match req.op {
            Op::Unload => {
                loaded = None;
                set_status(&loaded);
                crate::send(&Response { id, ok: true, ..Default::default() });
            }
            Op::Load { llm } => {
                let r = ensure(&mut loaded, &llm);
                set_status(&loaded);
                crate::send(&match r {
                    Ok(ms) => Response { id, ok: true, stats: Some(Stats { load_ms: ms, ..Default::default() }), ..Default::default() },
                    Err(e) => Response::fail(id, e),
                });
            }
            Op::Generate { llm, messages, tools, schema, max_tokens, temperature } => {
                let r = ensure(&mut loaded, &llm).and_then(|load_ms| {
                    set_status(&loaded);
                    let l = loaded.as_mut().ok_or("no model")?;
                    generate(l, id, &messages, tools.as_ref(), schema.as_ref(), max_tokens, temperature).map(|mut r| {
                        if let Some(s) = r.stats.as_mut() {
                            s.load_ms = load_ms;
                        }
                        r
                    })
                });
                crate::send(&r.unwrap_or_else(|e| Response::fail(id, e)));
            }
            _ => {}
        }
    }
}

/// Load `spec` unless it is loaded already. Returns the load time in ms (0 when loaded).
fn ensure(loaded: &mut Option<Loaded>, spec: &LlmSpec) -> Result<u64, String> {
    if loaded.as_ref().is_some_and(|l| &l.spec == spec) {
        return Ok(0);
    }
    // Free the old model first: two 8B models do not fit together on most GPUs.
    *loaded = None;
    let t = Instant::now();
    *loaded = Some(load(spec)?);
    Ok(t.elapsed().as_millis() as u64)
}

/// Decode an image here, in Rust (JPEG, PNG, WebP), into RGB pixels for the projector. Not
/// through mtmd's own file helper: when its decoder fails it tries the bytes as video and
/// starts `ffprobe` from PATH with them.
fn bitmap(bytes: &[u8]) -> Result<MtmdBitmap, String> {
    let img = image::load_from_memory(bytes).map_err(|_| "an image could not be decoded".to_string())?;
    // The projector shrinks images to its token budget (1024 tokens is about 1024 x 1024
    // pixels); a 4000-pixel phone photo is made smaller here first, which needs far less memory.
    let img = if img.width().max(img.height()) > 2048 { img.resize(2048, 2048, image::imageops::FilterType::Triangle) } else { img };
    let rgb = img.to_rgb8();
    MtmdBitmap::from_image_data(rgb.width(), rgb.height(), rgb.as_raw()).map_err(|e| format!("an image could not be prepared: {e}"))
}

fn cancelled(id: u64) -> bool {
    let c = crate::CANCEL.load(Ordering::SeqCst);
    c == id || c == u64::MAX
}

fn generate(l: &mut Loaded, id: u64, messages: &[Message], tools: Option<&Value>, schema: Option<&Value>, max_tokens: u32, temperature: f32) -> Result<Response, String> {
    let t0 = Instant::now();
    let text = prompt::render(messages, tools, l.style);
    let images: Vec<Vec<u8>> = messages
        .iter()
        .flat_map(|m| m.images.iter())
        .map(|b| base64::engine::general_purpose::STANDARD.decode(b).map_err(|_| "an image is not valid base64".to_string()))
        .collect::<Result<_, _>>()?;
    let n_ctx = l.spec.n_ctx.max(2048);
    let n_batch = l.n_batch;
    let ctx = &mut l.ctx;
    ctx.clear_kv_cache();
    let vocab = l.model.vocab();

    let (mut n_past, prompt_tokens) = if images.is_empty() {
        let toks = vocab.tokenize(text.as_bytes(), false, true);
        if toks.len() as u32 + 16 > n_ctx {
            return Err(format!("the request is too long for the model ({} tokens, room for {n_ctx})", toks.len()));
        }
        let mut batch = LlamaBatch::new(n_batch as usize, 1);
        let mut n_past = 0i32;
        for (ci, chunk) in toks.chunks(n_batch as usize).enumerate() {
            batch.clear();
            let last_chunk = (ci + 1) * n_batch as usize >= toks.len();
            for (i, t) in chunk.iter().enumerate() {
                batch.add(*t, n_past, &[0], last_chunk && i == chunk.len() - 1).map_err(|e| e.to_string())?;
                n_past += 1;
            }
            ctx.decode(&mut batch).map_err(|e| format!("the model failed on the prompt: {e}"))?;
            if cancelled(id) {
                return Err("cancelled".into());
            }
        }
        (n_past, toks.len() as u32)
    } else {
        let mtmd = l.mtmd.as_mut().ok_or("this model cannot read images (no vision projector)")?;
        let bitmaps: Vec<MtmdBitmap> = images.iter().map(|b| bitmap(b)).collect::<Result<_, _>>()?;
        let refs: Vec<&MtmdBitmap> = bitmaps.iter().collect();
        let chunks = mtmd.tokenize(MtmdInputText { text, add_special: false, parse_special: true }, &refs).map_err(|e| format!("could not prepare the image: {e}"))?;
        let total = chunks.total_positions();
        if total as u32 + 16 > n_ctx {
            return Err(format!("the request is too long for the model ({total} positions, room for {n_ctx})"));
        }
        let n_past = chunks.eval_chunks(mtmd, ctx, 0, 0, n_batch as i32, true).map_err(|e| format!("the model failed on the image: {e}"))?;
        (n_past, chunks.total_tokens() as u32)
    };
    let prompt_ms = t0.elapsed().as_millis() as u64;

    // Sampler: no thinking (an opened <think> block is banned), JSON when a schema is given,
    // greedy at temperature 0 (repeatable benchmarks), else Qwen's non-thinking settings.
    let mut chain = Vec::new();
    if let [t] = vocab.tokenize(b"<think>", false, true).as_slice() {
        chain.push(LlamaSampler::logit_bias(vocab.n_tokens(), &[LlamaLogitBias::new(*t, f32::NEG_INFINITY)]));
    }
    // The JSON grammar is checked on the sampled token only, and applied to the whole
    // vocabulary just when that token breaks it (as llama.cpp's own sampler does): applying
    // it to 150k tokens at every step made writing three times slower.
    let mut grammar = match schema {
        Some(s) => {
            let g = llama_cpp_2::json_schema_to_grammar(&s.to_string()).map_err(|e| format!("bad JSON schema: {e}"))?;
            Some(LlamaSampler::grammar(&l.model, &g, "root").map_err(|e| format!("bad grammar: {e}"))?)
        }
        None => None,
    };
    if temperature <= 0.0 {
        chain.push(LlamaSampler::greedy());
    } else {
        chain.extend([LlamaSampler::top_k(20), LlamaSampler::top_p(0.8, 1), LlamaSampler::temp(temperature), LlamaSampler::dist(42)]);
    }
    let mut sampler = LlamaSampler::chain_simple(chain);

    let t1 = Instant::now();
    let mut batch = LlamaBatch::new(1, 1);
    let mut bytes: Vec<u8> = Vec::new();
    let mut gen_tokens = 0u32;
    while gen_tokens < max_tokens {
        if cancelled(id) {
            return Err("cancelled".into());
        }
        let mut tok = sampler.sample(ctx, -1);
        if let Some(g) = grammar.as_mut() {
            let mut one = LlamaTokenDataArray::new(vec![LlamaTokenData::new(tok, 1.0, 0.0)], false);
            g.apply(&mut one);
            if one.data[0].logit() == f32::NEG_INFINITY {
                let mut all = ctx.token_data_array_ith(-1);
                g.apply(&mut all);
                sampler.apply(&mut all);
                tok = all.selected_token().ok_or("no token fits the answer format")?;
            }
            g.accept(tok);
        }
        gen_tokens += 1;
        if vocab.is_eog(tok) {
            break;
        }
        bytes.extend(vocab.token_to_piece(tok, true, None));
        if n_past as u32 + 2 >= n_ctx {
            break;
        }
        batch.clear();
        batch.add(tok, n_past, &[0], true).map_err(|e| e.to_string())?;
        n_past += 1;
        ctx.decode(&mut batch).map_err(|e| format!("the model failed while writing: {e}"))?;
    }
    let out = String::from_utf8_lossy(&bytes).into_owned();
    let stats = Stats { prompt_tokens, gen_tokens, load_ms: 0, prompt_ms, gen_ms: t1.elapsed().as_millis() as u64 };
    let (content, tool_calls) = if tools.is_some() { dossier_ai_proto::parse_tool_calls(&out) } else { (out.trim().to_string(), vec![]) };
    Ok(Response { id, ok: true, content, tool_calls, stats: Some(stats), ..Default::default() })
}
