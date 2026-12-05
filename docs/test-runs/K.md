# K. Settings

Run 2026-12-05, Personal vault. Every setting was put back afterwards (AI on at 127.0.0.1:11434, watch and auto file off, lock after 15 minutes, MCP on 47833, Light).

| ID | Result | Note |
| --- | --- | --- |
| K1 | fixed | 192.168.1.50, localhost.example.com and 127.0.0.1@example.com refused with "the AI address must be on this PC"; stored value unchanged. Fixed: the field kept showing the refused address (it now goes back to the saved one, src/pages/settings.tsx); `[::1]`, listed as allowed, was always refused because the host was split at its first colon (crates/core/src/ai.rs, test added). |
| K2 | pass | Text model "qwen9:99b": amber "missing" and `ollama pull qwen9:99b`. Put back to qwen3:8b: "installed". |
| K3 | pass | AI off: Ask says "Local AI is off. Turn it on in Settings."; paste dialog falls back to a keyword pick. Back on: Ask works. |
| K4 | pass | Source tmp/edge/watch-src (folder dialog n/t, `add_source`), watch on, new 1 KB insurance card queued 3 s after it was written, read by the AI (95 %), waited in the Inbox. Files under 1 KB are skipped by design. |
| K5 | pass | Auto file on: a second 95 % document (home insurance) went straight to Added, not To review. |
| K6 | pass | 5 / 10 / 15 / 30 / 60 minutes and Never; 0, 5, 15 saved (`settings_get`). |
| K7 | fixed | Port 47833 → 47834 (with MCP off then on) and → 47835 while on: listener moves, old port closed; back to 47833. Fixed: 99999 gave a raw serde error ("invalid value: integer `99999`, expected u16") and stayed in the field; now "The port must be a whole number from 1024 to 65535." and the saved port comes back (src/pages/settings.tsx). |
| K8 | pass | Dark, Light and System (OS dark → dark) apply at once; Dark kept after a webview reload, Light kept after the app restarted. |
| K9 | fixed | Location and Created right. Fixed: "Size on disk" said 944 KB for a 5.49 MB folder because only the blobs were counted, though the hint says "and the index"; it now adds index.db with its -wal/-shm (crates/core/src/vault.rs) and shows 5.49 MB. |

Open, minor: with Ollama unreachable every model said "missing / ollama pull …" (now hidden until Ollama answers, src/pages/settings.tsx); the error text is the raw OS message ("io: No connection could be made…").
