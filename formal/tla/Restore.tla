---------------------------- MODULE Restore ----------------------------
(* Restoring a backup (crates/core/src/backup.rs::restore), fixed design: files are written
   to a staging folder next to the target and moved into place with one rename. The power
   may be cut between any two steps; the user may then retry (bounded by MaxAttempts).
   Same model as formal/models/src/backup.rs (fixed = true).
     java -cp tla2tools.jar tlc2.TLC -config Restore.cfg Restore.tla                  *)
EXTENDS Naturals

CONSTANTS Files, MaxAttempts, NoFile   \* number of files; retries; "nothing damaged"

VARIABLES damaged, dest, staging, running, written, attempts

vars == <<damaged, dest, staging, running, written, attempts>>
Absent == -1
Complete == -2

\* dest: Absent, Complete, or k >= 0 = a partial target with k files (must never happen).
\* staging: Absent or the number of files written there.
Init == /\ damaged \in {NoFile} \cup (0..(Files - 1))
        /\ dest = Absent /\ staging = Absent /\ running = FALSE /\ written = 0 /\ attempts = 0

Start == /\ ~running /\ attempts < MaxAttempts /\ dest # Complete
         /\ attempts' = attempts + 1 /\ written' = 0
         /\ IF dest = Absent
            THEN /\ staging' = 0 /\ running' = TRUE /\ UNCHANGED <<damaged, dest>>
            ELSE /\ staging' = Absent /\ UNCHANGED <<damaged, dest, running>>

Crash == running /\ running' = FALSE /\ written' = 0 /\ UNCHANGED <<damaged, dest, staging, attempts>>

WriteNext == /\ running /\ written < Files
             /\ IF damaged = written
                THEN /\ staging' = Absent /\ running' = FALSE /\ UNCHANGED <<damaged, dest, written, attempts>>
                ELSE /\ staging' = written + 1 /\ written' = written + 1 /\ UNCHANGED <<damaged, dest, running, attempts>>

Rename == /\ running /\ written = Files
          /\ dest' = Complete /\ staging' = Absent /\ running' = FALSE
          /\ UNCHANGED <<damaged, written, attempts>>

Next == Start \/ Crash \/ WriteNext \/ Rename \/ UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* B1: when nothing runs, the target is absent or complete, never partial.
AllOrNothing == ~running => dest \in {Absent, Complete}
\* B2: a complete vault never comes from a damaged backup.
NeverDamaged == dest = Complete => damaged = NoFile

=============================================================================
