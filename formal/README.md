# Formal verification of Dossier

The specification is `docs/SPEC.md`. This folder holds the machine-checked parts.

| Folder / file | What | How to run |
| --- | --- | --- |
| `../crates/pure` | The security and data rules as pure functions (used by `dossier-core`), with Kani proof harnesses P1–P8 | `bash formal/run-kani.sh` (Linux/WSL, Kani installed) |
| `models/` | Exhaustive explicit-state model checker and two models: the lock/unlock lifecycle (S1–S3) and crash-safe restore (B1–B2), each in its pre-fix form (must fail) and fixed form (must hold) | `cargo test -p dossier-models -- --nocapture` |
| `tla/` | The same two models in TLA+ for TLC | `java -cp tla2tools.jar tlc2.TLC -config tla/Session.cfg tla/Session.tla` |
| `../crates/core/src/properties.rs` | Property tests P9–P13 on the real crypto, database and backup | `cargo test -p dossier-core properties` |
| `../crates/mcp/src/tests.rs` (`no_leak`) | Property test P14: no MCP tool leaks an out-of-scope document | `cargo test -p dossier-mcp` |
| `RESULTS.md` | The results of the last run | — |

Install Kani (once, Linux or WSL): `cargo install --locked kani-verifier && cargo kani setup`.
