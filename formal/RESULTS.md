# Verification results

Last run: 2026-12-05, on Windows 11 with WSL Ubuntu 22.04 (Kani 0.68, CBMC 6.11, CaDiCaL), Rust 1.100.
The specification and the meaning of each property are in `docs/SPEC.md`.

## 1. Kani bounded proofs (`crates/pure`)

Each harness checks its property for **every** input up to the bound, on the same functions the app
calls. "Cover" lines are non-vacuity checks: each one proves that an interesting case (an accepted
path, a parsed date, a found link…) is reachable within the bound, so the proof is not true
merely because no input gets through.

All 12 harnesses: **VERIFICATION SUCCESSFUL**, every cover check satisfied.

| # | Harness | Inputs checked (all of them, up to the bound) | Covers | Time |
| --- | --- | --- | --- | --- |
| P1 | `backup::p1_restore_never_escapes_the_vault` | names of up to 12 bytes: one of 7 prefixes (none, `blobs/`, `vault.json`, `index.db`, `../`, `/`, `blobs/..`) then any of `. / \ : a 0` | 2 of 2 | 18 s |
| P2a | `recovery::p2_base32_shape` | every byte string of up to 4 bytes | — | 4 s |
| P2b | `recovery::p2_typed_key_normalizes_back` | every 2-byte key, each letter typed in either case, a space, dash or dot after each | — | 2 s |
| P2c | `recovery::p2_normalize_idempotent` | every Unicode character (so every string) | — | 1 s |
| P3 | `dates::p3_only_real_dates` | text of up to 10 bytes: one of 5 prefixes (none, `2024-`, `29/02/`, `31 Jan `, `2567-`) then any of `0 1 2 9 - /` and space | 2 of 2 | 812 s |
| P3b | `dates::p3_february` | every year 1900-2200 | — | 2 s |
| P4a | `links::p4_links_never_panic` | every body of up to 5 bytes over `[ ] : \| x` and space | 1 of 1 | 322 s |
| P4b | `links::p4_links_well_formed` | bodies of up to 10 bytes: `[[file:`, `[[page:` or `[[[[file:` then any of `[ ] : \| x` and space | 2 of 2 | 735 s |
| P5 | `tags::p5_tags_canonical` | every text of up to 5 characters over `#`, `a`, `B`, space, `-`, tab | 1 of 1 | 133 s |
| P6 | `status::p6_status_ranges_and_monotone` | every pair of `i64` day counts | — | 1 s |
| P7 | `scope::p7_scope_never_leaks` | every scope (tags, types) and document (tags, type) over a 3-name universe | 1 of 1 | 110 s |
| P8 | `net::p8_ai_only_on_this_pc` | URLs of up to 20 bytes: one of 5 prefixes (`http://localhost`, `http://127.0.0.1`, `http://[::1]`, `http://[::`, `https://`) then any of `. : / @ e ]` | 3 of 3 | 21 s |

To make the proofs finish, the date parser, link scanner, tag normalizer and recovery-key encoder were
rewritten without heap allocation (the app uses the same code). The new date parser and link scanner were
compared with the old ones on 2,000,000 and 3,000,000 random inputs. The scanner matched on every input;
the parser matched on every input except one class, where it is now stricter: `+5` is no longer read as a
month. The P5 tag bug in section 5 was found while making the tag normalizer provable.

Re-run: `bash formal/run-kani.sh` (one harness at a time, 20 min limit each, memory capped by
`ulimit -v`; set `KANI_MEM` in KB). On a 64 GB PC, the WSL VM restarted twice when CBMC grew past about
15 GB. Keep the cap at 12 GB or below.

## 2. Model checking (`formal/models`)

Exhaustive breadth-first search of every interleaving. The pre-fix models must fail, and they do,
with the shortest counter-example printed step by step (`cargo test -p dossier-models -- --nocapture`).

| Model | Threads / events | States | Result |
| --- | --- | --- | --- |
| Session, original code | unlock, Lock button, auto-lock timer, decrypted-file request, MCP request | 1,621 explored until the first violation | **fails** S2: auto-lock reads the idle time, the user unlocks, auto-lock locks the fresh vault (7 steps). Without the auto-lock thread it fails S1/S3: Lock during Unlock shows Unlocked with no vault behind it |
| Session, fixed (`transition` mutex; `last_activity` set before the session is visible; lock hands the teardown to a thread, unlock waits for it; vault lease) | unlock ×2, Lock, auto-lock, teardown thread, file request, MCP request | 5,925 (depth 28) | S1, S2, S3, S4 hold in every state |
| Session, fixed but unlock does not wait for the old teardown | same | first violation | **fails** S4: a second worker starts and the old teardown removes the new lease |
| Restore, original | restore steps, power cut at any step, retry | first violation in 2 steps | **fails** B1: a crash right after creating the target leaves a half vault |
| Restore, fixed (stage in `<dest>.restoring`, verify, one rename) | same | 52 | B1, B2 hold in every state |

The same two models are in TLA+ (`formal/tla/Session.tla`, `Restore.tla`, with `.cfg` files). TLC was
**not** run here: downloading and running the TLA+ tools jar was not permitted in this environment.

### Model-to-code conformance (smoke test)

`src-tauri/src/lib.rs` `tests::lock_unlock_and_auto_lock_race_safely` runs the real unlock, Lock and
auto-lock code from three threads on one vault (12 unlocks, about 20 locks and 1-4 auto-locks per run),
while a checker holding `transition` asserts S1 (session and MCP handle set together) and the in-use marker
part of S4, and the end state is checked (locked, teardowns joined, marker removed). Passed 5 of 5 runs.
It samples real timing, so it is evidence, not proof: a mutation that removes `wait_retired()` from unlock
was not caught (the race window is a few milliseconds). That case is covered by the model, which fails S4
without the wait.

## 3. Property tests (proptest, the real code)

| # | Property | Cases per run |
| --- | --- | --- |
| P9 | Seal then open returns the message; any one-bit change of nonce or ciphertext, another key or another AAD is refused | 256 |
| P10 | A stored blob never contains its plaintext and reads back exactly | 256 |
| P11 | Every real date 1900-2200, printed in 5 styles (ISO, `DD MON YYYY`, `MON D, YYYY`, Thai Buddhist era, `Y/M/D`), parses back to itself | 256 |
| P12 | Stored tags are canonical, unique and sorted, whatever was typed (Thai included) | 24 (each builds a vault) |
| P13 | Backup then restore gives the same documents, texts and pages, opened with the same passphrase | 24 |
| P14 | For random documents and token scopes, no MCP tool returns an out-of-scope document; its id answers "no document" | 16 (each starts a server) |

## 4. Test counts

`cargo test --workspace`: 42 core (with P9-P13), 4 MCP (with P14), 6 pure, 6 models, 1 app, all passing.
`cargo clippy --workspace --all-targets -- -D warnings`: clean. `pnpm typecheck`: clean.
User test pass in the real window (`docs/test-runs/`): 136 checks: 101 pass, 26 fixed, 0 fail, 9 not drivable.

## 5. Bugs this work found

| Found by | Bug | Fixed in |
| --- | --- | --- |
| Model checking (S1, S3) | Lock pressed while an unlock finishes: Unlocked shown with no vault; MCP outliving the lock | `src-tauri/src/lib.rs` (`transition` mutex) |
| Model checking (S2) | Auto-lock locking a vault right after it was unlocked | same |
| Model checking (B1) | Power cut during restore left a half vault that blocked a retry; on error the user's empty folder was deleted | `crates/core/src/backup.rs` (staged restore) |
| Writing P4 | `[[[[file:x]]` gave no link | `crates/pure/src/links.rs` |
| Writing P5 for Kani | `# #tax` stored as a second spelling of `tax` | `crates/pure/src/tags.rs` |
| User test pass, then P8 | `http://[::1]:11434` refused | `crates/pure/src/net.rs` |

## 6. Not verified

The UI, OCR and AI answer quality (see the test plan and the README benchmarks); the internals of the
crypto libraries, SQLCipher, OpenSSL, the compiler and the OS; anything beyond the Kani bounds above; the
mapping from the models to the code, which was checked by reading.
