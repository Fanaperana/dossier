# Y. Before 1.0: updates, diagnostics, vault format, licences

Run 2026-12-08, `pnpm tauri dev --config src-tauri/tauri.dev.conf.json --features mcp-bridge` (debug build, bridge
on 127.0.0.1:9225 because another app held 9223), driven with the Tauri MCP server. For Y3 to Y7 a test-only overlay
(`tmp/upd/updater-test.conf.json`, not committed) set the updater endpoint to a local server
(`http://127.0.0.1:18777/latest.json`, `dangerousInsecureTransportProtocol`) and a placeholder public key that is
not a key: no signing key may be made in this environment, so a real signed update could not be installed here.
The local server served `latest.json` (version from its argument) and a 2 MB unsigned file, slowed to about 3 s.
Vaults: a copy of the v0.1.0 fixture (`tmp/test-vaults/fixture-010`, passphrase in
`crates/core/tests/fixtures/v0.1.0.json`), a copy of the v0.1.1 fixture with `vault.json` `format` set to 2
(`tmp/test-vaults/newer`), and Personal (`tmp/test-vaults/personal`).

| ID | Result | Note |
| --- | --- | --- |
| Y1 | pass | About: "Dossier 0.1.1 (development build)", "Windows 10.0.26300 (64-bit, x86_64)", then Updates, Diagnostics and Open-source licences rows with their buttons. |
| Y2 | pass | App restarted without the test overlay (empty public key, as committed): About says "This build cannot update itself. New versions are on the Releases page of the repository."; no Check for updates button and no bar after start. |
| Y3 | pass | Server at 0.1.1: Check for updates → "Dossier is up to date (checked just now)." No bar. |
| Y4 | pass | Server at 9.9.9: bar at the top "Dossier 9.9.9 is available." with Download 9.9.9 and ×; About: "Version 9.9.9 is available." with Download 9.9.9 next to Check for updates. |
| Y5 | pass | × closed the bar (no `role=status` left); About still offered Download 9.9.9. |
| Y6 | fixed | Download: "Downloading… 34% of 2.0 MB", then 69% (bar and About), then refused at the signature check; the app stayed unlocked, nothing installed. The error read only "Invalid encoding in minisign data"; it now reads "The update was not installed: its download or signature check failed (Invalid encoding in minisign data)." in the bar and in About. |
| Y7 | pass | Server stopped: "Could not check: error sending request for url (http://127.0.0.1:18777/latest.json)". No bar. |
| Y8 | pass | Copy diagnostics → toast; clipboard: app 0.1.1 (debug build), OS, 24 threads, 63.8 GB, RTX 3060 12.0 GB (11.0 GB free), helper installed (cuda) and running, AI on/builtin with the three model ids, Ollama model names and "loopback: true", installed models, "Vault format: vault.json 1 (this app: 1), index schema 4 (this app: 4)", counts (documents 3, file versions 1, pages 1, links 2, tags 4, packs 7 (1 own), tokens 1 (1 active), sources 0), inbox and AI states, crash reports removed 0. No vault name, folder, title, holder or number. |
| Y9 | pass | After three failing commands with personal-looking input, the list had "not found: no vault at [path]" (input `C:\Users\Somchai Jaidee\Documents\Dossier\Taxes 2025`, spaces included), "not found: document X[number]-not-a-doc", "access denied: [path].pdf is a system folder…" and the newer-vault refusal "(x2)". No "Somchai", "Jaidee", "jane" or digits left. |
| Y10 | fixed | Dialog "Open-source licences": "743 of 743 · 385 Rust crates in the app, 147 in the AI helper, 180 npm packages, plus fonts, libraries, data and models"; Dossier (MIT) open with its text. Search: OFL → 3 (Noto Sans Thai, Inter, Space Mono), pdfium → 20 (pdfium and its 19 notices), qwen → 4 models (Apache-2.0), Apache-2.0 → 382, zzzz → "Nothing matches." The pdfium row showed the build hash as its version; now only `chromium/8193`. |
| Y11 | pass | This vault: "Vault format 1.4" (before migration 5 was added), and after it "1.5" on Personal (18 documents, facets, search "passport" and the KYC pack check 2/2 as before), with "Older vaults are upgraded when they open; a vault from a newer Dossier is refused, not changed." |
| Y12 | pass | Fixture v0.1.0 unlocked from the lock screen: Home 3 documents, page "Trip fixture" (starred), "Fixture pack 1/1"; Settings showed 1.4 (migrated from 3; the schema was 4 at that point of the run). |
| Y13 | pass | `newer` (format 2): Open a vault (`workspace_add`, the command behind the folder dialog) and unlock both answered "This vault was made by a newer version of Dossier (vault file format 2; this app reads up to 1). Update Dossier to open it. The vault was not changed." `vault.json` unchanged. |
