//! The lock/unlock lifecycle (`src-tauri/src/lib.rs`: `open_session`, `AppState::lock`,
//! `start_auto_lock`) with the threads that touch it running interleaved:
//!
//! - **U**: an unlock finishing (`open_session`),
//! - **L**: the user pressing Lock (`vault_lock` → `AppState::lock`),
//! - **A**: the auto-lock thread, after the user sat idle on the lock screen,
//! - **P**: a decrypted-file request (`protocol.rs`, reads `session`),
//! - **M**: an MCP request (`crates/mcp`, reads the `mcp` handle),
//! - **R**: the teardown thread a lock starts (`AppState::retire`): it joins the stopped worker
//!   and then drops the vault's in-use lease, after "locked" is already shown.
//!
//! Activity: only an unlock (`fresh`) and real input (`touch`, not modelled: it only makes the
//! idle time shorter) refresh `last_activity`; commands do not (`AppState::vault`).
//!
//! Invariants:
//! - **S1 consistent**: whenever no lock/unlock is in progress, the app shows Locked exactly
//!   when no session, no MCP handle and no worker exist for any vault, and shows Unlocked
//!   exactly when all three point at the same vault.
//! - **S2 no stale auto-lock**: auto-lock never locks a session the user unlocked after the
//!   idle time was measured.
//! - **S3 nothing new after lock**: a request that starts after the app shows Locked (and no
//!   unlock is in progress) gets no data.
//! - **S4 one worker, under the lease**: never two workers on the vault at once (a new one
//!   while the old one is still stopping), and no worker, running or stopping, without the
//!   in-use lease (the old teardown must not remove the lease of a new session).

use crate::checker::Model;

/// Sets a locking thread's program counter and what it took from the session.
type SetPc = fn(&mut State, u8, Option<u8>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ui {
    Locked,
    Unlocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct State {
    pub session: Option<u8>,
    pub mcp: Option<u8>,
    pub worker: Option<u8>,
    /// A worker told to stop but not joined yet (fixed design: the join runs after Locked).
    pub stopping: Option<u8>,
    /// The vault's in-use lease file exists.
    pub lease: bool,
    /// R: 0 nothing to tear down, 1 join the stopping worker, 2 drop the lease.
    pub r: u8,
    /// The user unlocked a second time after a lock, so lock-then-unlock is covered.
    pub again: bool,
    pub ui: Ui,
    /// `last_activity` is fresh (set by an unlock) or stale (idle on the lock screen).
    pub fresh: bool,
    /// The mutex that serializes transitions (fixed design only).
    pub mutex: Option<char>,
    pub u: u8,
    pub l: u8,
    pub a: u8,
    pub a_idle_stale: bool,
    pub a_unlocked: bool,
    pub l_taken: Option<u8>,
    pub a_taken: Option<u8>,
    pub p: u8,
    pub p_started_locked: bool,
    pub p_ref: Option<u8>,
    pub m: u8,
    pub m_started_locked: bool,
    pub m_ref: Option<u8>,
    pub bad_autolock: bool,
    pub leaked: bool,
}

pub struct Session {
    pub fixed: bool,
    /// Fixed design only: an unlock waits for the previous session's teardown to finish.
    pub wait_teardown: bool,
}

impl Session {
    /// The design in `src-tauri/src/lib.rs`.
    pub const FIXED: Session = Session { fixed: true, wait_teardown: true };
    /// The code before the `transition` mutex.
    pub const ORIGINAL: Session = Session { fixed: false, wait_teardown: false };
}

const DONE: u8 = 99;

impl State {
    fn busy(&self) -> bool {
        (self.u != 0 && self.u != DONE) || (self.l != 0 && self.l != DONE) || (self.a != 0 && self.a != DONE)
    }
}

impl Model for Session {
    type State = State;

    fn init(&self) -> Vec<State> {
        vec![State {
            session: None,
            mcp: None,
            worker: None,
            stopping: None,
            lease: false,
            r: 0,
            again: false,
            ui: Ui::Locked,
            fresh: false,
            mutex: None,
            u: 0,
            l: 0,
            a: 0,
            a_idle_stale: false,
            a_unlocked: false,
            l_taken: None,
            a_taken: None,
            p: 0,
            p_started_locked: false,
            p_ref: None,
            m: 0,
            m_started_locked: false,
            m_ref: None,
            bad_autolock: false,
            leaked: false,
        }]
    }

    fn next(&self, s: &State) -> Vec<(&'static str, State)> {
        let mut out = Vec::new();
        let free = |s: &State, who: char| s.mutex.is_none() || s.mutex == Some(who);
        let mut push = |label, n: State| out.push((label, n));
        const V: u8 = 1; // the vault being unlocked

        // U: open_session. Original order: worker, mcp, session, then last_activity.
        // Fixed order (under the mutex): wait for the old teardown, last_activity, lease,
        // worker, mcp, session.
        match (s.u, self.fixed) {
            (0, false) => push("U start worker", State { u: 1, worker: Some(V), lease: true, ..s.clone() }),
            (1, false) => push("U mcp = vault", State { u: 2, mcp: Some(V), ..s.clone() }),
            (2, false) => push("U session = vault", State { u: 3, session: Some(V), ..s.clone() }),
            (3, false) => push("U last_activity = now", State { u: DONE, fresh: true, ui: Ui::Unlocked, ..s.clone() }),
            (0, true) if s.mutex.is_none() => push("U take mutex", State { u: 1, mutex: Some('U'), ..s.clone() }),
            (1, true) if !self.wait_teardown || s.r == 0 => push("U old teardown done", State { u: 2, ..s.clone() }),
            (2, true) => push("U last_activity = now", State { u: 3, fresh: true, ..s.clone() }),
            (3, true) => push("U take lease", State { u: 4, lease: true, ..s.clone() }),
            (4, true) => push("U start worker", State { u: 5, worker: Some(V), ..s.clone() }),
            (5, true) => push("U mcp = vault", State { u: 6, mcp: Some(V), ..s.clone() }),
            (6, true) => push("U session = vault, release", State { u: DONE, session: Some(V), ui: Ui::Unlocked, mutex: None, ..s.clone() }),
            // Back on the lock screen, the user unlocks once more.
            (DONE, _) if !s.again && s.ui == Ui::Locked => push("U unlock again", State { u: 0, again: true, ..s.clone() }),
            _ => {}
        }

        // L: AppState::lock — mcp = None; old = session.take(); old.jobs.stop().
        // Fixed: the worker is only told to stop; R joins it after Locked is shown.
        let lock_steps = |s: &State, pc: u8, who: char| -> Option<(&'static str, State)> {
            let me = who;
            let (taken, set_pc): (Option<u8>, SetPc) = if who == 'L' {
                (s.l_taken, |n, pc, t| {
                    n.l = pc;
                    n.l_taken = t;
                })
            } else {
                (s.a_taken, |n, pc, t| {
                    n.a = pc;
                    n.a_taken = t;
                })
            };
            let mut n = s.clone();
            match pc {
                10 if self.fixed => {
                    if !free(s, me) {
                        return None;
                    }
                    n.mutex = Some(me);
                    set_pc(&mut n, 11, taken);
                    Some(("take mutex", n))
                }
                10 | 11 => {
                    n.mcp = None;
                    set_pc(&mut n, 12, taken);
                    Some(("mcp = None", n))
                }
                12 => {
                    let t = n.session.take();
                    if self.fixed && t.is_some() && n.worker == t {
                        // signal_stop: the worker stops at its next check; R joins it.
                        n.stopping = n.worker.take();
                        n.r = 1;
                    }
                    set_pc(&mut n, 13, t);
                    Some(("session.take()", n))
                }
                13 => {
                    if !self.fixed && taken.is_some() && n.worker == taken {
                        n.worker = None;
                    }
                    n.ui = Ui::Locked;
                    if self.fixed {
                        n.mutex = None;
                    }
                    set_pc(&mut n, DONE, None);
                    Some(("stop worker, show Locked", n))
                }
                _ => None,
            }
        };
        if s.l == 0 {
            push("L press Lock", State { l: 10, ..s.clone() });
        } else if let Some((label, n)) = lock_steps(s, s.l, 'L') {
            push(match label {
                "take mutex" => "L take mutex",
                "mcp = None" => "L mcp = None",
                "session.take()" => "L session.take()",
                _ => "L stop worker, show Locked",
            }, n);
        }

        // A: auto-lock. Original: read idle, then read unlocked, then lock.
        // Fixed: take the mutex, read both, decide, lock while still holding it.
        match (s.a, self.fixed) {
            (0, false) => push("A read idle", State { a: 1, a_idle_stale: !s.fresh, ..s.clone() }),
            (1, false) => push("A read unlocked", State { a: 2, a_unlocked: s.session.is_some(), ..s.clone() }),
            (2, false) => {
                if s.a_unlocked && s.a_idle_stale {
                    push("A decides to lock", State { a: 11, bad_autolock: s.fresh, ..s.clone() });
                } else {
                    push("A does nothing", State { a: DONE, ..s.clone() });
                }
            }
            (0, true) if s.mutex.is_none() => push("A take mutex, read both", State { a: 2, mutex: Some('A'), a_idle_stale: !s.fresh, a_unlocked: s.session.is_some(), ..s.clone() }),
            (2, true) => {
                if s.a_unlocked && s.a_idle_stale {
                    push("A decides to lock", State { a: 11, bad_autolock: s.fresh, ..s.clone() });
                } else {
                    push("A does nothing, release", State { a: DONE, mutex: None, ..s.clone() });
                }
            }
            (pc, _) if (11..=13).contains(&pc) => {
                if let Some((label, n)) = lock_steps(s, pc, 'A') {
                    push(match label {
                        "mcp = None" => "A mcp = None",
                        "session.take()" => "A session.take()",
                        _ => "A stop worker, show Locked",
                    }, n);
                }
            }
            _ => {}
        }

        // R: the teardown thread: join the stopped worker, then drop the lease.
        match s.r {
            1 => push("R join worker", State { r: 2, stopping: None, ..s.clone() }),
            2 => push("R drop lease", State { r: 0, lease: false, ..s.clone() }),
            _ => {}
        }

        // P: protocol request reads the session; M: MCP request reads the mcp handle.
        let quiet_locked = s.ui == Ui::Locked && !s.busy();
        if s.p == 0 {
            push("P request reads session", State { p: 1, p_ref: s.session, p_started_locked: quiet_locked, ..s.clone() });
        } else if s.p == 1 {
            let leaked = s.leaked || (s.p_started_locked && s.p_ref.is_some());
            push("P responds", State { p: DONE, leaked, ..s.clone() });
        }
        if s.m == 0 {
            push("M request reads mcp", State { m: 1, m_ref: s.mcp, m_started_locked: quiet_locked, ..s.clone() });
        } else if s.m == 1 {
            let leaked = s.leaked || (s.m_started_locked && s.m_ref.is_some());
            push("M responds", State { m: DONE, leaked, ..s.clone() });
        }
        out
    }

    fn check(&self, s: &State) -> Vec<&'static str> {
        let mut broken = Vec::new();
        if !s.busy() {
            let none = s.session.is_none() && s.mcp.is_none() && s.worker.is_none();
            let all = s.session.is_some() && s.mcp == s.session && s.worker == s.session;
            if (s.ui == Ui::Locked && !none) || (s.ui == Ui::Unlocked && !all) {
                broken.push("S1 consistent");
            }
        }
        if s.bad_autolock {
            broken.push("S2 no stale auto-lock");
        }
        if s.leaked {
            broken.push("S3 nothing new after lock");
        }
        if (s.worker.is_some() && s.stopping.is_some()) || ((s.worker.is_some() || s.stopping.is_some()) && !s.lease) {
            broken.push("S4 one worker, under the lease");
        }
        broken
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::{run, show};

    #[test]
    fn original_code_has_both_races() {
        let r = run(&Session::ORIGINAL);
        let (broken, trace) = r.violation.expect("the checker must find the race in the original code");
        println!("{} states; broken {broken:?}\n{}", r.states, show(&trace));
        assert!(broken.contains(&"S1 consistent") || broken.contains(&"S2 no stale auto-lock"));
    }

    #[test]
    fn stale_auto_lock_is_found_on_its_own() {
        // Same model without the Lock button: only the auto-lock race remains.
        let r = run(&NoButton(Session::ORIGINAL));
        let (broken, trace) = r.violation.expect("stale auto-lock must be found");
        println!("{}", show(&trace));
        assert!(broken.contains(&"S2 no stale auto-lock"));
    }

    #[test]
    fn lock_racing_unlock_is_found_on_its_own() {
        // Same model without the auto-lock thread: the Lock-vs-Unlock race remains (S1, and
        // with it an MCP request that is served while the app shows Locked: S3).
        let r = run(&NoAuto(Session::ORIGINAL));
        let (broken, trace) = r.violation.expect("lock/unlock race must be found");
        println!("{}", show(&trace));
        assert!(broken.contains(&"S1 consistent") || broken.contains(&"S3 nothing new after lock"));
    }

    struct NoAuto(Session);
    impl Model for NoAuto {
        type State = State;
        fn init(&self) -> Vec<State> {
            self.0.init().into_iter().map(|s| State { a: DONE, ..s }).collect()
        }
        fn next(&self, s: &State) -> Vec<(&'static str, State)> {
            self.0.next(s)
        }
        fn check(&self, s: &State) -> Vec<&'static str> {
            self.0.check(s)
        }
    }

    #[test]
    fn fixed_design_holds_in_every_state() {
        let r = run(&Session::FIXED);
        if let Some((broken, trace)) = &r.violation {
            panic!("{broken:?}\n{}", show(trace));
        }
        println!("fixed session model: {} states, depth {}, all invariants hold", r.states, r.max_depth);
        assert!(r.states > 100);
    }

    /// Lock shows Locked before the worker is joined; an unlock that does not wait for that
    /// teardown starts a second worker, and the old teardown removes the new session's lease.
    #[test]
    fn unlock_without_waiting_for_the_teardown_is_found() {
        let r = run(&Session { fixed: true, wait_teardown: false });
        let (broken, trace) = r.violation.expect("the missing wait must be found");
        println!("{}", show(&trace));
        assert!(broken.contains(&"S4 one worker, under the lease"));
    }

    /// The session model with the Lock button never pressed.
    struct NoButton(Session);
    impl Model for NoButton {
        type State = State;
        fn init(&self) -> Vec<State> {
            self.0.init().into_iter().map(|s| State { l: DONE, ..s }).collect()
        }
        fn next(&self, s: &State) -> Vec<(&'static str, State)> {
            self.0.next(s)
        }
        fn check(&self, s: &State) -> Vec<&'static str> {
            self.0.check(s)
        }
    }
}
