# W. Wave 5

Run 2026-12-05, `pnpm dev:app` (bridge on 127.0.0.1:9223), driven with the Tauri MCP server. Vaults: Personal
(`tmp/test-vaults/personal`), Empty (`tmp/test-vaults/empty`, used for the passphrase and data-key checks), a
restored copy in `tmp/w-restore/Empty` and a throwaway vault in `tmp/w-new/Throwaway`. Native dialogs were driven
with `scripts/dialog.ps1` (fixed in this run, see W38). The MCP `click` sends no `pointerdown`, so canvas
placement, Radix menus and activity were driven with dispatched pointer/wheel events in the page.

| ID | Result | Note |
| --- | --- | --- |
| W1 | pass | Text box in the PDF editor, then Ctrl K → a page, Back, and "Lock the vault" (Ctrl K; the editor has no sidebar): each shows "You have unsaved changes" (lock: "…before the vault locks?"); Cancel stays, Discard leaves, Save saved a version ("Saved. The previous file is kept under Versions") and left. Window X (UIA WindowPattern.Close): with edits the same dialog, Cancel stays, Discard closes the app, Save closes it and the version is there after restart; with no edits and on the lock screen X closes at once. |
| W2 | pass | Typed in "packing list for the trip" and clicked Home in the same task: no dialog, Home opened, `pages_list` has the new text. |
| W3 | pass | Parking permit PNG → Edit PDF → Save as PDF: toast "Saved as a new document", the editor shows the new PDF, no dialog. |
| W4 | pass | visa-form.pdf: typed values fill the field box, ticked checkbox shows ✓; saved and reopened the same; a changed pre-filled surname hides the old value; Fill from my vault (2 passports chosen) → "AI suggested 8 of 11 · 3 accepted" after accepting 3. |
| W5 | pass | Ink drawn, selected, bottom-right handle dragged (88×28 → 148×60 px), saved, reopened: the longer stroke is in the page. |
| W6 | pass | Text box "ที่อยู่ ผู้ใหญ่ น้ำ" saved; the saved page rendered by pdfium at 161 % shows the marks stacked correctly (ที่, ผู้, น้ำ). |
| W7 | pass | Revoke → "Revoke for good?" with Keep / Revoke; Keep cancels. Token dialog shows the clipboard warning; Copy put the token on the clipboard. |
| W8 | pass | `[[passport` lists two "US Passport - Jane Marie Sample" rows with "Passport · …5432" and "Passport · …5678". |
| W9 | pass | After "Open a vault…" of `tmp/l-restored/Personal` (via dialog): "Personal in l-restored" and "Personal in test-vaults", "last opened" on the newer one. Note: a vault only added (never opened) shows "opened just now". |
| W10 | pass | `in-use.json` with heartbeat now−120: red "This vault is open on another PC (last seen 2 min ago)…", passphrase kept, Open anyway unlocks. |
| W11 | pass | While unlocked the heartbeat went 1796514751 → 1796514811 (60 s); after Lock `in-use.json` is gone. |
| W12 | pass | Empty `index (1).db`: toast "Your sync app made conflict copies of the index (index (1).db)…". File removed afterwards. |
| W13 | pass | Page with Thai text → Save to the vault as Word ("Untitled.docx", typed Visa) → Thai visa extension → One PDF via dialog (`tmp/edge/w13-thai-pack.pdf`): page 2 renders the Thai lines correctly. |
| W14 | pass | Page with a pipe table and a pasted PNG → Export as Word via dialog: `word/media/image1.png`, `<w:tblHeader/>` on the first row, `w:tblBorders` single lines. |
| W15 | pass | PDF preview, PDF editor, DOCX preview (employment letter), thumbnails on Home and Documents (cards) all show; console has no errors and no CORS messages. |
| W16 | pass | `# #` + Enter adds no chip; `# #tax` becomes `tax` (Shift+Enter; plain Enter takes the highlighted suggestion `tax-2025`, by design); `create_token` with `tags_any: ["#"]` → "\"#\" is not a tag". |
| W17 | pass | Origin http://localhost.evil.com → 403; while locked: no token, `dsk_bad` and a real token all get the same 401 body; facts-only token (tag income) finds KASIKORNBANK but not "Medicare", which the owner search finds in the W-2. |
| W18 | pass | The Tauri MCP server connects to the dev app on 9223. |
| W19 | pass | Address http://127.0.0.1:11999 → "Local AI is not running. Start Ollama, or turn local AI off."; `search_all` "passport" twice: 3 ms and 2 ms. Address set back, status ready. |
| W20 | pass | Sweep of `tmp/fixtures-photos/rot90`, Pause while reading: Sources "Paused … 8 waiting" and sidebar "Paused … 8 waiting". The button stays "Pause" until the current file is done (up to a minute). |
| W21 | pass | Deleted "Oregon Birth Certificate" (from the fixtures source), Sweep now: Inbox → Ignored row, note "you deleted this from the vault"; Add files (dialog) with the same file added it again. |
| W22 | pass | Page "Untitled" → Save to the vault as Word: after the AI pass the document title is "Untitled" (typed Visa, tags filled). |
| W23 | fixed | Visa pack: home insurance not used for "Travel or health insurance" (optional, "No matching document"). An undated just-added utility bill was not among the 8 options of Proof of address (undated ties were in no order, so new ones fell off): ties now go newest added first; picking it shows "Needs a date" with "needs a date: add the issue date…". Pick cleared afterwards. |
| W24 | pass | Half-length copy of a backup via "Choose a Dossier backup": "the vault file is damaged: this Dossier backup file is incomplete or damaged (it may not have finished copying)…". |
| W25 | pass | "When does my US passport expire?": correct dates, 3 document links, no warning. "What is my Thai ID number?" got a wrong number (the house book number) and the answer showed "Check this in the document: 012345 is not in the documents I read" (a true warning). |
| W26 | pass | locked-statement.pdf in Inbox → Errors with "Enter password…"; wrong password → red "wrong password for this PDF"; `secret-open-pw` → toast "Reading the PDF…", the row moved to To review with its text. |
| W27 | fixed | A new protected PDF added to the vault: amber "This PDF is protected with a password…" banner; after the password the Text tab fills and the facts are filled. Fixed: the title and summary the AI had guessed without text ("appears to be an encrypted…") stayed after the read; now reset so the AI pass fills them (verified: "SAMPLE SAVINGS BANK - Statement for Somchai Testperson"). Fixed: the preview said pdf.js's raw "No password given"; now "This PDF is protected with a password, so it cannot be previewed here." |
| W28 | pass | Password given in the Inbox while the worker was paused, then Lock and unlock: the file went back to Errors with "this PDF is protected with a password" (password not kept). |
| W29 | pass | rot90 photos: passports, birth certificate, W-2, PG&E, KBank, licence, Thai ID read upright with the right type and facts; birth certificate thumbnail 270×360 (portrait). The sideways Thai house book was read as garbage text (typed Other): OCR of rotated Thai is weak. |
| W30 | pass | Lock after 5 min, idle while the AI read the rot90 sweep: locked at 19:09:10, 5:00 after the setting was changed. Then unlocked at 19:18:35 and only wheel events in the page every ~90 s: still unlocked at 19:28 (`lock_state`). Set back to 15 min. |
| W31 | pass | Lock pressed while the AI read a sweep: lock screen after 22 ms. |
| W32 | pass | Empty: recovery key → "Set a new passphrase"; set, Lock, unlock with it; again with the recovery key, "Not now" goes in. |
| W33 | pass | Settings with the recovery key as "Current": "Passphrase changed. Your recovery key still works."; the old passphrase then fails and the new one unlocks. |
| W34 | pass | Empty, "Also replace the data key": new recovery key dialog (recorded in keys.txt); both documents and thumbnails open; the token "W34 rotate test" is revoked and refused by MCP; after Lock the old recovery key gives "wrong passphrase or recovery key". |
| W35 | pass | Backup of Empty restored into `tmp/w-restore/Empty`: first unlock has no "open on another PC" or conflict warning (only the normal "no backup yet" banner). |
| W36 | pass | Token Copy: warning shown, clipboard empty 60 s later. Recovery key Copy (W34 dialog): "Copied. Windows may keep…" warning, clipboard empty after a minute. |
| W37 | pass | `add_files` with `C:\Windows\win.ini` → "access denied: C:\Windows\win.ini is a system folder; choose a folder of your own". |
| W38 | fixed | Create backup → "Save an encrypted backup" (`tmp/w-backup/empty-w38.dossier`, 370 KB); Restore → "Choose a Dossier backup" and "Where should the vault live?" (folder picker) → restored. Fixed `scripts/dialog.ps1` (see below). Fixed: "Last backup" showed the UTC day (6 Dec at 19:00 local on 5 Dec) and backup file names used the UTC date; now the local day. |
| W39 | pass | Sidebar Add files → "Add documents to the vault" with `-Folder` and two names: both added to Empty. |
| W40 | pass | Sources → Add folder… → "Choose a folder to sweep" (folder picker): `tmp/fixtures-photos/rot90` added. |
| W41 | pass | Via dialog: "Save a decrypted copy" (birth cert, byte size = original), "Export decrypted copies" (zip, 2 files), "Export the pack (decrypted)" (W13), "Export the page" (W14, .docx and .md), "Export a decrypted copy" (PDF editor, current version), "Open a vault folder (it has vault.json)" (W9), "Choose where the vault lives" (Throwaway vault). |

## scripts/dialog.ps1 changes

- `SetFocus` on the dialog threw "Target element cannot receive focus": now optional.
- The folder picker exposes its name box and buttons to UI Automation as panes without Value/Invoke patterns, and
  AutomationId "1" also matched list items in the file view. Controls are now driven with Win32 messages (WM_SETTEXT on
  the Edit, posted BM_CLICK on button 1/2), the dialog is matched by title and class `#32770`.
- The save dialog's file name Edit is id 1001 inside a ComboBox (not 1148): found as such.
- `-Title "Print" -Cancel` cancels the WebView2 print preview (its Cancel button is found by name).

## Earlier n/t rows re-tested via scripts/dialog.ps1

A7, A13, B2, D15, D18, E10, G5, L1, L2: see their rows in A.md, B.md, D.md, E.md, G.md and L.md.
