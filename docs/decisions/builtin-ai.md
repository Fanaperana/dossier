# Decision: built-in local AI instead of Ollama

Date: 2026-12-07. Status: accepted (stage 1; stage 2 is packaging and the Settings UI).

## Context

Dossier needed Ollama installed and running, with three models pulled by hand. That is the hardest step of
the install, and on the development PC Ollama is now broken ("llama-server binary not found"), which made
the app's AI unusable. Users should get the AI with one download inside the app, and nothing may leave the PC.

## Options

| Option | For | Against |
| --- | --- | --- |
| Keep Ollama only | No work | Separate install; breaks on its own updates (as here) |
| llama.cpp inside the app process | One process | A crash or out-of-memory in C++ takes the app (and the open vault) down; memory is only freed at exit |
| **llama.cpp in a helper process (`dossier-ai`)** | A crash costs one AI call; ending the process frees all model memory at lock; the helper never sees keys | One more binary to ship (sidecar) |
| ONNX Runtime | Mature | No GGUF, no Qwen3-VL vision path in Rust |

Chosen: the helper process, with Ollama kept as "Use my own Ollama".

## Design

- `crates/ai-helper` (`dossier-ai`): llama.cpp through `llama-cpp-2` 0.1.161 with `mtmd` for images;
  Qwen3-Embedding 0.6B through fastembed-rs 7.8 (`qwen3-text`, candle, CPU) for embeddings. JSON lines on
  stdin/stdout (`crates/ai-proto`): `load`, `generate` (images in user messages = the vision call; `schema`
  for JSON answers; `tools` for the assistant), `embed`, `cancel`, `status`, `unload`. Generation and
  embedding run on two threads, so a search query is embedded while a document is read.
- No network code. Images are decoded in Rust (`image` crate): mtmd's own file helper falls back to
  starting `ffprobe` from PATH with the bytes when its decoder fails, which was seen in testing.
- Prompts: ChatML written like the models' own templates; tool calls in the JSON style (Qwen3, Qwen3-VL)
  or the XML style (Qwen3.5+), read from the GGUF template; thinking models get an empty think block and
  `<think>` is banned.
- JSON answers: the schema becomes a llama.cpp grammar, checked on the sampled token and applied to the
  whole vocabulary only when that token breaks it (as llama.cpp's own sampler does). Applying it at every
  step made writing 2.3x slower (23 vs 53 tokens/s).
- Core: `Ai` has two backends, `Builtin` and `Ollama`, behind the same calls (`complete`, `chat`,
  `vision_json`, `embed`). Settings `ai.backend`: `builtin`, `ollama`, or unset = built-in when its models
  are installed, else Ollama. Per role: `vision_id`, `brain_id`, `embed_id`.
- Lock: the cancel flag ends the helper within 100 ms when a call is in flight, and the session teardown
  ends it (SPEC S7). A crash: the call fails, the next call starts a new helper.
- GPU fitting: a model whose context does not fit returns `not enough GPU memory`; the core starts a new
  helper with fewer GPU layers (30, 24, 18, ...) and remembers the count for the run. In-process retries do
  not work: a failed context leaks its KV buffer inside llama.cpp. A crash is retried once as it was before
  it counts as "does not fit".
- Models: `crates/core/src/ai/models.json` pins repository, commit, exact size and SHA-256 per file.
  Downloads go to `https://huggingface.co/<repo>/resolve/<commit>/<file>`; every redirect hop must stay on
  `huggingface.co`, `*.huggingface.co` or `*.hf.co` (the files are served from `cas-bridge.xethub.hf.co`);
  `.part` files resume with HTTP ranges; a file that fails its size or hash check is removed (SPEC N2).
  Import copies and checks a file; link checks it and uses it where it is (for the 22 GB MoE on another
  drive). Models live in `<local app data>/io.sparsecore.dossier/models`, never in a vault.
- Embeddings: vectors carry the key of their model (`builtin:qwen3-embedding-0.6b`,
  `ollama:nomic-embed-text`). When the key changes, all vectors are cleared once and the worker embeds again
  in the background (test `a_new_embedding_model_clears_the_vectors_once`). Qwen3 queries get the model's
  instruction prefix; semantic cut-offs are per model (`Ai::semantic_cut`).

## Measurements

PC: Windows 11, RTX 3060 12 GB, 64 GB RAM, helper built with `--features cuda` (CUDA 13.1, arch 86).

**GPU memory.** CUDA reported 11.2 GB free, but allocations failed past about 7.3 GB in total (other
programs and Windows keep the rest). Qwen3-VL 8B Q4_K_M (4.46 GB) with the F16 projector (1.1 GB), a
12k context and 1024-token batches did not fit; the fitter then put 18-30 layers on the GPU and writing
dropped to 12-17 tokens/s (25.5 s per file). What fits completely: Q8_0 projector (0.75 GB), 8k context
with an 8-bit KV cache (0.6 GB), 256-token batches, at most 1024 tokens per image, images over 2048 px
made smaller first.

**Downloads** (with the app's downloader, this PC's connection): Qwen3-VL 8B + projector 6.2 GB in 107 s
(about 60 MB/s), Qwen3-Embedding 0.65 GB in 12 s, both checked. Linking the existing 22 GB Qwen3.6 file
took 13 s (hash from the disk cache).

**Filing, `sweep_bench tmp/fixtures`** (10 documents, 2 junk photos, 1 twin):

| Backend | Type / country / expiry | All three | Time per file |
| --- | --- | --- | --- |
| Ollama `qwen3-vl:8b-instruct` + `qwen3:8b` (2026-12-04) | 10 / 10 / 10 | 10 of 10 | 7.1 s |
| Built-in, before the fitting work (partly on the CPU) | 10 / 10 / 10 | 10 of 10 | 18.6-26.4 s |
| **Built-in, Qwen3-VL 8B for vision and brain** | 10 / 10 / 10 | **10 of 10** | **6.8 s** warm, 8.4 s with a cold model load (20.7 s) |

Junk skipped 2 of 2, twin found, nothing invented on the 2 grounding files, in every built-in run.

**Phone photos, `sweep_bench tmp/fixtures-photos --by-folder`** (143 photos, built-in): type 76%,
country 83%, expiry 83%, all three 52%, 11.8 s per file (model load included).

| Folder | Type | All three | s/file | Ollama after the vision pass (README) |
| --- | --- | --- | --- | --- |
| clean | 82% | 73% | 8.6 | all three 73% |
| blur | 64% | 27% | 13.5 | 64% / 27% |
| motion | 45% | 0% | 20.6 | 45% / 0% |
| lowlight | 73% | 18% | 19.7 | |
| rot180 | 73% | 18% | 12.1 | |
| jpeg35, phone4000 | 82% | 82% | 8.5, 11.4 | |

Where the README has Ollama numbers, the built-in backend gives the same accuracy. The earlier Ollama run
of all 13 folders could not be repeated (Ollama is broken on this PC), so the whole-set comparison with
"type 81%, all three 80%" is not like for like. Damaged photos are slower (13-21 s) because they get the
second vision call (transcription) and some answers run long.

**Search, `search_eval`** (23 queries in `evals/search.jsonl`, 4 of them Thai, 6 paraphrases; documents
filed once by the built-in AI). nomic-embed-text could not be measured: Ollama fails to start any model on
this PC, so the comparison is with keyword-only search.

| Run | hit@1 | MRR |
| --- | --- | --- |
| Keywords only (FTS5 + intent + tags) | 70% | 0.739 |
| **Hybrid with Qwen3-Embedding 0.6B** | **91%** | **0.957** |
| Qwen3-Embedding alone | 91% | 0.949 |

The embedding finds the Thai queries ("บัตรประจำตัวประชาชน", "บัญชีธนาคาร", "ใบขับขี่") and the
paraphrases ("travel document", "driving licence") that keywords miss. Costs: 4.5 s per document to
embed (CPU, background) and 0.7 s per hybrid query.

**Ask, `ask_bench`** (10 questions with fixed expected facts, same filed vault):

| Brain | Right | s per question | Load |
| --- | --- | --- | --- |
| Qwen3-VL 8B Instruct (the vision model) | 7 of 10 | 2.4 | already loaded |
| Qwen3.5 4B Q4_K_M | 9 of 10 | 2.4 | 2.5 s |
| Qwen3.6 35B-A3B UD-Q4_K_XL, 40 layers' experts in RAM | 9 of 10 | 8.8 | 7.8 s |

The 8B's misses: it chose the newer-looking residence certificate as the newest proof of address, and
twice said an amount was "not listed" instead of opening the document (no invented values). The 4B
invented one amount ($124.56), which the answer check flagged ("Check this in the document"). The 35B
missed the salary (looked only at the W-2 summary).

## Decision

- Default backend: built-in when its models are installed; Ollama stays as "Use my own Ollama".
- Vision: Qwen3-VL 8B Instruct Q4_K_M with the **Q8_0** projector (the F16 projector left no room for the
  whole model on a 12 GB card on Windows), 8k context, 1024 image tokens.
- Embeddings: **Qwen3-Embedding 0.6B** becomes the default: 91% hit@1 against 70% for keywords alone, and it
  reads Thai. (Whether it beats nomic-embed-text is not measured, see above.)
- Brain: **Qwen3.5 4B** (stage 2, 2026-12-08, 40 checked questions): 31 of 40 right against 25 of 40 for
  the vision model as the brain (multi-document 5/5 against 2/5, facts 16/21 against 13/21, dates 5/7
  against 4/7; Thai 1/3 against 2/3), 2.9 s against 2.6 s per question. The cost is a model switch:
  2.5 s from vision to brain and 2.8 s back (0.1 s with one model). Without the 4B downloaded the vision
  model answers. First download: about 9.2 GB instead of 6.4 GB.
- Embeddings run on the **CPU** by default (stage 2): on the GPU the embedding model squeezed the vision
  model and filing slowed to 8.0 s/file; with 0 GPU layers it is 6.7 s/file (candle on the CPU: 6.8 s),
  10/10 right in all three runs. Search stays 91% hit@1 / 0.957 MRR; on the CPU an embedding costs about
  0.18 s per document and 0.13 s per search (GPU: 0.05 s and 0.02 s). `DOSSIER_AI_EMBED_GPU_LAYERS`
  overrides it.

## Failure cases

- A GPU with less room: the fitter moves layers to the CPU (works, 2-4x slower). A projector that does not
  fit aborts inside llama.cpp; the crash is retried, then fewer layers are used.
- Host memory: with the Windows commit charge near its limit (185 of 193 GB on 2026-12-07), llama.cpp
  allocations failed at random (also the OpenSSL build). Nothing in Dossier can fix that; the helper then
  crashes and the call fails with "the built-in AI stopped".
- CPU embeddings are slow (4.5 s per document); a large vault takes a while to re-embed after a model change.

## Not explored yet

- Embeddings on the GPU through llama.cpp (the same GGUF; would cut 4.5 s to well under 0.1 s).
- The Q8_0 projector against F16 on accuracy (the photo numbers match the Ollama runs, which used F16).
- Shorter JSON answers (about 300 tokens per document, most of the writing time).
- Vulkan and Metal builds were not built here (no Vulkan SDK on this PC; Metal needs macOS).

## CI and packaging (stage 2)

- Build the helper per target: Windows and Linux with `--features vulkan` (install the Vulkan SDK, e.g.
  `humbletim/setup-vulkan-sdk`, plus LLVM/libclang for bindgen and CMake), macOS with `--features metal`.
  A cold llama.cpp build took 22 min with CUDA here; Vulkan is shorter. Cache `target/`.
- Ship it as a Tauri sidecar (`bundle.externalBin`: `binaries/dossier-ai-<target-triple>`); the core
  already looks for `dossier-ai-<triple>` next to the app.
- Run its tests in CI: `cargo test --release --manifest-path crates/ai-helper/Cargo.toml`.
