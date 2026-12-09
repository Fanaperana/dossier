# Dossier: formal specification

This document states what Dossier guarantees, precisely enough to be checked, and says how each
guarantee is checked. It covers the security and data core. The UI is covered by the user test
plan (`docs/TEST-PLAN.md`, results in `docs/test-runs/`), not by proofs.

Verification methods, strongest first:

| Code | Method | What it gives |
| --- | --- | --- |
| **K** | Kani bounded model checking (`crates/pure`, `formal/run-kani.sh`) | The property holds for **every** input up to the stated size, on the real code |
| **M** | Exhaustive explicit-state model checking (`formal/models`, `cargo test -p dossier-models`) and TLA+ (`formal/tla`) | The property holds in **every** reachable state of a model of the protocol |
| **P** | Property-based testing (proptest) on the real stack | The property holds on hundreds of random inputs; a failure shrinks to a minimal case |
| **T** | Unit and integration tests | The property holds on the chosen examples |

## 1. State

A **vault** is a folder `D` with:

- `D/vault.json` = `(id, name, kdf, Wp, kdf_r, Wr)` where `Wp = Seal(KEK_p, DEK)` and
  `Wr = Seal(KEK_r, DEK)`, `KEK_p = Argon2id(passphrase, salt)`, `KEK_r = Argon2id(normalize(recovery_key), salt_r)`.
  `DEK` is 32 random bytes. `vault.json` is the only plaintext file.
- `D/index.db`: an SQLCipher database keyed with `derive(DEK, "dossier 2026 index database")`.
  It holds documents (facts, extracted text, tags, embeddings), pages, links, packs, tokens
  (as keyed hashes), settings and the audit log.
- `D/blobs/xx/n`: one file per stored byte string `m`, where
  `n = hex(BLAKE3_keyed(derive(DEK, "… blob names"), m))[0..40]`, `xx = n[0..2]`, and the file is
  `"DSB1" ‖ nonce ‖ XChaCha20-Poly1305(derive(DEK, "… blob encryption"), nonce, m, aad = n)`.

The **app** (Tauri shell) has: `session ∈ {None} ∪ Vault`, `mcp ∈ {None} ∪ Vault` (the handle the
MCP server reads), `worker ∈ {None} ∪ Vault` (the background job thread), `stopping` (a worker told
to stop at lock and not joined yet), the in-use `lease`, the screen `ui ∈ {Locked, Unlocked}`,
`last_activity` (set by an unlock and by real input through `touch` only; commands do not count),
and the mutex `transition`.

A **token** is `(id, name, H_k(secret), scope, expires_at, revoked)` with
`scope = (tags_any, types_any, read_files, write)`.

## 2. Operations

| Operation | Pre | Post |
| --- | --- | --- |
| `create(D, name, p)` | `D/vault.json` absent; `|p| ≥ 8`; `name ≠ ""` | New `DEK`; `vault.json` written atomically; recovery key returned once |
| `unlock(D, p)` | `vault.json` present | `Open(KEK_p, Wp) = DEK` or `BadKey`; index opened with the derived key |
| `unlock_recovery(D, r)` | as above | `Open(KEK_r, Wr) = DEK` or `BadKey`, with `r` normalized (P2) |
| `lock()` | — | under `transition`: `mcp = None`, then `session = None`, then the worker and AI calls told to stop (cancel flags); "locked" is shown; a teardown thread then joins the worker, ends the built-in AI helper, drops the lease and the vault (keys zeroized on last drop). An unlock waits for that teardown |
| `change_passphrase(c, p)` | vault unlocked; `c` is the passphrase **or** the recovery key and unwraps the session's `DEK` | `Wp = Seal(KEK_p', DEK)`, same `DEK` (old copies of `vault.json` still open with the old passphrase) |
| `rotate(D, c, p)` | vault locked; `c` unwraps `DEK` | new `DEK'`; every blob re-encrypted under `DEK'` (new names), index copied under `DEK'` with the names rewritten, tokens revoked, `vault.json` wrapped by `p` and a new recovery key (returned once); `vault.json` replaced atomically (commit), then old index and blobs removed. Journal `rotation.json` + `rotation-new.txt`: the next unlock finishes a committed rotation or undoes an uncommitted one |
| `apply(actor, change)` | vault unlocked | change applied (transaction where possible) **and** one audit row `(time, actor, action, target, detail)` without secrets |
| `import(bytes)` | type supported, `0 < |bytes| ≤ 80 MB` | one document per distinct `bytes` (dedupe by BLAKE3) |
| `replace_file(id, bytes)` | document exists | old file kept as a version, new file current |
| `export(out)` | vault unlocked; `out` not in a system folder | `out` is a zip of `vault.json`, `index.db` (after a WAL checkpoint under the index lock) and all blobs, plus `manifest.json` with BLAKE3 of every entry and `mac = BLAKE3_keyed(derive(DEK, "… backup manifest"), manifest without mac)`; written to `out.tmp` then renamed |
| `restore(f, D')` | `D'` absent or empty | staged in `D'.restoring`, every entry checked (P1) and hashed, the manifest kept as `restored-manifest.json`, renamed to `D'`. The first unlock checks the MAC with the unwrapped `DEK`: a bad MAC refuses the unlock, a missing one (older backup) opens with a warning |
| MCP call with token `t` | `t` valid, not revoked, not expired | results limited to documents `d` with `allows(t.scope, d)` (P7, P14) |

## 3. Security invariants

| # | Invariant | Method | Where |
| --- | --- | --- | --- |
| P1 | A backup entry written on restore never leaves the vault folder: `entry_allowed(n) ⇒ n ∈ {vault.json, index.db} ∪ blobs/[0-9a-f]{2}/[0-9a-f]+`, so no `..`, `\`, `:` or leading `/` | K | `crates/pure/src/backup.rs` |
| P2 | Recovery keys: the encoding has length `⌈8n/5⌉` over the Crockford alphabet; a key retyped in lower case with spaces normalizes back to itself; `normalize` is idempotent and yields only `[0-9A-Z]` without O, I, L | K | `crates/pure/src/recovery.rs` |
| P7 | No scope leak (logic): if a scope lists tags and a document has none of them, or lists types and the document's type is not one of them, the document is not allowed; an empty scope allows all; removing a limit never allows less | K | `crates/pure/src/scope.rs` |
| P8 | The AI is only reached on this PC. Ollama backend: `is_loopback(u) ⇒` the host of `u` is exactly `127.0.0.1`, `localhost` or `[::1]` and is followed by `:`, `/` or the end. Built-in backend: the helper `dossier-ai` is a child process spoken to over stdin/stdout; it has no network code and gets only the job's text and images, never a key. The app also runs it once with `--version` and `--devices` (its build and GPU memory, for Settings), with no job data. Installers ship it next to the app (Tauri sidecar, `tauri.sidecar.conf.json`) | K (Ollama), review (built-in) | `crates/pure/src/net.rs`; `crates/ai-helper` |
| N2 | Model downloads reach only Hugging Face: the first URL and every redirect hop must be `https://` on `huggingface.co`, `*.huggingface.co` or `*.hf.co` (no user info, no port), checked before each request; a file is used only after its exact size and SHA-256 (pinned with the commit in `models.json`) match; a file that fails is removed. Downloads start only when the user asks | T | `ai/models.rs` tests `downloads_only_go_to_hugging_face`, `a_file_that_fails_its_check_is_removed_and_a_good_one_is_used`, `unknown_files_are_not_imported` |
| S7 | Lock ends the built-in AI helper: a call in flight sees the cancel flag within 100 ms and ends the process (its memory may hold the job's text); the teardown ends it too before an unlock can start a new session, and all model memory is freed | T, review | `ai/builtin.rs` `call`/`stop`, `src-tauri/src/lib.rs` `retire` |
| P9 | Integrity: `Open(k, Seal(k, m, a), a) = m`; any one-bit change of nonce or ciphertext, another key or another AAD is refused | P | `crates/core/src/properties.rs` |
| P10 | At rest: a blob file never contains its plaintext; whole-vault scans find no document text in any file of the vault folder | P, T | `properties.rs`, `vault.rs` tests, `backup.rs` tests |
| P14 | No scope leak (end to end): for random documents and scopes, every MCP tool (`search_documents`, `list_expiring`, `get_document`, `read_document_text`, `get_document_file`) returns only in-scope documents; an out-of-scope id answers "no document" | P | `crates/mcp/src/tests.rs` |
| S1 | Consistency: when no lock, unlock or auto-lock is running, `ui = Locked ⇔ session = mcp = worker = None`, and `ui = Unlocked ⇒ session = mcp = worker ≠ None` | M | `formal/models/src/session.rs`, `formal/tla/Session.tla` |
| S2 | Auto-lock never locks a vault the user unlocked after the idle time was measured | M | same |
| S3 | A decrypted-file or MCP request that starts while the app shows Locked gets no data | M | same |
| S4 | Never two workers on a vault at once (a new one while the old one is still stopping), and no worker, running or stopping, without the in-use lease | M | same |
| S5 | Only real input and an unlock count as activity: a command does not refresh `last_activity` | T | `src-tauri/src/lib.rs` test `commands_do_not_count_as_activity` |
| S6 | Lock does not wait for the AI: the worker's AI call in flight is cancelled and the worker joins in under 2 s (measured: 0.28 s, against 19.8 s before the fix with a fake Ollama that hangs); command AI calls give up at lock too | T | `jobs.rs` test `stop_cancels_an_ai_call_in_flight` |
| N1 | The AI client uses no proxy from the environment and follows no redirect | T | `crates/core/tests/ai_net.rs`, `ai.rs` test `redirects_are_not_followed` |
| K1 | After `rotate`, an old `vault.json` with the old passphrase opens nothing in the vault folder, the old recovery key fails, no old blob remains, tokens are revoked | T | `rotate.rs` tests |
| K2 | Rotation is crash-safe: stopped after any step (journal, blobs, index, commit), the vault opens with exactly the old or exactly the new secret, all documents readable, nothing of the rotation left behind | T | `rotate.rs` test `an_interrupted_rotation_opens_old_or_new` |
| B1 | Restore is all or nothing under power loss: when no restore runs, the target is absent or a complete vault, never partial | M | `formal/models/src/backup.rs`, `formal/tla/Restore.tla` |
| B2 | A restore never completes from a damaged backup | M, T | same; `backup.rs` tests |
| B3 | A backup changed on purpose (another `vault.json` swapped in with fixed-up plain hashes) does not open: the manifest MAC fails at the first unlock | T | `backup.rs` test `a_backup_with_a_swapped_key_file_is_refused_at_unlock` |
| U1 | Updates come only from the endpoint in `tauri.conf.json` (`https://github.com/Fanaperana/dossier/releases/latest/download/latest.json`, HTTPS) and are installed only when their minisign signature verifies against `plugins.updater.pubkey`; with an empty key the app offers no update. The app checks at most once a day and on request, downloads on the user's click and installs on "Restart to update" after a lock | review | `src-tauri/tauri.conf.json`, `src/lib/updates.ts`, `src-tauri/src/about.rs` |
| G1 | Diagnostics hold no personal data: errors are scrubbed when recorded (paths with user and file names, quoted text, digit runs of 4+, tokens, keys, e-mail addresses, URL paths and user info), kept in memory only (30 entries); vault lines are versions and counts; panics print only the scrubbed message | T | `diag.rs` tests, `about.rs` |
| G2 | WebView2 crash dumps left in the app's `EBWebView\Crashpad` folder are deleted at start; only that folder is touched | T | `about.rs` test `crash_reports_are_removed_and_nothing_else` |
| A1 | Every change through `change::apply` writes exactly one audit row; token secrets never appear in the audit log | T | `docs.rs`, `tokens.rs` tests |

## 4. Data invariants

| # | Invariant | Method | Where |
| --- | --- | --- | --- |
| P3 | Dates: `parse` never panics and returns only real calendar dates with `1900 ≤ year ≤ 2200`; February has 29 days exactly in leap years | K | `crates/pure/src/dates.rs` |
| P11 | Every real date printed as ISO, `DD MON YYYY`, `MON D, YYYY`, Thai Buddhist-era `DD/MM/YYYY+543` or `Y/M/D` parses back to itself | P | `properties.rs` |
| P4 | Links: parsing never panics; every link has kind `file` or `page`, a non-empty id without spaces, and appears once | K | `crates/pure/src/links.rs` |
| P5 | Tags: `normalize` is idempotent; a tag has no whitespace, no leading `#`, no upper case | K | `crates/pure/src/tags.rs` |
| P12 | Stored tags are canonical, unique and sorted, whatever was typed (incl. Thai) | P | `properties.rs` |
| P6 | Status: `days < 0 ⇔ Expired`, `0 ≤ days ≤ 90 ⇔ Expiring`, `days > 90 ⇔ Valid`, no date ⇔ NoExpiry; later expiry never gives a worse status | K | `crates/pure/src/status.rs` |
| P13 | Backup round trip: any vault restores to the same documents, texts and pages and opens with the same passphrase | P | `properties.rs` |
| D1 | The same bytes are one document | T | `docs.rs` tests |
| D2 | Editing a file never loses the old one (it becomes a version; restoring a version keeps the current one as a version) | T | `files.rs` tests |
| V1 | Upgrade: vaults written by 0.1.0 and 0.1.1 unlock, migrate to `db::SCHEMA_VERSION` and keep documents, file versions, pages, links, packs, picks, tokens and settings; a vault whose `vault.json` `format` or index `user_version` is newer than this app is refused with `NewerFormat` and its folder is left byte for byte as it was | T | `tests/upgrade.rs`, `keyfile.rs`, `vault.rs` tests |
| D3 | A delete never removes a blob that a concurrent import of the same bytes points at: "still used?" and the delete run under the index lock, and writers put the blob again under that lock | T | `docs.rs` test `delete_racing_an_import_of_the_same_bytes_keeps_the_blob` |

## 5. Trusted base and limits

These are assumed, not verified here: the RustCrypto `chacha20poly1305`, `argon2` and `blake3`
crates, SQLCipher and OpenSSL, the Rust compiler and standard library, Windows and WebView2,
`tauri-plugin-updater` (its signature check with `minisign-verify`) and GitHub Releases as the update host (an
attacker who has the owner's signing key and the repository can ship an update), and
Ollama (whose output is treated as untrusted input: it is parsed and cleaned, never executed).

- **K** proofs are bounded: inputs up to the sizes stated in each harness and listed in
  `formal/RESULTS.md` (for example 12 bytes for restore paths, 10 for dates, every Unicode
  character for recovery-key normalization). Every harness has `kani::cover!` checks proving that
  the interesting cases (an allowed path, a parsed date, a found link) are actually reached, so
  the proofs are not vacuous.
- **M** models abstract the code: each step names the line it stands for, but the mapping is checked
  by reading, not by a tool. Each model is also checked in its pre-fix form, where it must find the
  bug (tests `original_*` and `*_is_found_*`), which guards against a model too weak to fail.
- **P** gives evidence, not proof.
- The TLA+ files were written for TLC but TLC was not run in this environment (running a downloaded
  Java tool was not permitted). The same models are checked exhaustively by `dossier-models`.
- The UI, OCR and AI quality are outside this specification; see the test plan and the benchmarks in
  the README.
- Work in flight at lock: AI calls (worker and commands) are cancelled; other command work and MCP
  requests already running finish with their reference to the vault (milliseconds: index reads), then
  the keys are dropped. A cancelled AI request finishes on its own helper thread (at most 120 s) and
  holds only its request body (an excerpt of the document text, or a page image), not the keys.
- WebView2 may write crash dumps (`EBWebView\Crashpad\reports` in the app's data folder) that can hold
  decrypted page memory. No supported switch, API or policy turns them off (Microsoft's WebView2 browser-flag,
  user-data-folder and policy documentation list none; open request MicrosoftEdge/WebView2Feedback#4966), and
  undocumented flags are not passed. Dossier deletes leftover dumps at start (G2); upload follows the Windows
  diagnostic-data setting.

## 6. Bugs found by this work

| Found by | Bug | Fix |
| --- | --- | --- |
| M (S1, S3) | Lock pressed while an unlock finishes: the app showed Unlocked with no vault behind it (every action failed), and the MCP handle could outlive the lock | `transition` mutex around unlock, lock and the auto-lock decision (`src-tauri/src/lib.rs`) |
| M (S2) | Auto-lock could lock a vault right after it was unlocked (idle time read from the lock-screen wait) | `last_activity` refreshed before the session is visible; auto-lock decides under `transition` |
| M (B1) | A power cut during restore left a half vault that also blocked a retry ("folder not empty"); on error the user's chosen empty folder was deleted | Staged restore into `D'.restoring` + one rename; only the staging folder is ever removed |
| T (writing P4) | `[[[[file:x]]` (extra brackets) gave no link | Innermost `[[` is used |
| T (user test pass, P8) | `http://[::1]:11434` was refused: the host was cut at the first colon | Byte comparison against the three hosts; P8 covers IPv6 |
| K (making P5 provable) | `# #tax` was stored as the tag `#tax` (shown `##tax`), a second spelling of `tax`: only one `#` run was stripped | Leading `#` and spaces in any mix are dropped; P5 proves idempotence and no leading `#` |
| Review (N1) | AI requests followed `HTTP(S)_PROXY`/`ALL_PROXY` (ureq's default) and redirects, so a document could leave the PC despite `is_loopback` | `.proxy(None)`, `.max_redirects(0)`; a 3xx is an error |
| Review (S5) | Every command refreshed `last_activity`, so background reloads after worker events kept the vault from auto-locking | Only `touch` (pointer, key, wheel input, throttled) and an unlock count |
| Review (S6), M (S4) | Lock joined the worker on the UI thread, up to the 300 s AI timeout, with the keys still in memory | Lock is async: "locked" is sent first, the worker joins on a teardown thread; AI calls are cancellable (100 ms) and time out after 120 s. The model found that the next unlock must wait for that teardown (else two workers, and the old teardown removes the new lease) |
| Review | After a recovery-key unlock no new passphrase could be set (the old one was required) | The recovery key counts as "current"; the lock screen offers "Set a new passphrase" after a recovery unlock |
| Review (B3, K1, K2) | The backup manifest was not authenticated; a passphrase change kept the same data key, so an old `vault.json` plus an old leaked passphrase opened current data | Manifest MAC checked at the first unlock after restore; "Also replace the data key" (crash-safe rotation) in Settings, and a plain warning when only the passphrase changes |
| Review | Copy put recovery keys and tokens in clipboard history; Print did not say it spools | Copy warns and clears the clipboard after 60 s if it still holds the secret; Print says what it does |
| Review | Commands accepted any path | Save-original, add files, backup export and add-source refuse system folders (Windows, Program Files, ProgramData, Startup) |
| Review (D3) | Deleting a document could remove the blob of a concurrent import of the same bytes | Check and delete under the index lock; writers re-put under it |

## 7. How to re-run

```
cargo test -p dossier-pure                 # unit tests of the pure rules
cargo test -p dossier-models -- --nocapture  # model checking; prints counterexamples of the pre-fix models
cargo test -p dossier-core properties      # property tests
cargo test -p dossier-mcp                  # incl. P14 end-to-end no-leak
bash formal/run-kani.sh                    # Kani proofs (Linux or WSL with `cargo install kani-verifier && cargo kani setup`)
java -cp tla2tools.jar tlc2.TLC -config formal/tla/Session.cfg formal/tla/Session.tla
java -cp tla2tools.jar tlc2.TLC -config formal/tla/Restore.cfg formal/tla/Restore.tla
```

Results of the last run: `formal/RESULTS.md`.
