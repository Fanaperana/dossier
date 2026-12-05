---------------------------- MODULE Session ----------------------------
(* The lock/unlock lifecycle of the Dossier desktop app (src-tauri/src/lib.rs),
   fixed design: open_session, AppState::lock and the auto-lock decision all run under
   one mutex (`transition`), and last_activity is refreshed before the session is visible.
   A lock only tells the worker to stop and shows Locked; a teardown thread (R) joins the
   worker and then drops the vault's in-use lease. An unlock waits for that teardown first.

   Threads: U = an unlock finishing (twice: unlock, lock, unlock again), L = the Lock button,
   A = the auto-lock thread, R = the teardown a lock starts, P = a decrypted-file request
   (reads session), M = an MCP request (reads mcp).
   Same model as formal/models/src/session.rs (Session::FIXED), which is checked exhaustively
   by `cargo test -p dossier-models`. Check this file with:
     java -cp tla2tools.jar tlc2.TLC -config Session.cfg Session.tla               *)
EXTENDS Naturals

CONSTANTS V, None   \* the vault being unlocked; a value that is not a vault

VARIABLES session, mcp, worker, stopping, lease, r, again, ui, fresh, mutex,
          u, l, a, aStale, aUnlocked, p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked

vars == <<session, mcp, worker, stopping, lease, r, again, ui, fresh, mutex, u, l, a, aStale, aUnlocked,
          p, pRef, pLocked, m, mRef, mLocked, badAuto, leaked>>

\* Everything the requests and the teardown own; UNCHANGED shorthands.
req  == <<p, pRef, pLocked, m, mRef, mLocked, leaked>>
auto == <<a, aStale, aUnlocked, badAuto>>

Busy == (u \notin {"idle", "done"}) \/ (l \notin {"idle", "done"}) \/ (a \notin {"idle", "done"})
QuietLocked == ui = "Locked" /\ ~Busy

Init == /\ session = None /\ mcp = None /\ worker = None /\ stopping = None /\ lease = FALSE
        /\ r = "none" /\ again = FALSE /\ ui = "Locked"
        /\ fresh = FALSE /\ mutex = "none"
        /\ u = "idle" /\ l = "idle" /\ a = "idle" /\ aStale = FALSE /\ aUnlocked = FALSE
        /\ p = "idle" /\ pRef = None /\ pLocked = FALSE
        /\ m = "idle" /\ mRef = None /\ mLocked = FALSE
        /\ badAuto = FALSE /\ leaked = FALSE

\* ---- U: open_session ---------------------------------------------------------------
UTake    == u = "idle" /\ mutex = "none" /\ mutex' = "U" /\ u' = "wait"
            /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, again, ui, fresh, l>> /\ UNCHANGED auto /\ UNCHANGED req
UWait    == u = "wait" /\ r = "none" /\ u' = "fresh"     \* the previous session's teardown is done
            /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, again, ui, fresh, mutex, l>> /\ UNCHANGED auto /\ UNCHANGED req
UFresh   == u = "fresh" /\ fresh' = TRUE /\ u' = "lease"
            /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, again, ui, mutex, l>> /\ UNCHANGED auto /\ UNCHANGED req
ULease   == u = "lease" /\ lease' = TRUE /\ u' = "worker"
            /\ UNCHANGED <<session, mcp, worker, stopping, r, again, ui, fresh, mutex, l>> /\ UNCHANGED auto /\ UNCHANGED req
UWorker  == u = "worker" /\ worker' = V /\ u' = "mcp"
            /\ UNCHANGED <<session, mcp, stopping, lease, r, again, ui, fresh, mutex, l>> /\ UNCHANGED auto /\ UNCHANGED req
UMcp     == u = "mcp" /\ mcp' = V /\ u' = "session"
            /\ UNCHANGED <<session, worker, stopping, lease, r, again, ui, fresh, mutex, l>> /\ UNCHANGED auto /\ UNCHANGED req
USession == u = "session" /\ session' = V /\ ui' = "Unlocked" /\ mutex' = "none" /\ u' = "done"
            /\ UNCHANGED <<mcp, worker, stopping, lease, r, again, fresh, l>> /\ UNCHANGED auto /\ UNCHANGED req
UAgain   == u = "done" /\ ~again /\ ui = "Locked" /\ again' = TRUE /\ u' = "idle"
            /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, ui, fresh, mutex, l>> /\ UNCHANGED auto /\ UNCHANGED req

\* Take the session out and tell its worker to stop; R joins it later.
Detach == /\ session' = None
          /\ IF session # None /\ worker = session
             THEN stopping' = worker /\ worker' = None /\ r' = "join"
             ELSE UNCHANGED <<stopping, worker, r>>

\* ---- L: AppState::lock under the mutex -------------------------------------------------
LTake  == l = "idle" /\ mutex = "none" /\ mutex' = "L" /\ l' = "mcp"
          /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, again, ui, fresh, u>> /\ UNCHANGED auto /\ UNCHANGED req
LMcp   == l = "mcp" /\ mcp' = None /\ l' = "take"
          /\ UNCHANGED <<session, worker, stopping, lease, r, again, ui, fresh, mutex, u>> /\ UNCHANGED auto /\ UNCHANGED req
LTakeS == l = "take" /\ Detach /\ ui' = "Locked" /\ mutex' = "none" /\ l' = "done"
          /\ UNCHANGED <<mcp, lease, again, fresh, u>> /\ UNCHANGED auto /\ UNCHANGED req

\* ---- A: auto-lock: read and decide under the mutex ---------------------------------------
ATake   == a = "idle" /\ mutex = "none" /\ mutex' = "A"
           /\ aStale' = ~fresh /\ aUnlocked' = (session # None) /\ a' = "decide"
           /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, again, ui, fresh, u, l, badAuto>> /\ UNCHANGED req
ADecide == a = "decide" /\
           IF aUnlocked /\ aStale
           THEN /\ badAuto' = (badAuto \/ fresh) /\ mcp' = None /\ Detach
                /\ ui' = "Locked" /\ mutex' = "none" /\ a' = "done"
                /\ UNCHANGED <<lease, again, fresh, u, l, aStale, aUnlocked>> /\ UNCHANGED req
           ELSE /\ mutex' = "none" /\ a' = "done"
                /\ UNCHANGED <<session, mcp, worker, stopping, lease, r, again, ui, fresh, u, l, aStale, aUnlocked, badAuto>> /\ UNCHANGED req

\* ---- R: the teardown thread: join the stopped worker, then drop the lease -------------
RJoin == r = "join" /\ stopping' = None /\ r' = "drop"
         /\ UNCHANGED <<session, mcp, worker, lease, again, ui, fresh, mutex, u, l>> /\ UNCHANGED auto /\ UNCHANGED req
RDrop == r = "drop" /\ lease' = FALSE /\ r' = "none"
         /\ UNCHANGED <<session, mcp, worker, stopping, again, ui, fresh, mutex, u, l>> /\ UNCHANGED auto /\ UNCHANGED req

\* ---- P and M: requests read a reference, then respond ------------------------------------
others == <<session, mcp, worker, stopping, lease, r, again, ui, fresh, mutex, u, l>>
PRead  == p = "idle" /\ pRef' = session /\ pLocked' = QuietLocked /\ p' = "respond"
          /\ UNCHANGED others /\ UNCHANGED auto /\ UNCHANGED <<m, mRef, mLocked, leaked>>
PResp  == p = "respond" /\ leaked' = (leaked \/ (pLocked /\ pRef # None)) /\ p' = "done"
          /\ UNCHANGED others /\ UNCHANGED auto /\ UNCHANGED <<pRef, pLocked, m, mRef, mLocked>>
MRead  == m = "idle" /\ mRef' = mcp /\ mLocked' = QuietLocked /\ m' = "respond"
          /\ UNCHANGED others /\ UNCHANGED auto /\ UNCHANGED <<p, pRef, pLocked, leaked>>
MResp  == m = "respond" /\ leaked' = (leaked \/ (mLocked /\ mRef # None)) /\ m' = "done"
          /\ UNCHANGED others /\ UNCHANGED auto /\ UNCHANGED <<p, pRef, pLocked, mRef, mLocked>>

Next == UTake \/ UWait \/ UFresh \/ ULease \/ UWorker \/ UMcp \/ USession \/ UAgain
        \/ LTake \/ LMcp \/ LTakeS \/ ATake \/ ADecide \/ RJoin \/ RDrop
        \/ PRead \/ PResp \/ MRead \/ MResp
        \/ (u = "done" /\ l = "done" /\ a = "done" /\ p = "done" /\ m = "done" /\ r = "none" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

\* S1: when no transition runs, Locked means nothing is open, Unlocked means all three agree.
\* (A worker that is stopping after a lock is covered by S4.)
Consistent == ~Busy =>
                /\ (ui = "Locked"   => session = None /\ mcp = None /\ worker = None)
                /\ (ui = "Unlocked" => session # None /\ mcp = session /\ worker = session)
\* S2: auto-lock never locks a vault unlocked after the idle time was measured.
NoStaleAutoLock == ~badAuto
\* S3: a request that starts while the app shows Locked gets no data.
NothingAfterLock == ~leaked
\* S4: never two workers at once, and no worker (running or stopping) without the lease.
OneWorkerUnderLease == /\ ~(worker # None /\ stopping # None)
                       /\ ((worker # None \/ stopping # None) => lease)

=============================================================================
