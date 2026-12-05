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
MCP server reads), `worker ∈ {None} ∪ Vault` (the background job thread), the screen
`ui ∈ {Locked, Unlocked}`, `last_activity`, and the mutex `transition`.

A **token** is `(id, name, H_k(secret), scope, expires_at, revoked)` with
`scope = (tags_any, types_any, read_files, write)`.

## 2. Operations

| Operation | Pre | Post |
| --- | --- | --- |
| `create(D, name, p)` | `D/vault.json` absent; `|p| ≥ 8`; `name ≠ ""` | New `DEK`; `vault.json` written atomically; recovery key returned once |
| `unlock(D, p)` | `vault.json` present | `Open(KEK_p, Wp) = DEK` or `BadKey`; index opened with the derived key |
| `unlock_recovery(D, r)` | as above | `Open(KEK_r, Wr) = DEK` or `BadKey`, with `r` normalized (P2) |
| `lock()` | — | `mcp = None`, then `session = None`, then the worker stopped; keys zeroized on last drop |
| `apply(actor, change)` | vault unlocked | change applied (transaction where possible) **and** one audit row `(time, actor, action, target, detail)` without secrets |
| `import(bytes)` | type supported, `0 < |bytes| ≤ 80 MB` | one document per distinct `bytes` (dedupe by BLAKE3) |
| `replace_file(id, bytes)` | document exists | old file kept as a version, new file current |
| `export(out)` | vault unlocked | `out` is a zip of `vault.json`, `index.db` (after a WAL checkpoint under the index lock) and all blobs, plus `manifest.json` with BLAKE3 of every entry; written to `out.tmp` then renamed |
| `restore(f, D')` | `D'` absent or empty | staged in `D'.restoring`, every entry checked (P1) and hashed, renamed to `D'` |
| MCP call with token `t` | `t` valid, not revoked, not expired | results limited to documents `d` with `allows(t.scope, d)` (P7, P14) |

## 3. Security invariants

| # | Invariant | Method | Where |
| --- | --- | --- | --- |
| P1 | A backup entry written on restore never leaves the vault folder: `entry_allowed(n) ⇒ n ∈ {vault.json, index.db} ∪ blobs/[0-9a-f]{2}/[0-9a-f]+`, so no `..`, `\`, `:` or leading `/` | K | `crates/pure/src/backup.rs` |
| P2 | Recovery keys: the encoding has length `⌈8n/5⌉` over the Crockford alphabet; a key retyped in lower case with spaces normalizes back to itself; `normalize` is idempotent and yields only `[0-9A-Z]` without O, I, L | K | `crates/pure/src/recovery.rs` |
| P7 | No scope leak (logic): if a scope lists tags and a document has none of them, or lists types and the document's type is not one of them, the document is not allowed; an empty scope allows all; removing a limit never allows less | K | `crates/pure/src/scope.rs` |
| P8 | The AI is only reached on this PC: `is_loopback(u) ⇒` the host of `u` is exactly `127.0.0.1`, `localhost` or `[::1]` and is followed by `:`, `/` or the end | K | `crates/pure/src/net.rs` |
| P9 | Integrity: `Open(k, Seal(k, m, a), a) = m`; any one-bit change of nonce or ciphertext, another key or another AAD is refused | P | `crates/core/src/properties.rs` |
| P10 | At rest: a blob file never contains its plaintext; whole-vault scans find no document text in any file of the vault folder | P, T | `properties.rs`, `vault.rs` tests, `backup.rs` tests |
| P14 | No scope leak (end to end): for random documents and scopes, every MCP tool (`search_documents`, `list_expiring`, `get_document`, `read_document_text`, `get_document_file`) returns only in-scope documents; an out-of-scope id answers "no document" | P | `crates/mcp/src/tests.rs` |
| S1 | Consistency: when no lock, unlock or auto-lock is running, `ui = Locked ⇔ session = mcp = worker = None`, and `ui = Unlocked ⇒ session = mcp = worker ≠ None` | M | `formal/models/src/session.rs`, `formal/tla/Session.tla` |
| S2 | Auto-lock never locks a vault the user unlocked after the idle time was measured | M | same |
| S3 | A decrypted-file or MCP request that starts while the app shows Locked gets no data | M | same |
| B1 | Restore is all or nothing under power loss: when no restore runs, the target is absent or a complete vault, never partial | M | `formal/models/src/backup.rs`, `formal/tla/Restore.tla` |
| B2 | A restore never completes from a damaged backup | M, T | same; `backup.rs` tests |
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

## 5. Trusted base and limits

These are assumed, not verified here: the RustCrypto `chacha20poly1305`, `argon2` and `blake3`
crates, SQLCipher and OpenSSL, the Rust compiler and standard library, Windows and WebView2, and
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

## 6. Bugs found by this work

| Found by | Bug | Fix |
| --- | --- | --- |
| M (S1, S3) | Lock pressed while an unlock finishes: the app showed Unlocked with no vault behind it (every action failed), and the MCP handle could outlive the lock | `transition` mutex around unlock, lock and the auto-lock decision (`src-tauri/src/lib.rs`) |
| M (S2) | Auto-lock could lock a vault right after it was unlocked (idle time read from the lock-screen wait) | `last_activity` refreshed before the session is visible; auto-lock decides under `transition` |
| M (B1) | A power cut during restore left a half vault that also blocked a retry ("folder not empty"); on error the user's chosen empty folder was deleted | Staged restore into `D'.restoring` + one rename; only the staging folder is ever removed |
| T (writing P4) | `[[[[file:x]]` (extra brackets) gave no link | Innermost `[[` is used |
| T (user test pass, P8) | `http://[::1]:11434` was refused: the host was cut at the first colon | Byte comparison against the three hosts; P8 covers IPv6 |
| K (making P5 provable) | `# #tax` was stored as the tag `#tax` (shown `##tax`), a second spelling of `tax`: only one `#` run was stripped | Leading `#` and spaces in any mix are dropped; P5 proves idempotence and no leading `#` |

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
