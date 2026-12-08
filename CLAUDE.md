# Dossier: rules for agents

Encrypted, local-first vault for personal documents. Brief: `docs/BRIEF.md`. Risk tier: critical (keys, IDs).

## Layout

- `crates/core`: all logic. Every change goes through `change::apply` (audit log). Reads are plain functions.
- `crates/mcp`: delegated access over MCP (axum, 127.0.0.1). Out-of-scope documents must look like they do not exist.
- `src-tauri`: thin shell. Commands, `dossier://` protocol (decrypted bytes from memory only), auto-lock, MCP host.
- `src`: React 19 + Tailwind 4 in the SparseCore Runbook look (dense, Notion-like, Lucide, Inter + Space Mono).

## Rules

- pnpm only. On Windows, builds need Strawberry Perl first on PATH: `export PATH="/c/Strawberry/perl/bin:$PATH"` (vendored OpenSSL for SQLCipher; macOS and Linux use their system perl).
- Before the first build on any OS: `node scripts/fetch-pdfium.mjs` (pinned pdfium into `src-tauri/resources/pdfium/`, gitignored). Tauri bundles it; `cargo run`/`cargo test` find it through `DOSSIER_PDFIUM_DIR` in `.cargo/config.toml`.
- Builds need CMake and a C++ compiler: tesseract-rs compiles Tesseract 5 and Leptonica once (about 10 min, cached in the user cache folder) and embeds the fast English and Thai models.
- File reading (images, OCR, PDF pages) goes through `crates/core/src/platform` only; the per-OS choices are in `docs/decisions/cross-platform-reading.md`. CI (`.github/workflows/ci.yml`) runs the gate on Windows, macOS and Linux.
- Never write document plaintext to disk outside an export the user starts. No plaintext in logs, errors or the audit log.
- The AI runs on this PC only: the built-in helper (`crates/ai-helper`, `dossier-ai`, no network code, only the job's text and images, ended at lock) or the user's own loopback Ollama (`ai::is_loopback`). Model downloads go to Hugging Face only, pinned and SHA-256 checked (`ai/models.json`). Never add a cloud model path.
- The helper is its own Cargo workspace (llama.cpp and candle stay out of the main gate). Build it with `cd crates/ai-helper && CARGO_TARGET_DIR=../../target/ai cargo build --release --features cuda` (or `vulkan`, `metal`, none = CPU); the core finds it in `target/ai/release`, next to the app, or at `DOSSIER_AI_HELPER`. Its tests: the same with `cargo test --release`.
- Never move, rename or delete a user's original files.
- New change kinds: add to `Change`, give them an audit name, and add a test.
- Gate before commit: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm typecheck`.
- Measure AI changes with `node scripts/fixtures/make.mjs` then `cargo run --release -p dossier-core --example sweep_bench -- tmp/fixtures [--backend builtin|ollama]`; search with `--example search_eval`, the assistant with `--example ask_bench`. Models: `--example models -- list|download <id>|import <file>|link <file>`. Fixtures are fake people only. Decisions and numbers: `docs/decisions/builtin-ai.md`.
- Run the gate in its own target dir (`CARGO_TARGET_DIR=target/gate`): rust-analyzer and `tauri dev` share `target/` and lock or half-write files there, which shows up as "invalid metadata" or LNK1104.
- UI tests from the user's side: `pnpm dev:app` (debug-only `tauri-plugin-mcp-bridge` on 127.0.0.1:9223), then the Tauri MCP server. Native file dialogs cannot be driven; call the command the dialog would trigger.
