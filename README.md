# Dossier

An encrypted vault for your personal documents, with a local AI that finds and files them.

Passports, ID cards, driver's licences, tax forms, bank statements, bills, certificates: from any country, as photos, scans, PDFs or Office files, spread over your drives. Dossier runs on Windows, macOS and Linux. It sweeps your folders, reads each file with OCR and a local AI model, and fills in the type, country, holder, number, dates and tags. You add what you want to keep to an encrypted vault. Then you find any document in seconds, see what is about to expire, and export a ready set of files when a form asks for them.

For one person (or a family) who is tired of searching for the same documents again and again. Everything stays on your PC: no account, no cloud.

**Highlights**

- 🔐 **Encrypted, local, yours**: XChaCha20-Poly1305 files, SQLCipher index, Argon2id passphrase plus a recovery key. No account, no cloud.
- 🤖 **Files itself**: sweep your drives; a built-in local vision model (no Ollama needed) reads IDs, bills and tax forms in any language (Thai included) and fills in type, country, holder, number, dates and tags. 10 of 10 right on the test set.
- 🔎 **Find in seconds**: keywords, meaning, `#tags`, or "proof of address"; hover any name for a preview; ask questions in plain words with **Ask Dossier**.
- 📝 **Notion-like pages**: notes with `[[` links to documents and pages, backlinks, related items and AI writing.
- 🧾 **PDF editor**: pages, signature, true redaction, and form filling from your vault.
- 📦 **Packs**: visa, rental, KYC or tax checklists that export one PDF.
- 💾 **Move to a new PC**: one encrypted `.dossier` backup, restored with your passphrase or recovery key.
- 🤝 **Delegation**: give an AI agent access to only some documents over MCP.
- 🔄 **Updates itself, when you say so**: a signed update from the project's GitHub Releases, offered at most once a day, installed only on your click. Old vaults open and upgrade; a vault from a newer version is refused, never damaged.
- ✅ **Tested and specified**: 136 user checks run in the real window, a formal spec with Kani proofs, model checking of locking and restore, and property tests.

![Documents with a Thai ID card open](docs/screenshot.png)

| Home | A pack for a visa application |
| --- | --- |
| ![Home](docs/screenshot-home.png) | ![Visa pack](docs/screenshot-packs.png) |
| **A page with `[[` links** | **Ask Dossier** |
| ![Page editor](docs/screenshot-page.png) | ![Ask](docs/screenshot-ask.png) |
| **PDF form filled from the vault** | **Dark mode** |
| ![PDF form fill](docs/screenshot-pdf-fill.png) | ![Dark mode](docs/screenshot-dark.png) |
| **Hover preview** | **Restore a backup on a new PC** |
| ![Hover preview](docs/screenshot-hover.png) | ![Restore](docs/screenshot-restore.jpg) |
| **A new vault with a Diceware passphrase** | **The pack editor with its live check** |
| ![Create a vault with six Diceware words](docs/screenshot-diceware.png) | ![Pack editor](docs/screenshot-pack-editor.png) |

**User manual:** [`docs/manual/`](docs/manual/README.md): a quick start, a glossary and one chapter per screen, written for non-technical users.

## What it does

- **Sweep**: pick folders or whole drives. Dossier finds photos (JPG, PNG, HEIC, TIFF, WebP), PDFs and Office files (DOCX, XLSX). It skips system, program, code, game and cache folders, icons and huge files. A second sweep reads only new or changed files. Your files are never moved, renamed or changed.
- **Read**: the PDF text layer first, OCR for photos and scans (Windows OCR on Windows, Tesseract on macOS and Linux and for Thai on Windows without the Thai OCR pack), and a local vision model for scripts OCR misses and for blurred or shaken photos where OCR finds almost nothing. Thai Buddhist-era dates (2570) become Gregorian (2027).
- **Understand**: a local model names each file and fills in its facts and tags. Built in: Dossier runs Qwen3-VL 8B itself in a helper process (`dossier-ai`, llama.cpp) that ships with the app; on first start Home offers to download the models from Hugging Face (pinned, SHA-256 checked) and Settings → Local AI picks, downloads, imports and deletes models per role. Or use your own [Ollama](https://ollama.com). Photos with no text are skipped without AI. Exact duplicates are found by hash.
- **Inbox**: found files wait for a yes or no. Press `A` to add, `I` to ignore. Optional: add the files the AI is at least 85% sure about by themselves.
- **Find**: keyword search (SQLite FTS5), search by meaning (local embeddings), and intent: "proof of address" lists bills, bank statements and other address proofs, newest first. Filter by type, country, tag and status (valid, expiring within 90 days, expired). `Ctrl K` searches from anywhere.
- **Packs**: checklists for forms (visa, rental, bank KYC, US tax, Thai visa extension, licence renewal, or your own). Dossier picks the best document for each line (still valid, new enough) and exports one merged PDF or a zip with clear names.
- **Preview everywhere**: a side panel (PDF pages, photos, Word documents), a card grid with thumbnails, and hover cards with the picture and key facts on every name in tables, cards, packs, pages and answers.
- **Tags and related items**: one tag system for documents and pages. `#tag` in search ranks tagged items first. Each document and page has a Related tab: pages that mention it, its links, and other items with shared tags or the same holder, with the reason.
- **Pages**: Notion-like notes in a CodeMirror editor with a Markdoc read view. Type `[[` to link a document or page from a searchable list, `/` for blocks (headings, checklists, tables, Ask AI). Links show as chips with hover cards. Autosave, tags, star, backlinks. Export as Markdown or Word, or save the page into the vault as a Word document. Word files in the vault have a formatted preview and **Open as page**.
- **AI writing**: Ask AI in a page writes a summary, checklist or letter from the page and the facts of the linked documents.
- **Ask Dossier**: ask in your own words ("when does my passport expire?", "am I ready for a visa application?"). The local model searches the vault with tools and answers with the documents. `Ctrl K`, type a question, then "Ask Dossier".
- **Autopilot** (Settings): watch the source folders live and file documents the AI is sure about, without the Inbox.
- **Clipboard**: paste anywhere in Dossier. Files copied in Explorer and screenshots go into the vault (the AI names them). Text gets a suggestion from the AI: a new page, an addition to a page, or a vault document, with title and tags. Copy a document link with `Ctrl C` (or the link button) and paste it into a page as a chip.
- **PDF editor**: reorder, rotate, delete, duplicate and insert pages (also from other vault documents), extract or split pages into new documents; text boxes, highlights, boxes, ink, signature, image and date stamps; true redaction (redacted pages become images, so the hidden text is gone); fill PDF forms, or **Fill from my vault**: the AI reads the form and the documents of one person and proposes values for you to check. Every save keeps the old file as a version you can restore.
- **Delegation**: an MCP server on `127.0.0.1` lets an AI agent (for example Claude) use part of the vault. Each token has a scope: some tags or types, facts only or full files, read-only or edit, and an end date. Documents outside the scope do not exist for the agent. Every call is in the audit log.
- **Backup and new computer**: Settings → Create backup writes one `.dossier` file. On the new PC choose **Restore a backup…** on the first screen and open it with your passphrase or recovery key. The backup is the vault as it is on disk, never decrypted, and every file in it has a checksum, so a damaged copy is refused instead of restored half. Home reminds you when the last backup is older than a month.
- **Workspaces**: several vaults (Personal, Family, Business), each with its own passphrase.

## Security

- One random 256-bit data key per vault. It is stored twice, wrapped with keys derived (Argon2id, 64 MiB, 3 passes) from your passphrase and from a recovery key that is shown once.
- Files and thumbnails: XChaCha20-Poly1305, one blob per file, named by a keyed hash. The index (facts, text, tags, audit log): SQLCipher.
- Decrypted bytes go to the window from memory through a custom protocol. Plaintext is written to disk only when you export or save a copy to a place you choose; system folders (Windows, Program Files, Startup) are refused as targets.
- The vault locks itself after 15 minutes without input (you can change this); background work does not keep it open. Locking is immediate and cancels AI work in progress. With unsaved edits, Dossier warns 30-50 s before and saves them as a version if you do nothing.
- The built-in AI runs in a helper process with no network code; it gets only the text and images of the job, never a key, and it is ended when the vault locks (its memory is freed). Model downloads go only to Hugging Face and are checked by size and SHA-256 before use.
- With your own Ollama, its address must be on this PC (`127.0.0.1`, `localhost` or `[::1]`); proxy settings and redirects are ignored, so requests go only there.
- Changing the passphrase keeps the same data key: an old copy of the vault (a backup, a synced folder's history) still opens with the old passphrase. **Settings → Also replace the data key** re-encrypts everything under a new key, gives a new recovery key and revokes access tokens; an interrupted rotation leaves the vault openable with either the old or the new secret.
- After a recovery-key unlock you can set a new passphrase right away.
- Backups carry a tamper check keyed by the vault's key; the first unlock after a restore refuses a backup changed after it was made.
- A vault open on another PC (in a synced folder) is refused unless you choose **Open anyway**, and sync conflict copies of the index are reported.
- Delegated access (MCP): a facts-only token sees only type, dates, holder, number and tags, and searches only those; scope limits that name nothing are refused.
- Updates come only from the address built into the app (this repository's GitHub Releases, `latest.json`) over HTTPS, and are installed only when their minisign signature matches the public key built into the app (`tauri-plugin-updater` checks it before installing). Dossier checks at most once a day on start and on **Check for updates**; it downloads only when you click **Download** and installs only on **Restart to update**, after locking the vault. A build without the public key cannot update itself.
- **Copy diagnostics** (Settings → About) makes a plain-text report on this PC: versions, processor threads, memory, graphics card, the AI setup, counts in the vault (numbers only) and the last 30 error messages. Errors are kept in memory only and scrubbed when they are recorded: paths (with their user names and file names), quoted text, numbers of 4 or more digits, tokens, keys and e-mail addresses are replaced (`crates/core/src/diag.rs`, with tests). Nothing is sent: you paste it where you choose.
- Rust panics print and keep only a scrubbed message (no file is written). WebView2 crash dumps can hold decrypted page memory and cannot be switched off (see Known limits); Dossier deletes any left in its web view folder each time it starts.
- A fresh-context security review was done on 2026-12-05; its 17 findings (1 high, 4 medium, the rest low) are fixed or documented in `docs/SPEC.md`.
- Measured on the test vault below: 23 files on disk, 0 hits for names and numbers from the documents.

## Requirements

- Windows 10 or 11, macOS 11 or later, or Linux (built and tested on Ubuntu 22.04; needs WebKitGTK 4.1). See [Platforms](#platforms) for what was checked where.
- For the AI (optional but recommended): about 9.2 GB of disk for the built-in models (Qwen3-VL 8B with its vision projector, 5.8 GB, for reading; Qwen3.5 4B, 2.7 GB, for answers; Qwen3-Embedding 0.6B, 0.65 GB, for search), 16 GB of memory and a GPU with 8 GB or more (less works, part of the model then runs on the processor). Nothing else to install: the AI program ships with Dossier, and the first start offers to download the models (Home → **Download local AI**, or Settings → Local AI). Or use your own [Ollama](https://ollama.com) (Settings → Local AI → Ollama) with `qwen3-vl:8b-instruct`, `qwen3:8b` and `nomic-embed-text`. Use the `-instruct` vision model: the plain `qwen3-vl:8b` tag is a thinking model.
- To build the AI helper: LLVM (libclang, for bindgen), CMake and, per GPU backend, the Vulkan SDK (default on Windows and Linux), Xcode (Metal, macOS) or the CUDA toolkit (`--cuda`; built here with 13.1, `CMAKE_CUDA_ARCHITECTURES` in `.cargo/config.toml` is set to this PC's GPU, change it for yours). The helper depends on the private repository `Fanaperana/llm-runtime` (a pinned llama.cpp): your git must be able to read it. The first build compiles llama.cpp (about 22 min with CUDA).
- To build, on every OS: Rust (stable, 2024 edition), Node 22, pnpm, CMake and a C++ compiler (Tesseract is compiled from source once).
  - Windows: the Visual Studio C++ build tools and Strawberry Perl (for the vendored OpenSSL of SQLCipher).
  - macOS: the Xcode command line tools and CMake (`xcode-select --install`, `brew install cmake`).
  - Linux (Debian/Ubuntu): `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev patchelf cmake clang`, and `libheif1` to read iPhone (HEIC) photos.
- Optional on Windows: more OCR languages in Settings → Time & language → Language. Thai is read without the Thai pack too (Tesseract stands in).

## Download

Installers for every version are on the repository's **Releases** page, built by
`.github/workflows/release.yml` on Windows, macOS and Linux:

| System | File | Note |
| --- | --- | --- |
| Windows x64 | `Dossier_<version>_x64-setup.exe` or `.msi` | Not code-signed yet: SmartScreen → *More info → Run anyway* |
| macOS Apple silicon | `Dossier_<version>_aarch64.dmg` | Not signed or notarized yet: right-click → *Open* the first time |
| Linux x64 | `.deb` or `.AppImage` | `libheif1` for iPhone (HEIC) photos |

**Auto-update.** Installed copies check this repository's Releases at most once a day when they start (and on
Settings → About → **Check for updates**). A new version shows a bar at the top of the window: **Download**, then
**Restart to update** (the vault locks, the installer runs, the new version starts). Nothing installs without your
click, and an update whose signature does not match the key built into the app is refused. Linux: only the AppImage
updates itself; a `.deb` is updated by installing the new `.deb`.

Setting up the signing key (once, by the owner; Dossier's code never creates keys):

1. Make the key pair on your own PC, from the repository folder. The command asks for a password twice; keep it in a
   password manager.

   ```sh
   pnpm tauri signer generate -w ~/.tauri/dossier.key
   ```

   PowerShell: `pnpm tauri signer generate -w "$HOME\.tauri\dossier.key"`. It writes the private key to
   `dossier.key` and the public key to `dossier.key.pub` in that folder. Add `--ci` for a key with no password: then
   the key file alone can sign updates, so keep it only on your own devices and in your backup, and skip the password
   secret in step 4 (the release signs with an empty password; checked with `pnpm tauri signer sign`). If the file exists, the command refuses to
   overwrite it: never replace a key that a release already used.
2. Back up `dossier.key` and its password outside this PC (for example in the password manager as an attachment).
   Never commit the private key. If you lose the key or the password, installed copies can no longer update: you must
   make a new key, ship it in a release, and every user installs that release by hand.
3. Put the public key (the one line of text in `dossier.key.pub`) into `src-tauri/tauri.conf.json` →
   `plugins.updater.pubkey` and commit it. It is not secret.
4. Add two Actions secrets to this repository, with the GitHub CLI or in Settings → Secrets and variables → Actions.
   `gh secret set` reads the value from standard input or asks for it; nothing goes into the shell history.

   ```sh
   gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/dossier.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
   gh secret list
   ```

   PowerShell, first line: `gh secret set TAURI_SIGNING_PRIVATE_KEY --body (Get-Content "$HOME\.tauri\dossier.key" -Raw -ErrorAction Stop)`.
   Do not pipe `Get-Content` into `gh`: if the file is missing, the pipe still runs `gh` and it saves an empty secret.
   Run `gh secret list` after step 4: the names you set must be there, made after the key.
5. Push a version tag. With the secret set, the release workflow adds `src-tauri/tauri.updater.conf.json`
   (`createUpdaterArtifacts`), signs the installers (`.sig`) and tauri-action uploads `latest.json`; without it the
   release is built as before (no `latest.json`, so installed copies see no update) and the run shows a notice. A
   secret with an empty public key stops the release with an error.
6. Check the release: its assets include `latest.json` and one `.sig` file next to each installer, and
   `https://github.com/Fanaperana/dossier/releases/latest/download/latest.json` opens.

Versions released before the public key is in the app (0.1.x) cannot update themselves: install the first version
with the key by hand once. To test a real update, release version N with the key and install it by hand, then release
N+1: in version N, Settings → About → **Check for updates** offers N+1, **Download** finishes, and **Restart to
update** starts N+1 (About shows the new version).

With the GitHub CLI: `gh release download --repo <owner>/dossier --pattern '*setup.exe'` (or `'*.dmg'`, `'*.deb'`).
A new release is made by pushing a version tag: `git tag v0.1.1 && git push origin v0.1.1`.

## Build from source

```
git clone <this repository> dossier
cd dossier
pnpm install
node scripts/fetch-pdfium.mjs                # pinned pdfium for this OS into src-tauri/resources/pdfium (SHA-256 checked)
export PATH="/c/Strawberry/perl/bin:$PATH"   # Windows only. Git Bash; in PowerShell: $env:PATH = "C:\Strawberry\perl\bin;$env:PATH"
pnpm tauri dev
```

`pnpm dev:app` does the same with the debug-only MCP bridge for UI automation (see Tests).

The first build compiles OpenSSL, Tesseract and Leptonica and takes about 15 to 25 minutes. Later builds take about 30 s.

The built-in AI helper is its own Cargo workspace. In development the app finds it in `target/ai/release`:

```
pnpm build:ai --cuda                         # or no flag: Vulkan (Windows, Linux) / Metal (macOS); --cpu for no GPU
```

`scripts/build-ai-helper.mjs` builds `dossier-ai` and copies it to `src-tauri/binaries/dossier-ai-<target-triple>`
(gitignored), where the installer build picks it up as a sidecar.

Installers: `pnpm build:ai` first, then `pnpm build:app` (`tauri build` with `src-tauri/tauri.sidecar.conf.json`,
which bundles the helper next to the app). It writes NSIS and MSI installers on Windows
(`target/release/bundle/nsis/`, `msi/`), an app and a DMG on macOS (`macos/`, `dmg/`), and an AppImage and a .deb
on Linux (`appimage/`, `deb/`). pdfium ships inside each (macOS: `Contents/Frameworks`). Plain `pnpm tauri build`
still works and makes an installer without the built-in AI (Ollama only). The Release GitHub workflow builds all
three with the helper.

**CI.** `.github/workflows/ci.yml` runs the gate on the three systems, and builds and tests the helper (CPU
features) when the secret `LLM_RUNTIME_SSH_KEY` is set; without it the helper jobs are skipped with a notice. The
release workflow needs the secret. To set it up (once, by the owner): make an SSH key pair
(`ssh-keygen -t ed25519 -f llm-runtime-ci -N ""`), add the public half to `Fanaperana/llm-runtime` as a
**read-only deploy key** (Settings → Deploy keys), and the private half to this repository as the Actions secret
`LLM_RUNTIME_SSH_KEY` (Settings → Secrets and variables → Actions). CI then reads llm-runtime over SSH
(`CARGO_NET_GIT_FETCH_WITH_CLI=true` and a git `insteadOf` rule, set in CI only).

## Vault format and upgrades

A vault records two versions: `format` in `vault.json` (now 1) and the index schema, SQLite `user_version` (now 5,
one step per entry in `MIGRATIONS` in `crates/core/src/db.rs`). Settings → This vault shows them as **Vault format
1.5**.

- **Older vaults open.** A vault made by any earlier release is upgraded in place the first time it is unlocked,
  one transaction per step, and keeps its documents, file versions, pages and links, packs and picks, access
  tokens and settings. This is tested on real vaults written by 0.1.0 and 0.1.1 (`crates/core/tests/upgrade.rs`,
  fixtures in `crates/core/tests/fixtures/`, fake data only).
- **Newer vaults are refused, not damaged.** If a vault was written by a newer Dossier (a higher `format` or
  schema), this version says *This vault was made by a newer version of Dossier … Update Dossier to open it. The
  vault was not changed.* and changes nothing in the folder (tested). Versions 0.1.0 and 0.1.1 do not have this
  check: do not open a vault with them after a newer version has opened it.
- An upgrade is one way. Make a backup (Settings → Create backup) before you install a new version if you may want
  to go back.

## How it works

```
sources ─▶ sweep (paths, sizes) ─▶ queue ─▶ read (text layer / OCR / vision) ─▶ local AI (vision or text model)
                                                                                     │
          vault (encrypted blobs + SQLCipher index) ◀─ Inbox: you add or ignore ◀──────┘
                  │
                  ├─▶ search: FTS5 + embeddings + intent, merged by reciprocal rank fusion
                  ├─▶ packs: checklist rules → merged PDF or zip
                  └─▶ MCP server: scoped tokens, audit log
```

- The assistant ("Ask Dossier") is a short tool loop on the local text model: search, list (with fallbacks when a small model over-filters), expiring documents, document facts, pages and packs. It sees the vault only through these tools.
- Rust holds all the logic. Every change goes through one function, `change::apply`, which also writes the audit log. The UI and the MCP server use the same change types.
- One background worker reads one file at a time (the GPU is the limit). The vision model gets one 1024 px page image; files with a clean Latin text layer go to the faster text model.

## Project layout

```
crates/ai-helper/   dossier-ai: the built-in AI process (llama.cpp + mtmd, Qwen3-Embedding on candle);
                    its own Cargo workspace
crates/ai-proto/    the JSON-lines protocol between the app and dossier-ai
crates/core/        vault, crypto, index, sweep, extraction, AI, search, packs, export, tokens,
                    pages and links, file versions, assistant, live folder watcher
  src/platform/     reading files on each OS: OCR, image decoding, PDF pages (pdfium, Tesseract,
                    WinRT on Windows, ImageIO on macOS, image + libheif on Linux)
  src/ai/           the two AI backends, models.json (pinned model registry), downloads, the helper client
  examples/         sweep_bench (filing accuracy), ask_bench (assistant), search_eval (search quality),
                    models (list, download, import), understand_one (one file), pdf_peek (render an export)
evals/search.jsonl  search queries (English and Thai) with the expected fixture documents
crates/mcp/         MCP server (axum) for delegated access, with tests
crates/pure/        the security and data rules as dependency-free functions, with Kani proofs
src-tauri/          Tauri v2 shell: commands, dossier:// protocol, auto-lock, MCP host
src/                React 19 + Tailwind 4 UI (SparseCore Runbook look)
  components/editor CodeMirror + Markdoc page editor, [[ link picker, AI writing, Word export
  components/pdf    PDF editor (pdf.js to show, pdf-lib to write)
scripts/fixtures/   generator for FAKE test documents (truth.json) and phone-photo versions of them
scripts/fetch-pdfium.mjs  downloads the pinned pdfium build for this OS (SHA-256 checked)
.github/workflows/  CI gate on Windows, macOS and Linux; installers for all three (manual or tag)
formal/             model checker + models (lock lifecycle, crash-safe restore), TLA+, Kani runner
docs/BRIEF.md       goal, limits and "done when"
docs/SPEC.md        formal specification: state, operations, invariants, trusted base
docs/TEST-PLAN.md   the user test plan; results in docs/test-runs/
```

## Tests and measurements

```
cargo test --workspace                                   # core (incl. property tests and old-vault upgrades), MCP, models, pure, app, protocol
cargo test --release --manifest-path crates/ai-helper/Cargo.toml --features cuda   # the AI helper
cargo clippy --workspace --all-targets -- -D warnings
pnpm typecheck
node scripts/fixtures/make.mjs                           # 13 fake files: IDs (US, Thai), licence, W-2, bills,
cargo run --release -p dossier-core --example sweep_bench -- tmp/fixtures --backend builtin   # scan-only PDF, DOCX, duplicate, junk
cargo run --release -p dossier-core --example ask_bench -- tmp/fixtures --brains qwen3-vl-8b-instruct,qwen3.5-4b   # 40 checked questions
cargo run --release -p dossier-core --example search_eval -- tmp/fixtures   # hit@1 and MRR of evals/search.jsonl
node scripts/fixtures/make-photos.mjs                    # phone-photo versions (blur, motion, glare...), then:
cargo run --release -p dossier-core --example sweep_bench -- tmp/fixtures-photos --by-folder
cargo run --release -p dossier-core --example xplat_smoke -- tmp/fixtures      # reading works on this OS
cargo run --release -p dossier-core --example platform_bench -- pdf tmp/fixtures/*/*.pdf  # PDF render ms
cargo run --release -p dossier-core --example large_vault  # 5,000 fake documents: create, unlock, search, backup, sweep
node scripts/licenses.mjs                                # public/licenses.json for Settings → About → Open-source licences
node scripts/fixtures/make-form.mjs                      # a fake fillable visa form for the PDF editor
node scripts/check-redact-paste.mjs                      # (app running) redaction removes text; screenshot paste
```

**User test pass.** `docs/TEST-PLAN.md` lists 136 checks in 14 areas (vault and lock, sources, inbox,
documents, pages, Ask, packs, PDF editor, clipboard, delegation, settings, backup, global, edge cases such as
Thai and emoji names, an 81 MB file, password-protected and damaged files, double clicks). All were run in
the real window on 2026-12-05: **101 pass, 26 failed and were fixed, 0 fail, 9 not drivable** (native file
dialogs, print and OS drag-drop; for each, the command behind the dialog was run instead). Results per check:
`docs/test-runs/`. Area Y (updates, diagnostics, vault format, licences: 13 checks) ran on 2026-12-08: 11 pass, 2 failed and were
fixed (a bare signature error message, a build hash shown as pdfium's version). A real signed update could not be
installed there (no signing key may be made in that environment); the download, progress and refusal of an unsigned
update were driven against a local `latest.json`.

**Formal verification.** `docs/SPEC.md` states the invariants. They are checked four ways (results in
`formal/RESULTS.md`):

- 12 Kani bounded proofs, all passing, of the pure rules in `crates/pure`, which the core calls: restore paths
  never leave the vault, recovery keys, dates, links, tags, expiry status, token scopes, loopback-only AI.
- Exhaustive model checking of the lock/unlock/auto-lock lifecycle with the background teardown and the in-use lease (5,925 states) and of restore under power
  loss (52 states). Each model's pre-fix version must fail, and it does.
- Property tests on the real crypto, storage, backup and MCP server.
- The same two models in TLA+ (`formal/tla`).

Model checking found three real bugs, all fixed: Lock racing Unlock (the app could show Unlocked with no vault,
and MCP could outlive the lock), auto-lock locking a vault right after it was unlocked, and a restore that
left a half vault after a power cut. Writing the proofs found two more: `# #tax` saved as a second spelling
of the tag `tax`, and `[[[[file:x]]` not read as a link.

End-to-end UI tests drive the real window from the user's side with the [Tauri MCP server](https://github.com/hypothesi/mcp-server-tauri): run `pnpm dev:app` (it loads `tauri-plugin-mcp-bridge`, debug builds only, bound to 127.0.0.1), then connect an MCP client to port 9223. `scripts/ui-tour*.mjs` do the same over the WebView2 debug port.

**Large vault** (`examples/large_vault`, 2026-12-08, Windows 11, release build): 5,000 fake text documents of 13
types with dates, holders and 0 to 3 tags, added through the core API (no AI), then the steps a user takes. Before:
schema 4 (0.1.1); after: schema 5, which adds a covering index for the document list and a map from each document to
its full-text row (the full-text `id` column cannot be indexed, so every import and edit read the whole full-text
table). Pack checks now read the text only of documents of the right type. "Before" was measured on the vault the
before-code made; "after" on a vault the after-code made (the migration of the 5,000-document vault took 1.4 s, once,
at its first unlock).

| Measure (5,000 documents) | Before | After |
| --- | --- | --- |
| Add a document (encrypt file, index, full text) | 42.0 ms each (210 s in all) | 3.7 ms each (18.3 s) |
| Unlock (Argon2id 64 MiB, then the index) | 0.17 s | 0.18 s |
| Keyword search and its list, 50 queries: p50 / p95 | 121 / 142 ms | 46 / 50 ms |
| Documents list, all 5,000 | 187 ms | 13 ms |
| Facets (types, countries, tags, status) | 159 ms | 6 ms |
| List of one tag (481 documents) | 96 ms | 7 ms |
| Check of all 6 packs | 1,386 ms (231 ms each) | 208 ms (35 ms each) |
| Backup: time / size | 1.96 s / 49.4 MB | 1.30 s / 51.3 MB |
| Restore (5,002 files, every one hashed) | 7.0 s | 5.1 s |
| Sweep of a 5,000-file source, nothing changed | 0.07 s | 0.07 s |
| Vault on disk | 47.8 MB | 49.6 MB |

Restore and the first sweep are mostly file creation on Windows (with real-time antivirus); they were not changed.

Built-in AI on 2026-12-08 (RTX 3060 12 GB, Qwen3-VL 8B Q4_K_M for vision, Qwen3.5 4B for answers, Qwen3-Embedding 0.6B on the CPU;
details and the choices behind them in `docs/decisions/builtin-ai.md`):

| Measure | Result |
| --- | --- |
| Type, country and expiry all right | 10 of 10 documents (junk 2 of 2 skipped, twin found) |
| Time per file (sweep, OCR, AI) | 6.7 s, model load included |
| Phone photos, 13 kinds of damage, 143 files: type / all three right | 76% / 52%, 11.8 s per file |
| Search, 23 queries (4 Thai): hit@1 / MRR | 91% / 0.957 (keywords alone: 70% / 0.739); 0.13 s per search |
| Ask Dossier, 40 questions with checked facts | 31 of 40, 2.9 s each (the vision model alone: 25 of 40); 2.5 s to switch from reading to answering |
| Download of the default models | about 9.2 GB at about 110 MB/s, SHA-256 checked |

Results on 2026-12-04 with Ollama (RTX 3060 12 GB, `qwen3-vl:8b-instruct` + `qwen3:8b`):

| Measure | Result |
| --- | --- |
| Type, country and expiry all right | 10 of 10 documents |
| Junk photos skipped / duplicate found | 2 of 2 / yes |
| Time per file (sweep, OCR, AI, model load included) | 7.1 s |
| Search "proof of address" | newest utility bill first |
| Visa pack to one PDF (4 documents, 5 pages) | 37 ms |
| Unlock | about 0.1 s |
| MCP token limited to tax forms | sees 1 of 10 documents; the passport id answers "no document" |
| Ask Dossier, 5 test questions (passport expiry, newest proof of address, visa readiness, Thai ID number, what expires in 3 months) | 5 of 5 right, 1.3 to 4 s each (about 14 s for the first, while the model loads) |
| Backup of a 10-document vault with a page | one 1.1 MB file, 21 entries, 31 ms; 0 readable names, numbers or page text in it |
| Restore on a "new PC" (other folder, vault removed from the list), open with the recovery key typed in lower case | 10 documents, the page and its link, PDF preview all intact (driven from the UI with the Tauri MCP server) |
| Damaged backup (one byte changed) | refused, nothing left behind (unit test) |
| PDF redaction, W-2 wages covered then saved | wage amounts gone from the saved file; old file kept as a version |
| Paste a screenshot outside a text field | added as a new document (an identical file opens the existing one) |
| Fill from my vault, fake 11-field visa form | 8 fields filled from one person's passport and licence, dates in the form's DD/MM/YYYY |

The test documents are clean renders, so real phone photos (blur, glare, folds) will score lower. Measure on your own files before you rely on the AI facts: every value can be corrected in the app.

## Platforms

How Dossier reads files on each system (why: `docs/decisions/cross-platform-reading.md`):

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| PDF pages | pdfium (bundled) | pdfium (bundled) | pdfium (bundled) |
| Images, HEIC | WinRT; HEIC with the Store HEIF extension | ImageIO; HEIC built in | `image` crate; HEIC with the system libheif if installed |
| OCR | Windows OCR; Tesseract for Thai without the Thai pack | Tesseract (English, Thai) | Tesseract (English, Thai) |
| Photos with almost no text | local vision model transcribes them | same | same |

What was checked where (2026-12-05):

- **Windows 11**: full gate (`cargo test --workspace`, clippy, typecheck), the photo bench and the PDF bench below.
- **Linux, Ubuntu 22.04 in WSL2**: full gate in a fresh clone, `pnpm tauri build --bundles deb appimage`, the app window opened under WSLg, and `xplat_smoke` on the fixtures (a JPEG has OCR text, PDFs have thumbnails, Thai images get Thai text, HEIC decodes with libheif 1.12). The AI was not reachable from WSL, so the vision pass was not run there.
- **macOS**: built and tested by CI only (`.github/workflows/ci.yml`, macos-latest); not run by hand. The ImageIO decoder was also compile-checked for `aarch64-apple-darwin`.

Measured on Windows (RTX 3060, `qwen3-vl:8b-instruct` + `qwen3:8b`):

| Measure | Before | After |
| --- | --- | --- |
| PDF pages, 1-page fixture PDFs, 1024 px, rendered and ready | WinRT 33 to 37 ms | pdfium 11 to 12 ms |
| PDF pages, 2-page scanned statement | WinRT 135 ms | pdfium 135 ms |
| AES-256 password PDF | cannot be opened | opens with its password |
| Thai house book photo, OCR letters (PC without the Thai OCR pack) | 46, all Latin | 211, 88% Thai |
| Phone photos, blurred: type / all three facts right | 18% / 18% | 64% / 27% |
| Phone photos, motion blur: type / all three | 0% / 0% | 45% / 0% |
| Phone photos, clean: all three | 64% | 73% |
| Phone photos (4 folders, 44 files): time per file | 4.5 s | 9.9 s |

Installer sizes (measured): Windows NSIS 15.3 MB, MSI 19.7 MB (program 36.9 MB); Linux `.deb` 19.9 MB, AppImage 93.5 MB (program 34.8 MB). The program includes Tesseract with its English and Thai models; pdfium (8 MB) ships next to it. macOS sizes: see the CI installer artifacts.

## Known limits

- macOS has not been run by hand: it is built and tested on CI only. The macOS app is not signed or notarized.
- Linux reads HEIC photos only when libheif is installed (`libheif1`; the .deb recommends it).
- On Windows without the Thai OCR pack, every photo and scanned page is also read by Tesseract (about 0.2 to 0.4 s more per page) so that Thai is not missed.
- The built-in AI needs the helper built from source for now (no installer packaging yet), and only the CUDA build was run; Vulkan and Metal builds are wired but not built. A GPU with less free memory runs part of the model on the CPU, 2 to 4 times slower. Embeddings run on the CPU: 4.5 s per document in the background, 0.7 s per search.
- The vision pass for blurred photos costs one more call to the vision model (about 5 s on an RTX 3060) per photo where OCR finds almost no text. Motion-blurred photos still lose most expiry dates and countries.
- Password-protected PDFs are read after you enter the password (Inbox → Errors, or the document panel); the password is kept in memory only and forgotten on lock. They are not merged into PDF exports (listed with a clear reason).
- In a merged PDF export, Office files become plain text pages in an embedded Noto Sans Thai font (Latin and Thai, Thai not shaped). Other scripts, such as Cyrillic or Chinese, show as `?`. The zip export keeps the original files.
- HEIC photos need the HEIF extension on Windows (and on some PCs HEVC Video Extensions; Dossier says which) and libheif on Linux; macOS reads them built in.
- The AI can be wrong. Dates, numbers and the country it reads must be printed in the file's text, or they are left empty, so a bill that shows only a city may get no country. Values and titles you type are never overwritten by a new AI run.
- A document you delete is not offered again by a sweep (its file is remembered by content). Add the file by hand to bring it back.
- No sync between PCs. Put the vault folder in a synced folder for an off-site encrypted copy and use it on one PC at a time; Dossier refuses a vault another PC has open (seen in the last 3 minutes) unless you choose Open anyway.
- There is no phone app yet (a read-only companion is sketched in `docs/PHONE.md`).
- Ask Dossier runs on an 8B local model: it can still misread a question. When an answer gives a date or number that is not in the documents it read, it adds "Check this in the document"; every answer links to its documents.
- Fill from my vault proposes values; you apply them. It fills only what the facts cover (not, for example, your phone number).
- In the PDF editor, Thai in form fields is written without complex shaping, so combining marks in a field value can sit slightly off (text boxes are shaped). Text boxes and field values use Sans, Serif or Mono (Courier); Thai always uses the embedded Thai font.
- After a redaction, choose "Save and delete older versions" (or "Save as new document") so the unredacted file leaves the vault. Backups made before still hold it.
- Word documents are edited as pages and exported again; the original layout (fonts, page setup) is not kept. The page editor's Word export embeds images linked alone on a line and turns tables into Word tables.
- Copying a recovery key or token goes through the system clipboard (Windows clipboard history and cloud clipboard, if on); Dossier clears it after 60 s. Printing may leave a copy in the print queue.
- WebView2 crash reports (`EBWebView\Crashpad\reports` in the app's local data folder) can hold decrypted page memory. WebView2 has no supported switch, API or policy to turn them off (its documented browser flags, user data folder and policy pages list none; the feature request is MicrosoftEdge/WebView2Feedback#4966), and Microsoft advises against undocumented flags in production, so Dossier does not pass any. It deletes any dumps left there each time it starts; a dump written during a crash stays until the next start, and Windows may upload it according to its diagnostic-data setting.
- Auto-update needs the owner's signing key (see Download); until it is set up, installed copies cannot update themselves. A `.deb` install does not update itself.
- Backups made before a data-key rotation still open with the old passphrase and old recovery key: make a new backup and delete the old ones.
- A backup whose manifest is over 16 MB (about 100,000 files) or with a file over 2 GB is refused.
- The formal proofs are bounded (input sizes in `formal/RESULTS.md`) and cover the core rules, not the UI, OCR or AI quality. The TLA+ models have not been run with TLC (running the TLA+ tools was not permitted in this environment); the same models are checked by `formal/models`, and a smoke test runs the real lock code under racing threads.

## License

MIT. See [LICENSE](LICENSE).
