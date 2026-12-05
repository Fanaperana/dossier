---------------------------- MODULE Session ----------------------------
(* The lock/unlock lifecycle of the Dossier desktop app (src-tauri/src/lib.rs),
   fixed design: open_session, AppState::lock and the auto-lock decision all run under
   one mutex (`transition`), and last_activity is refreshed before the session is visible.

   Threads: U = an unlock finishing, L = the Lock button, A = the auto-lock thread,
   P = a decrypted-file request (reads session), M = an MCP request (reads mcp).
   Same model as formal/models/src/session.rs (fixed = true), which is checked exhaustively
   by `cargo test -p dossier-models`. Check this file with:
     java -cp tla2tools.jar tlc2.TLC -config Session.cfg Session.tla               *)
EXTENDS Naturals

CONSTANTS V, None   \* the vault being unlocked; a value that is not a vault

VARIABLES session, mcp, worker, ui, fresh, mutex,
          u, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked

vars == <<session, mcp, worker, ui, fresh, mutex, u, l, a, aStale, aUnlocked,
          p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>

Busy == (u \notin {"idle", "done"}) \/ (l \notin {"idle", "done"}) \/ (a \notin {"idle", "done"})
QuietLocked == ui = "Locked" /\ ~Busy

Init == /\ session = None /\ mcp = None /\ worker = None /\ ui = "Locked"
        /\ fresh = FALSE /\ mutex = "none"
        /\ u = "idle" /\ l = "idle" /\ a = "idle" /\ aStale = FALSE /\ aUnlocked = FALSE
        /\ p = "idle" /\ pRef = None /\ pLocked = FALSE
        /\ m = "idle" /\ mRef = None /\ mLocked = FALSE
        /\ badAuto = FALSE /\ leaked = FALSE

\* ---- U: open_session -------------------------------------------------------------
UTake    == u = "idle" /\ mutex = "none" /\ mutex' = "U" /\ u' = "fresh"
            /\ UNCHANGED <<session, mcp, worker, ui, fresh, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
UFresh   == u = "fresh" /\ fresh' = TRUE /\ u' = "worker"
            /\ UNCHANGED <<session, mcp, worker, ui, mutex, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
UWorker  == u = "worker" /\ worker' = V /\ u' = "mcp"
            /\ UNCHANGED <<session, mcp, ui, fresh, mutex, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
UMcp     == u = "mcp" /\ mcp' = V /\ u' = "session"
            /\ UNCHANGED <<session, worker, ui, fresh, mutex, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
USession == u = "session" /\ session' = V /\ ui' = "Unlocked" /\ mutex' = "none" /\ u' = "done"
            /\ UNCHANGED <<mcp, worker, fresh, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>

\* ---- L: AppState::lock under the mutex -------------------------------------------------
LTake  == l = "idle" /\ mutex = "none" /\ mutex' = "L" /\ l' = "mcp"
          /\ UNCHANGED <<session, mcp, worker, ui, fresh, u, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
LMcp   == l = "mcp" /\ mcp' = None /\ l' = "take"
          /\ UNCHANGED <<session, worker, ui, fresh, mutex, u, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
LTakeS == l = "take" /\ session' = None /\ worker' = IF worker = session THEN None ELSE worker
          /\ ui' = "Locked" /\ mutex' = "none" /\ l' = "done"
          /\ UNCHANGED <<mcp, fresh, u, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>

\* ---- A: auto-lock: read and decide under the mutex ---------------------------------------
ATake   == a = "idle" /\ mutex = "none" /\ mutex' = "A"
           /\ aStale' = ~fresh /\ aUnlocked' = (session # None) /\ a' = "decide"
           /\ UNCHANGED <<session, mcp, worker, ui, fresh, u, l, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>
ADecide == a = "decide" /\
           IF aUnlocked /\ aStale
           THEN /\ badAuto' = (badAuto \/ fresh) /\ mcp' = None /\ session' = None
                /\ worker' = None /\ ui' = "Locked" /\ mutex' = "none" /\ a' = "done"
                /\ UNCHANGED <<fresh, u, l, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, leaked>>
           ELSE /\ mutex' = "none" /\ a' = "done"
                /\ UNCHANGED <<session, mcp, worker, ui, fresh, u, l, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>

\* ---- P and M: requests read a reference, then respond ------------------------------------
PRead  == p = "idle" /\ pRef' = session /\ pLocked' = QuietLocked /\ p' = "respond"
          /\ UNCHANGED <<session, mcp, worker, ui, fresh, mutex, u, l, a, aStale, aUnlocked, m, mRef, mLocked, badAuto, leaked>>
PResp  == p = "respond" /\ leaked' = (leaked \/ (pLocked /\ pRef # None)) /\ p' = "done"
          /\ UNCHANGED <<session, mcp, worker, ui, fresh, mutex, u, l, a, aStale, aUnlocked, pRef, pLocked, m, mRef, mLocked, badAuto>>
MRead  == m = "idle" /\ mRef' = mcp /\ mLocked' = QuietLocked /\ m' = "respond"
          /\ UNCHANGED <<session, mcp, worker, ui, fresh, mutex, u, l, a, aStale, aUnlocked, p, pRef, pLocked, badAuto, leaked>>
MResp  == m = "respond" /\ leaked' = (leaked \/ (mLocked /\ mRef # None)) /\ m' = "done"
          /\ UNCHANGED <<session, mcp, worker, ui, fresh, mutex, u, l, a, aStale, aUnlocked, p, pRef, pLocked, mRef, mLocked, badAuto>>

Next == UTake \/ UFresh \/ UWorker \/ UMcp \/ USession \/ LTake \/ LMcp \/ LTakeS
        \/ ATake \/ ADecide \/ PRead \/ PResp \/ MRead \/ MResp
        \/ (u = "done" /\ l = "done" /\ a = "done" /\ p = "done" /\ m = "done" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

\* S1: when no transition runs, Locked means nothing is open, Unlocked means all three agree.
Consistent == ~Busy =>
                /\ (ui = "Locked"   => session = None /\ mcp = None /\ worker = None)
                /\ (ui = "Unlocked" => session # None /\ mcp = session /\ worker = session)
\* S2: auto-lock never locks a vault unlocked after the idle time was measured.
NoStaleAutoLock == ~badAuto
\* S3: a request that starts while the app shows Locked gets no data.
NothingAfterLock == ~leaked

=============================================================================
