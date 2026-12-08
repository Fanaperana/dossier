# X. Built-in AI

Run 2026-12-07, `pnpm dev:app` (bridge on 127.0.0.1:9223), driven with the Tauri MCP server, vault Personal
(`tmp/test-vaults/personal`). X1-X14 and X16 ran with a throwaway models folder (`DOSSIER_MODELS_DIR=tmp/test-models`,
now honoured by the app) so the real 6.4 GB models were not touched; X15 with the real models folder. Native file
dialogs were driven with `scripts/dialog.ps1`. Helper: `target/ai/release/dossier-ai.exe`, CUDA build.

| ID | Result | Note |
| --- | --- | --- |
| X1 | pass | Home shows "Download local AI (about 6.4 GB)", "Reads and sorts your documents on this PC; nothing leaves it. Qwen3-VL 8B Instruct, Qwen3-Embedding 0.6B. Until then, Dossier sorts files by keywords." with Not now, I have a model file, Download. It appears once the AI status check returns (about 1 s). |
| X2 | pass | Not now hides it; after a page reload it stays hidden on Home; Settings still shows the card. |
| X3 | fixed | With nothing installed and no Ollama, the automatic choice showed "Ollama" selected and hid the model list. Now the automatic choice shows Built-in unless an Ollama answers. Off: "Local AI is off. Files are sorted by keywords; Ask Dossier and search by meaning are off." (`enabled: false` saved); Ollama: its fields and "Local AI is not running…"; Built-in: "Built-in AI runs on NVIDIA GeForce RTX 3060 (CUDA). Not downloaded yet: vision & reading, brain for ask and forms." |
| X4 | pass | Vision & reading (Qwen3-VL 8B), Brain (Qwen3-VL 8B, Qwen3.5 4B, Qwen3.6 35B-A3B), Search embeddings (Qwen3-Embedding 0.6B); each "5.8 GB · RAM 16 GB · VRAM 8 GB · Apache-2.0" style line and its state. |
| X5 | pass | Brain → Qwen3.5 4B: "in use" moved, `brain_id: qwen3.5-4b` saved; back to Qwen3-VL 8B saved. |
| X6 | pass | Embedding download: row "137 MB of 651 MB · 83 MB/s · 6 s left" and Cancel; sidebar "Downloading local AI" with a bar and "355 MB of 651 MB · 111 MB/s · 3 s left". |
| X7 | pass | Cancel at 160 MB: row "24% downloaded" and Resume (the part file kept). Resume: progress read 160, 173, 191, 216 … 509 MB, so it continued from the part file, not from 0. A first cancel during the tokenizer showed "98% downloaded" and Resume finished only the missing file. |
| X8 | pass | At the end the row says installed, the sidebar item goes, the status line lists only the missing roles. |
| X9 | pass | Bin → "Delete 651 MB?" Keep / Delete. Keep: still installed. Delete: files removed (folder empty), row "not installed". |
| X10 | pass | Import a model file… with a random 4 KB `unknown.gguf`: toast "invalid input: this file is not one of the models Dossier knows (its size matches none)". |
| X11 | pass | Import of the real Qwen3-Embedding GGUF copied it into the models folder; with "Use it where it is (no copy)" the tokenizer was linked (`links.json`), and the row said "linked". |
| X12 | pass | Checked through the page's own `fitWarning` with this PC (64 GB, RTX 3060 12 GB: no warnings) and two made-up PCs: 8 GB RAM + 4 GB GPU → "This PC has 8 GB of memory; Qwen3-VL 8B Instruct needs 16 GB…" (and the 35B), the 4B none; no GPU on a Vulkan build → "No graphics card found: … runs on the processor, several times slower." for the GPU models. |
| X13 | pass | Ollama: address and three model fields; address `http://192.168.1.5:11434` refused with "the AI address must be on this PC …", field back to the saved one. |
| X14 | pass | Card Download started both missing models at once ("215 MB of 6.4 GB · 107 MB/s · 56 s left", same in the sidebar); Cancel stopped both (`downloading: []`), parts kept, button "Resume download". |
| X16 | pass | During that download, search "passport" answered in 14 ms with both passports first. |
