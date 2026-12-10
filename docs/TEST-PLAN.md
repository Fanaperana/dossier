# Dossier: user test plan

Every button, field and edge case, tested in the real window from the user's side with the
[Tauri MCP server](https://github.com/hypothesi/mcp-server-tauri) (`pnpm dev:app`). Results go
in `docs/test-runs/<area>.md` as `ID | result | note`, where result is one of:

- **pass**: works as the expected column says.
- **fixed**: failed, was fixed in this pass, and passed when tested again.
- **fail**: still fails (with the reason).
- **n/t**: cannot be driven by the automation (Windows file dialogs). The command behind the
  dialog is called instead and the result says so.

Test data: fake people only (`scripts/fixtures/make.mjs`, `make-form.mjs`, and the edge-case files
listed in area N). Never a real document.

## A. Vault, lock and passphrase

| ID | Action | Expected |
| --- | --- | --- |
| A1 | First launch with no vaults | Create screen, "Moving from another PC?" link |
| A2 | Create with a 7-character passphrase | Create button disabled |
| A3 | Create with different passphrase and repeat | "not the same" error, nothing created |
| A4 | Create with an empty name | Button disabled |
| A5 | Create into a folder that already holds a vault | Clear error, the existing vault untouched |
| A6 | Strength meter for weak and strong passphrases | Weak red, strong green |
| A7 | Recovery key screen: Copy, Print, "Open my vault" disabled until the box is ticked | As described |
| A8 | Lock from the sidebar, the footer button and the workspace menu | Lock screen; nothing of the vault visible |
| A9 | Unlock with a wrong passphrase | Error, field cleared, still locked |
| A10 | Unlock with the recovery key typed in lower case with spaces | Unlocks |
| A11 | Unlock with a wrong recovery key | Error |
| A12 | Two vaults: switch between them on the lock screen | Each opens its own documents only |
| A13 | "Open a vault…" (folder dialog) | n/t dialog; `workspace_add` adds it, a non-vault folder gives an error |
| A14 | Change passphrase: wrong current / short new / mismatch / correct | Errors, then success; old one no longer works, recovery key still works |
| A15 | Auto-lock: set 5 min, then idle (time shortened through settings file) | Locks itself, the lock screen shows |
| A16 | Locked app: decrypted file URLs and MCP | URL answers 423, MCP answers "locked" |

## B. Sources and sweep

| ID | Action | Expected |
| --- | --- | --- |
| B1 | Suggested places listed (Documents, Downloads, Desktop, Pictures, cloud, drives) | Shown, add on click |
| B2 | Add folder… (dialog) | n/t dialog; `add_source` |
| B3 | Add the vault folder itself as a source | Refused with a clear message |
| B4 | Sweep now with no sources | Button disabled |
| B5 | Sweep: progress card phases, then "Up to date" | Phases shown, counts right |
| B6 | Pause and Resume during reading | Work stops and continues |
| B7 | Remove a source | Gone; its documents stay |
| B8 | A source that no longer exists | "Not found" pill, sweep skips it |
| B9 | Second sweep | Only new or changed files read |
| B10 | Skip rules: node_modules, AppData, tiny icon, .exe | Not listed anywhere |
| B11 | Local AI off | Notice on Sources, files sorted by keywords |

## C. Inbox

| ID | Action | Expected |
| --- | --- | --- |
| C1 | Each tab: To review, Skipped, Duplicates, Ignored, Added, Errors | Right rows and hint text |
| C2 | Click a row: preview of image, PDF, DOCX, text | Each shows |
| C3 | A key, many quick presses | Each press adds one file |
| C4 | I key | Ignores, moves to next |
| C5 | Select all, Add to vault / Ignore | Bulk works, counts update |
| C6 | Ignored tab: Move back to review | Back in To review |
| C7 | Skipped tab: add a skipped photo by hand | Added to the vault |
| C8 | Add sure ones (≥ 85%) | Only those added |
| C9 | File changed on disk after reading, then Add | "changed since it was read", queued again |
| C10 | File deleted on disk before Add | Clear error |
| C11 | Empty inbox | Empty state text |

## D. Documents

| ID | Action | Expected |
| --- | --- | --- |
| D1 | Search words, a number, `#tag`, "proof of address" | Right documents first |
| D2 | Search with no match | Empty state, Clear works |
| D3 | Sidebar filters: status, type, country, tag | Filter chip; Clear |
| D4 | Sort each sortable column, both directions | Order right |
| D5 | Group by type, country, status; collapse a group | Groups right |
| D6 | Cards view, back to table (kept after restart) | Works, remembered |
| D7 | J/K/Esc and `/` keys | Move, close, focus search |
| D8 | Edit each property: title, type, country, holder, number, issuer, dates | Saved, list updated |
| D9 | Invalid date | Error toast, old value kept |
| D10 | Tags: add, autocomplete, remove, Backspace | Saved |
| D11 | Add and remove a custom property | Saved |
| D12 | Notes | Saved on blur |
| D13 | Star / unstar | Starred filter updates |
| D14 | Re-run AI | Queued; typed values kept |
| D15 | Save a copy (dialog) | n/t dialog; `doc_save_original` writes the same bytes |
| D16 | Copy link button and Ctrl+C on a previewed row | `[[file:…]]` on the clipboard |
| D17 | Delete: cancel, then confirm | Kept, then gone; original file untouched |
| D18 | Select rows, export One PDF / Zip (dialog) | n/t dialog; `docs_export` |
| D19 | Hover cards on name, cards, packs, home | Card shows, closes on click |
| D20 | Related tab, Versions tab | Lists right |
| D21 | Very long title, Thai title | No overflow, renders |

## E. Pages

| ID | Action | Expected |
| --- | --- | --- |
| E1 | New page (sidebar, list, palette) | Opens, autosaves |
| E2 | Title, icon, tags, star | Saved, sidebar updates |
| E3 | `/` menu: every item | Inserts the right block |
| E4 | Checklist click | Toggles and saves |
| E5 | `[[` document, `[[page:`, `[[file:` | Picker filters, inserts chip |
| E6 | Chip click and hover | Opens / previews |
| E7 | Read view | Markdoc renders, chips and checkboxes |
| E8 | Ask AI presets and free text, selection | Markdown inserted; AI off → error |
| E9 | Paste a file or screenshot in the editor | Imported, link inserted |
| E10 | Export Markdown / Word (dialog) | n/t dialog; bytes produced |
| E11 | Save to vault as Word | New document with the page tags |
| E12 | Side panel: links, backlinks, related | Right, click opens |
| E13 | Delete page with confirm | Gone; links to it fall away |
| E14 | Pages list, tag filter | Right |

## F. Ask Dossier

| ID | Action | Expected |
| --- | --- | --- |
| F1 | Example chip | Answer with documents |
| F2 | Own question; Enter and button | Answer, steps, time |
| F3 | Save as page | Page with answer and links |
| F4 | AI off | Clear error |
| F5 | From Ctrl K "Ask Dossier: …" | Opens Ask with the question asked |

## G. Packs

| ID | Action | Expected |
| --- | --- | --- |
| G1 | Each built-in pack shows states | Right states and problems |
| G2 | Choose another document, then reset | Choice saved, reset works |
| G3 | Edit: add/remove item, rules, optional | Saved, check updates |
| G4 | New pack, Save as a copy, Delete | Works |
| G5 | Export One PDF / Zip (dialog) | n/t dialog; `pack_export` |
| G6 | Empty vault | Every item "Missing" |

## H. PDF editor

| ID | Action | Expected |
| --- | --- | --- |
| H1 | Open from a PDF and from an image | Opens; image becomes a 1-page PDF |
| H2 | Every tool: text, date, highlight, box, ink, signature, image, redact | Mark placed |
| H3 | Select, move, resize, delete a mark | Works |
| H4 | Undo / redo (buttons and keys) | Works |
| H5 | Page ops: rotate, duplicate, delete, insert blank, reorder, insert from vault | Works |
| H6 | Extract pages / split to new document | New document in vault |
| H7 | Forms: fill fields, Fill from my vault, Apply/Discard, flatten | Works |
| H8 | Save (version kept), Save as new, Export (dialog) | Works; n/t for export dialog |
| H9 | Versions tab: open, restore | Works |
| H10 | Back with unsaved changes | Asks first |
| H11 | Redaction removes the text | Verified on saved file |

## I. Clipboard and drop

| ID | Action | Expected |
| --- | --- | --- |
| I1 | Paste text: New page / Add to a page / Vault document | Each works |
| I2 | Paste an image | Added |
| I3 | Paste a `[[file:…]]` link | "Open" dialog |
| I4 | Paste while typing in a field | No dialog (normal paste) |
| I5 | Palette "Paste from clipboard…" | Same dialog |
| I6 | Drop files on the window | n/t native drop; `add_files` |
| I7 | Drop a folder with subfolders (PDFs, a DOCX, an `.exe`, a `node_modules` folder) on Home | Its PDFs and DOCX, subfolders included, go to the Inbox; the `.exe` and `node_modules` do not; a second drop says "No new documents found" |
| I8 | Drop the same kind of folder on Sources | It appears under Your sources; the sweep starts; the folder's files go to the Inbox |

## J. Delegation (MCP)

| ID | Action | Expected |
| --- | --- | --- |
| J1 | Create token: name required, scopes, expiry | Token shown once with setup snippets |
| J2 | Token works from curl; tag scope hides other documents | As in the brief |
| J3 | Revoke | Calls refused |
| J4 | Expired token | Refused |
| J5 | Agent activity list | Shows calls |
| J6 | MCP off in Settings | Port closed |

## K. Settings

| ID | Action | Expected |
| --- | --- | --- |
| K1 | AI address not on this PC | Refused |
| K2 | Wrong model name | "missing" with pull command |
| K3 | AI off / on | Behaviour follows |
| K4 | Autopilot watch: drop a file into a source | Read within seconds |
| K5 | Auto file sure documents | Skips the Inbox |
| K6 | Auto-lock choices incl. Never | Saved |
| K7 | MCP port change | Server moves |
| K8 | Appearance System / Light / Dark | Applied, kept after restart |
| K9 | Vault card: location, size | Right |

## L. Backup and restore

| ID | Action | Expected |
| --- | --- | --- |
| L1 | Create backup (dialog) | n/t dialog; `backup_export`; last-backup shown |
| L2 | Restore on the lock screen, open with passphrase | All data back |
| L3 | Restore into a non-empty folder | Refused |
| L4 | Restore a damaged file | Refused, nothing left |
| L5 | Restore a non-backup file | "not a Dossier backup" |
| L6 | Home reminder when no backup | Shown; gone after backup |

## M. Global

| ID | Action | Expected |
| --- | --- | --- |
| M1 | Ctrl K: every command | Each works |
| M2 | Theme toggle in sidebar | Switches |
| M3 | Dark mode on every page | Readable, no white panels |
| M4 | Narrow window (980 px) | No cut-off buttons |
| M5 | Error screen on a crash | "Go home" works |
| M6 | Empty vault on every page | Empty states, no errors |

## N. Edge cases

| ID | Action | Expected |
| --- | --- | --- |
| N1 | Ollama stopped | Keywords only; Ask and AI write give a clear error |
| N2 | Password-protected PDF | Error row in Inbox, no crash |
| N3 | Damaged PDF / image (random bytes) | Error row, no crash |
| N4 | 300-page PDF | Read (first pages), preview limited to 30 pages |
| N5 | File name in Thai and with emoji | Works everywhere |
| N6 | 0-byte and huge (> 80 MB) files | Skipped by the sweep |
| N7 | Same file in two folders | One document, one duplicate |
| N8 | Console errors during the whole pass | None unexplained |

## W. Wave 5

Native dialogs are driven with `pwsh scripts/dialog.ps1 -Title "<dialog title>" -Path "<path>"` (`-Pick folder`
for folder pickers, `-Cancel` to cancel, `-Title "Print" -Cancel` for the print preview).

| ID | Action | Expected |
| --- | --- | --- |
| W1 | PDF editor: add a text box, then Ctrl K → another screen, Back, Lock, window close (X) | "You have unsaved changes": Cancel stays, Discard leaves, Save saves a version and leaves; X with no edits closes at once; X on the lock screen closes |
| W2 | Page editor: type, then within 0.7 s click another sidebar item | Saves and leaves without asking |
| W3 | Image → Edit PDF → Save as PDF | The new document opens, no dialog |
| W4 | Form PDF: type values, change a pre-filled field, tick a checkbox, save, reopen; Fill from my vault, accept 3 | Values at the right size, old text hidden, ✓ shown, same after reopen; "AI suggested N of M · 3 accepted" |
| W5 | Ink: draw, select, drag the bottom-right handle, save, reopen | Resized |
| W6 | Thai text box "ที่อยู่ ผู้ใหญ่ น้ำ", save, open the saved file | Marks stacked correctly |
| W7 | Delegation: Revoke a token; Copy token | Keep / Revoke: Keep cancels, Revoke revokes; clipboard warning shown |
| W8 | Page editor `[[passport` | Two passports show different details |
| W9 | Lock screen with two vaults named Personal | "in …" badges and "last opened" |
| W10 | Lock, write `in-use.json` with a heartbeat 120 s old, unlock | "open on another PC (last seen 2 min ago)", passphrase kept, Open anyway unlocks |
| W11 | While unlocked, watch `in-use.json`; then Lock | Heartbeat changes each minute; gone after Lock |
| W12 | Empty `index (1).db` in the vault folder, unlock | Warning naming it |
| W13 | Pack with a Thai DOCX → One PDF | Thai renders |
| W14 | Page with a pasted screenshot and a pipe table → Export as Word | Image, header row, borders |
| W15 | PDF preview, PDF editor, DOCX preview, thumbnails on Home and Documents | All work; no CORS errors in the console |
| W16 | Delegation tag box: `# #`, `# #tax`; a token with only `#` | No chip; `tax`; refused |
| W17 | MCP with Origin http://localhost.evil.com; locked with no token vs a bad token; facts-only token searching a word only in the text | Refused; the same 401; not found |
| W18 | Start the Tauri MCP server against `pnpm dev:app` | The bridge connects |
| W19 | Settings → AI address http://127.0.0.1:11999; search "passport" twice | "Local AI is not running. Start Ollama, or turn local AI off."; no ~2 s wait |
| W20 | Sweep, Pause while reading | Sidebar "N waiting" = Sources "N waiting" |
| W21 | Delete a swept document, Sweep now; then Add files with the same file | Inbox → Ignored "you deleted this from the vault"; Add files adds it again |
| W22 | Page titled "Untitled" → Save to the vault as Word | After the AI pass the title is still "Untitled" |
| W23 | Visa pack with only a home insurance policy; an undated just-added document | "Travel or health insurance" Missing; "Needs a date" for Proof of address |
| W24 | Restore from a half-length copy of a backup | "incomplete or damaged" |
| W25 | Ask Dossier a question with a date or number in the answer | Links kept; no false "Check this in the document" |
| W26 | Add the locked PDF (password `secret-open-pw`) by sweep | Inbox → Errors "Enter password…"; wrong password in red; right one reads it and the row moves to To review |
| W27 | Add the locked PDF to the vault | Amber "Enter password…" banner; after the password the Text tab fills |
| W28 | Lock and unlock | The password is not remembered |
| W29 | Sweep a sideways photo (`tmp/fixtures-photos/rot90`) | Read upright: portrait thumbnail, right type |
| W30 | Auto-lock 5 min, idle while the worker reads a sweep; then scroll or click now and then | Locks when idle; stays open with activity |
| W31 | Start a sweep with AI on, press Lock | Lock screen at once |
| W32 | Unlock with the recovery key | "Set a new passphrase"; the new one unlocks after Lock; "Not now" goes in |
| W33 | Settings: change the passphrase with the recovery key as "Current" | Changed |
| W34 | Settings: tick "Also replace the data key", new passphrase, Change (on a throwaway vault) | New recovery key dialog; documents and thumbnails open; tokens revoked; old recovery key fails |
| W35 | Backup, then restore into a new folder, unlock | No warning on the first unlock |
| W36 | Copy a recovery key / token | Warning shown; clipboard empty after 60 s |
| W37 | `add_files` with `C:\Windows\win.ini` | Refused with "system folder" |
| W38 | Back up ("Save an encrypted backup"), Restore ("Choose a Dossier backup", "Where should the vault live?") via the dialogs | Backup written; restore works |
| W39 | Sidebar Add files ("Add documents to the vault") via the dialog | Files added |
| W40 | Sources → Add folder ("Choose a folder to sweep") via the folder picker | Source added |
| W41 | Exports and vault folders via the dialogs: "Save a decrypted copy", "Export decrypted copies", "Export the pack (decrypted)", "Export the page", "Export a decrypted copy", "Open a vault folder (it has vault.json)", "Choose where the vault lives" | Each writes the file or picks the folder |

## X. Built-in AI

Run with a throwaway models folder (`DOSSIER_MODELS_DIR`, so the real 6 GB models are not touched) for the
first-run and download checks, then with the real models folder for the installed state.

| ID | Action | Expected |
| --- | --- | --- |
| X1 | Home with no models and no Ollama | Card "Download local AI (about N GB)": reads and sorts on this PC, nothing leaves it; Download, Not now, I have a model file |
| X2 | Not now | Card leaves Home and stays gone after a reload; Settings still shows it |
| X3 | Settings → Local AI: engine buttons Built-in / Ollama / Off | Selected button saved; the status line follows (Off: keywords only; Ollama: its status; Built-in: what is ready or missing) |
| X4 | Built-in: the three roles | Vision & reading, Brain for Ask and forms, Search embeddings, each with its registry models: size, RAM, VRAM, licence, state |
| X5 | Pick another model for a role | "in use" moves; saved after reload |
| X6 | Download the embedding model (0.65 GB) | Progress bar, size, speed, time left, Cancel; sidebar "Downloading local AI" with a bar |
| X7 | Cancel, then Resume | Row shows "N% downloaded" and Resume; Resume continues from that size (not from 0) |
| X8 | Download finishes | Row turns "installed"; status line updates; sidebar item gone |
| X9 | Delete an installed model (bin, then Delete; also Keep) | Keep cancels; Delete removes the files and the row says not installed |
| X10 | Import a model file… with an unknown file | Refused: "not one of the models Dossier knows" |
| X11 | Import a model file… with a known file (copy, and "Use it where it is") | Installed (copy) or linked |
| X12 | Memory warning | A model above this PC's RAM or VRAM shows the amber warning |
| X13 | Ollama engine | Address and the three model fields with installed/missing; address not on this PC refused |
| X14 | First-run card: Download | All missing models start; progress on the card and in the sidebar; Cancel stops them all |
| X15 | Installed state (real models folder) | Status line "Built-in AI is ready and runs on <GPU>"; embeddings line says graphics card or processor |
| X16 | Keywords while downloading | Search and filing work during a download (keywords) |

## Y. Before 1.0: updates, diagnostics, vault format, licences

Updates are driven against a local `latest.json` (a dev overlay with a placeholder public key and
`dangerousInsecureTransportProtocol` for `http://127.0.0.1`), because no signing key may be made in the test
environment: the download is expected to fail its signature check.

| ID | Action | Expected |
| --- | --- | --- |
| Y1 | Settings → About | Version, OS line; Updates, Diagnostics, Open-source licences rows |
| Y2 | A build with no public key | *This build cannot update itself…*; no Check for updates button; no check on start |
| Y3 | Check for updates, no newer version | *Dossier is up to date (checked … ago)* |
| Y4 | Check for updates, a newer version on the endpoint | Bar at the top *Dossier X is available.* with Download and ×; About shows *Version X is available* and Download |
| Y5 | × on the bar | Bar gone; About still offers the download |
| Y6 | Download an update that is not signed by the configured key | Progress, then an error; nothing installed; the app keeps running unlocked |
| Y7 | Endpoint not reachable | *Could not check: …*; nothing else changes |
| Y8 | Copy diagnostics | Clipboard text with versions, OS, CPU, RAM, GPU, AI, vault counts and recent errors; no vault name, path, user name, title, holder or document number |
| Y9 | An error with a path happens (e.g. a bad passphrase, a missing file), then Copy diagnostics | The error is listed, scrubbed (`[path]`, `[number]`) |
| Y10 | Open-source licences | Searchable list with counts; search *MIT*, *OFL*, *pdfium*, *qwen*; a row opens its licence text |
| Y11 | This vault card | *Vault format 1.5* |
| Y12 | Open a vault made by 0.1.0 (fixture copy) and unlock | Unlocks, documents, page, pack and token there; format now 1.5 |
| Y13 | Open a vault marked newer (user_version raised) | Lock screen shows *This vault was made by a newer version of Dossier … not changed.* |
