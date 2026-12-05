//! Exhaustive explicit-state model checking of Dossier's protocols.
//!
//! Each model is a small state machine whose steps mirror the real code line by line (the
//! comments name the code). The checker visits **every** reachable state (breadth first) and
//! checks the invariants in each; a violation comes back with the shortest trace that leads
//! to it. The TLA+ files in `formal/tla/` state the same models for TLC.
//!
//! Each model exists twice: as the code was (`fixed = false`), where the checker must find the
//! bug, and as the code is now (`fixed = true`), where it must find none.

pub mod backup;
pub mod checker;
pub mod session;
