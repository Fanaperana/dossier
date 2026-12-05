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
