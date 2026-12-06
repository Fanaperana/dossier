# B. Sources and sweep

Run 2026-12-05. Personal swept `tmp/fixtures`; edge cases in Family with copies under `tmp/edge/` (originals untouched).

| ID | Result | Note |
| --- | --- | --- |
| B1 | pass | Suggested: Documents, Downloads, Desktop, Pictures, OneDrive, drives C: to F:. A click on Pictures added it with a toast (removed again before any sweep). |
| B2 | pass | Add folder… → "Choose a folder to sweep" → `tmp/fixtures-photos/rot90` added and swept (wave 5), via scripts/dialog.ps1. |
| B3 | pass | Adding `test-vaults/personal` (the open vault) is refused: "the vault folder cannot be a source". A parent folder is allowed and the sweep skips the vault folder inside it (`scan::skip_dir`). |
| B4 | pass | No sources: "Sweep now" disabled. |
| B5 | pass | Card went "Reading text (OCR)" → "The local AI is reading" (file name and "N waiting") → "Up to date". Counts match truth.json: 10 to review, 2 skipped, 1 duplicate; source row "13 files". |
| B6 | pass | Pause during AI reading: done count stayed at 1 for 20 s, card "Paused" with Resume; Resume finished the queue. Cosmetic: while paused, the sidebar said "13 left" and the card "12 waiting" (sidebar count is taken before the current file ends). |
| B7 | pass | Removing Family's source kept its 9 documents. |
| B8 | pass | `tmp/edge/gone` deleted after adding: red "Not found" pill; the sweep skipped it ("not swept yet"). |
| B9 | pass | Second sweep of `tmp/fixtures`: nothing queued, counts unchanged. |
| B10 | pass | `node_modules/pkg/readme.pdf`, `AppData/Local/bill.pdf`, `icon.png` (900 B) and `setup.exe` never appear in any Inbox tab (Personal 13 of 15 files; Family 12 of 16). |
| B11 | fixed | With AI off the card says "Local AI is off or not reachable: files are sorted by keywords only" and files got keyword guesses. Bug: after turning AI off (or on) in Settings the worker kept its cached AI handle up to 60 s, so the notice still said "ready" and a sweep right away would still use the AI. Fixed: `Jobs::reload_ai` (crates/core/src/jobs.rs) called from `settings_set_ai` (src-tauri/src/lib.rs); status now follows the switch within a second. |
