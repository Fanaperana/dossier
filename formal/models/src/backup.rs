//! Restoring a backup (`crates/core/src/backup.rs::restore`) with the power cut at any point,
//! then the user trying again.
//!
//! Files are written in manifest order (`blobs/…`, `index.db`, `vault.json`); any one of them
//! may be damaged in the backup. A crash stops the process between any two steps; the disk
//! keeps what was written. The user may then retry once.
//!
//! Invariants, checked whenever no restore is running:
//! - **B1 all or nothing**: the target folder is either absent or a complete vault, never a
//!   partial one (a partial one cannot be opened and blocks a retry: "folder not empty").
//! - **B2 never from a damaged backup**: a complete vault never contains a damaged file.

use crate::checker::Model;

pub const FILES: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dest {
    Absent,
    /// Some files written to the target folder itself.
    Partial(u8),
    Complete,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct State {
    pub damaged: Option<u8>,
    pub dest: Dest,
    /// Fixed design: files go to a staging folder next to the target first.
    pub staging: Option<u8>,
    pub running: bool,
    pub written: u8,
    pub attempts: u8,
    pub refused: bool,
}

pub struct Restore {
    pub fixed: bool,
}

impl Model for Restore {
    type State = State;

    fn init(&self) -> Vec<State> {
        let mut v = vec![None];
        v.extend((0..FILES).map(Some));
        v.into_iter()
            .map(|damaged| State { damaged, dest: Dest::Absent, staging: None, running: false, written: 0, attempts: 0, refused: false })
            .collect()
    }

    fn next(&self, s: &State) -> Vec<(&'static str, State)> {
        let mut out = Vec::new();
        if !s.running {
            if s.attempts < 2 && s.dest != Dest::Complete {
                let mut n = State { attempts: s.attempts + 1, written: 0, ..s.clone() };
                if self.fixed {
                    // A stale staging folder from a crash is removed first.
                    n.staging = None;
                    if s.dest != Dest::Absent {
                        out.push(("start: refused (target is a vault)", State { refused: true, ..n }));
                    } else {
                        out.push(("start: create staging folder", State { staging: Some(0), running: true, ..n }));
                    }
                } else if s.dest != Dest::Absent {
                    out.push(("start: refused (folder not empty)", State { refused: true, ..n }));
                } else {
                    out.push(("start: create target folder", State { dest: Dest::Partial(0), running: true, ..n }));
                }
            }
            return out;
        }
        // Power cut: the process stops, the disk keeps what was written.
        out.push(("CRASH", State { running: false, written: 0, ..s.clone() }));
        if s.written < FILES {
            let i = s.written;
            if s.damaged == Some(i) {
                // Damaged file: remove what this attempt wrote, report an error.
                let n = if self.fixed { State { staging: None, running: false, ..s.clone() } } else { State { dest: Dest::Absent, running: false, ..s.clone() } };
                out.push(("file damaged: clean up, error", n));
            } else {
                let w = i + 1;
                let n = if self.fixed { State { staging: Some(w), written: w, ..s.clone() } } else { State { dest: Dest::Partial(w), written: w, ..s.clone() } };
                out.push(("verify + write next file", n));
            }
        } else if self.fixed {
            out.push(("rename staging -> target", State { staging: None, dest: Dest::Complete, running: false, ..s.clone() }));
        } else {
            out.push(("done", State { dest: Dest::Complete, running: false, ..s.clone() }));
        }
        out
    }

    fn check(&self, s: &State) -> Vec<&'static str> {
        let mut broken = Vec::new();
        if !s.running {
            if matches!(s.dest, Dest::Partial(_)) {
                broken.push("B1 all or nothing");
            }
            if s.dest == Dest::Complete && s.damaged.is_some() {
                broken.push("B2 never from a damaged backup");
            }
        }
        broken
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::{run, show};

    #[test]
    fn original_restore_can_leave_a_half_vault() {
        let r = run(&Restore { fixed: false });
        let (broken, trace) = r.violation.expect("a crash mid-restore must be found");
        println!("{}", show(&trace));
        assert!(broken.contains(&"B1 all or nothing"));
    }

    #[test]
    fn staged_restore_is_all_or_nothing() {
        let r = run(&Restore { fixed: true });
        if let Some((broken, trace)) = &r.violation {
            panic!("{broken:?}\n{}", show(trace));
        }
        println!("fixed restore model: {} states, all invariants hold", r.states);
        assert!(r.states > 20);
    }
}
