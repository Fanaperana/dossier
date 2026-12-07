# Screenshot plan for the user manual

62 screenshots, grouped so one agent can take them all in one pass with the Tauri MCP tools. Each entry names the
file to write (under `docs/manual/img/`), the chapter that shows it, its alt text, and exactly what to set up first.
The same instructions sit next to each placeholder in the chapter files (`<!-- shot: … -->`).

## Rules for every shot

- Run the app with `pnpm dev:app` (it loads the debug-only MCP bridge on 127.0.0.1:9223), then connect the Tauri MCP
  server (`driver_session`). Take each picture with `webview_screenshot` and save it as `docs/manual/img/<file>.png`.
- Window size 1280x800 unless the entry says otherwise (`manage_window` to set it). Light theme unless the entry says
  Dark. The dark shots of each group are listed last, so the theme changes once per group.
- Theme: the sidebar moon/sun button, `Ctrl K` → **Light theme** / **Dark theme**, or on the lock screen
  `localStorage.setItem('dossier-theme','dark'); location.reload()` (and `'light'` to go back).
- Fake data only. Never add a real document. Never show a real path with a user name: if a full path shows (lock screen,
  Settings → This vault, Sources), it must be under the test folders; crop or skip anything else.
- Native file dialogs (Add folder…, Add files, Choose backup file…, save dialogs) cannot be clicked through the webview.
  Use `pwsh scripts/dialog.ps1 -Title "<dialog title>" -Path "<path>"`, or call the command behind the dialog
  (`apply add_source`, `add_files`) with `ipc_execute_command`. If neither works, skip the shot and say so.
- Close toasts that would cover the subject (their **x**), and move the pointer away unless the shot is a hover card.
- Never click **Create**, **Delete**, **Save**, **Revoke**, **Restore** or **Change** unless the entry says so. Leave
  edits with **Back → Discard**.

## Test vaults

All under `tmp/test-vaults/` (fake people: Jane Marie Sample, Somjai Tuayang, Alex Testman):

| Vault | Folder | Passphrase | Holds |
| --- | --- | --- | --- |
| Personal | `tmp/test-vaults/personal` | `orange river quiet lamp` | The `tmp/fixtures` documents (US and Thai IDs, passports, licence, W-2, bills, statements), pages such as *Visa notes*, packs, tokens, versions |
| Family | `tmp/test-vaults/family` | `green field tall door` | Copies from `tmp/edge/family-src` |
| Empty | `tmp/test-vaults/empty` | `empty vault test pass` | Nothing (for empty states) |
| Shots (made during the pass) | `tmp/test-vaults/shots` | `shots vault test pass` | Made in shot 9, removed at the end |

Recovery keys of the test vaults are in `tmp/test-vaults/keys.txt`. Do not show a real-looking key anywhere except
shot 9 (the throwaway Shots vault).

## Set up before you start

1. Ollama running with `qwen3-vl:8b-instruct`, `qwen3:8b` and `nomic-embed-text` (needed for shots 10, 11, 13, 34, 50,
   55). In each vault, **Settings → Local AI** on, address `http://127.0.0.1:11434`.
2. Personal: **Settings → Security → Lock after** = 15 minutes; MCP server on, port 47833. Inbox **To review** empty.
3. Personal holds a page with links to documents, a checklist and tags (for example *Visa notes*). If not, make one:
   title *Visa notes*, icon 🛂, tag `visa`, a checklist of three items and `[[` links to the valid passport and the
   utility bill.
4. Personal Delegation has at least one live token (tag scope) and one revoked token. If not, create
   *Claude – tax season* (tag `tax`) and *Old helper* (tag `passport`), then revoke *Old helper*.
5. Window 1280x800, light theme, all vaults locked (lock screen showing).

## Order of the pass

A (lock screen) → B (create and use the Shots vault) → C (Empty) → D (Personal: light shots, then dark) →
E (Family) → clean up.

**Group B setup, in this order:** shot 9 creates the vault; for shot 10 add the source `tmp/fixtures` and sweep; when
it is done take shot 11; then add the source `tmp/edge/n-src` and sweep for shot 12; then in Inbox **To review** tick
all and **Add to vault**, and add `tmp/fixtures-form/visa-form.pdf` with **Add files** for shot 13. The password of the
protected test PDF is in `tmp/wave5-ui-checks.md` (W26) if you need it; it is not shown in any shot.

## Clean up afterwards

1. Lock. Remove the Shots vault: `workspace_forget` for `tmp/test-vaults/shots`, then delete that folder.
2. Make sure `tmp/test-vaults/family/in-use.json` is gone (shot 5).
3. Personal: if shot 28 needed a new version of the W-2, open the W-2 → **Versions** → **Restore** the earlier one.
4. Set the theme back to light.

## The shots

### A. Lock screen (no vault unlocked)

1. **create-vault.png** (01-install-and-first-vault.md, "The Create a vault screen with six rolled Diceware words and a strong passphrase")  
   Lock screen of the test app. Click **New vault** (it opens "Create a vault"). Keep the name Personal. Replace the Folder text with a neutral path such as `D:\Vaults\Personal` (the suggested one holds the Windows user name; nothing is created there). Keep **6** words and click **Roll words** so the numbered grid of six words shows, the meter shows 4 green bars and "Strong", and both passphrase fields are filled. Do not click Create. Light theme, 1280x800.
2. **lock-screen.png** (02-lock-unlock-and-recovery.md, "The lock screen with the Personal and Family vaults")  
   Lock screen with at least the Personal and Family vaults listed (lock first if needed). Click Personal so it has the blue border and tick. Passphrase field empty. Light, 1280x800.
3. **unlock-recovery.png** (02-lock-unlock-and-recovery.md, "The lock screen in recovery-key mode")  
   Lock screen, Personal chosen. Click "Forgot it? Use the recovery key" so the field label is "Recovery key" with the XXXX-XXXX… placeholder. Field empty. Light, 1280x800.
4. **new-passphrase.png** (02-lock-unlock-and-recovery.md, "Set a new passphrase, shown after a recovery-key unlock")  
   Lock screen, Personal chosen, "Forgot it? Use the recovery key", type the Personal recovery key from tmp/test-vaults/keys.txt, Unlock (it takes a few seconds). Capture "Set a new passphrase" with both fields empty and the **Roll words** row (4 / 6 / 8) under New passphrase. Then click **Not now** (do NOT set a new passphrase). Light, 1280x800.
5. **unlock-in-use.png** (02-lock-unlock-and-recovery.md, "The warning for a vault that is open on another PC, with Open anyway")  
   Lock any vault. Write the file tmp/test-vaults/family/in-use.json with {"machine":"000000000000000000000000","pid":1,"heartbeat":<current unix seconds minus 120>}. On the lock screen choose Family, type `green field tall door`, click Unlock. Capture the red message, the grey box and the "Open anyway" button. Then delete in-use.json. Light, 1280x800.
6. **restore-start.png** (12-backup-restore-and-new-pc.md, "Restore a backup, before a file is chosen")  
   Lock screen, click "Restore a backup…". The "Restore a backup" card with "Choose backup file…" and Back. Light, 1280x800.
7. **restore-ready.png** (12-backup-restore-and-new-pc.md, "A backup file checked and ready to restore")  
   Lock screen → Restore a backup… → Choose backup file… → pick tmp/Personal-backup.dossier (native dialog: use scripts/dialog.ps1 -Title "Choose a Dossier backup"). Replace the "Restore into" field with the full path of tmp/test-vaults/restore-preview (the suggested one holds the Windows user name). Capture the card with vault name, counts, date, path and the "Restore into" field. Do NOT click Restore. Click Back after. Light, 1280x800. If the native dialog cannot be driven, skip this shot.
8. **lock-screen-wrong-dark.png** (02-lock-unlock-and-recovery.md, "The lock screen in dark mode with the wrong-passphrase message")  
   Switch to the dark theme first: run `localStorage.setItem('dossier-theme','dark'); location.reload()` in the webview (or unlock any vault, Ctrl K → Dark theme, lock again); switch back to light the same way after. Lock screen, Personal chosen, type `wrong words here` and click Unlock so "wrong passphrase or recovery key" shows in red. Dark, 1280x800.

### B. The throwaway Shots vault

9. **recovery-key.png** (01-install-and-first-vault.md, "The recovery key screen with Copy, Print and the confirmation box")  
   Lock screen → New vault. Name: Shots. Folder: tmp/test-vaults/shots (full path). Passphrase `shots vault test pass` in both fields. Click Create encrypted vault. Capture the "Your recovery key" screen with the box NOT ticked (Open my vault is grey). Write the key into tmp/test-vaults/keys.txt as "Shots: <key>" for later shots. Light, 1280x800.
10. **sources-sweeping.png** (03-sources-and-sweeping.md, "A sweep in progress: the local AI is reading a file")  
   In the Shots vault: Sources → add the source tmp/fixtures (folder dialog: scripts/dialog.ps1, or apply add_source). Click Sweep now and capture while the card says "The local AI is reading" with a file name and "N waiting", and the Pause button shows. The sidebar's status card at the bottom left should be visible too. Light, 1280x800.
11. **inbox-review.png** (04-inbox.md, "The Inbox, To review tab, with the preview of a passport open")  
   Shots vault after the sweep of tmp/fixtures has finished (the card says Up to date). Inbox, To review tab. Click the passport row (IMG_20240311_101532 / "Passport … Jane Marie Sample") so the preview panel shows its facts and the picture. Light, 1280x800.
12. **inbox-pdf-password.png** (04-inbox.md, "The Open a protected PDF dialog from the Errors tab")  
   In the Shots vault, add the source tmp/edge/n-src and sweep. Inbox → Errors tab: the row locked-statement.pdf shows "Enter password…". Click it so the dialog "Open a protected PDF" shows with an empty password field. Light, 1280x800.
13. **pdf-fill.png** (09-pdf-editor.md, "Fill from my vault: purple suggestions in the Form tab")  
   Shots vault with the fixtures added to the vault and tmp/fixtures-form/visa-form.pdf added (Add files). Open the visa form in the PDF editor, Form tab, set **Field font** to Mono, click Fill from my vault, keep the suggested documents, click Use, wait for the AI. Capture the purple values, the ✓ buttons and "AI suggested N of 11 · 0 accepted" with Apply all / Discard. Do not apply. Light, 1280x800.
14. **delegation-token-created.png** (11-delegation-and-mcp.md, "The token window with the setup snippets")  
   Shots vault (so no real-looking vault gets a token), Delegation → New access token, name "Test agent", tag `passport`, Create token. Capture "Token for Test agent" with the Token, Claude Code and JSON blocks. Click Done after. Light, 1280x800 (taller if cut).

### C. The Empty vault

15. **home-empty.png** (01-install-and-first-vault.md, "Home of an empty vault with the three Get started steps")  
   Unlock the Empty vault (passphrase `empty vault test pass`). Home screen with "Get started" steps 1 to 3. Light, 1280x800.
16. **delegation-empty.png** (11-delegation-and-mcp.md, "Delegation before the first token")  
   Empty vault, Delegation page: MCP card, "No tokens yet…" box and "No agent has used the vault yet." Light, 1280x800.

### D. The Personal vault

17. **home.png** (01-install-and-first-vault.md, "Home of a vault with documents")  
   Personal vault, Home (after unlock). Search box, the four counters, Needs attention, Packs and Recently added visible. If the amber backup reminder shows, keep it. Light, 1280x800.
18. **vault-menu.png** (02-lock-unlock-and-recovery.md, "The vault menu at the top of the sidebar, with Lock now and Switch or create vault")  
   Unlocked Personal vault, Home. Click the vault name "Personal" at the top left of the sidebar so its menu opens (document count, Lock now, Switch or create vault…). Light, 1280x800.
19. **sources.png** (03-sources-and-sweeping.md, "The Sources page with two sources and suggested places")  
   Sources page of the Personal vault (tmp/fixtures is a source; it says "13 files · swept …"). Idle state: the card says "Up to date". Suggested places visible below. Light, 1280x800.
20. **inbox-empty.png** (04-inbox.md, "The Inbox when everything is reviewed")  
   Personal vault, Inbox, To review tab with nothing pending: "Nothing to review". No preview open. Light, 1280x800.
21. **docs-table.png** (05-documents.md, "All documents as a table")  
   Personal vault, All documents, table view, no preview open, Group by "No groups", sorted by Added (default). At 1280 wide the Added column is hidden (it shows from 1360). Light, 1280x800.
22. **docs-grouped.png** (05-documents.md, "The table grouped by status")  
   Personal vault, All documents, table, group box set to "By status" (groups Expiring / Valid / No expiry / Expired). No preview. Light, 1280x800.
23. **docs-cards.png** (05-documents.md, "All documents as cards")  
   Personal vault, All documents, Cards view, no preview. Point at the PG&E bill card and tick its box (top left), then tick the valid US passport card, so both show a red frame and the header shows "2 selected", One PDF, Zip. Move the pointer to an empty area (no hover card). Untick both after. Light, 1280x800.
24. **docs-preview.png** (05-documents.md, "A Thai ID card open in the side preview")  
   Personal vault, All documents table. Click the Thai national ID card row so the side preview shows its facts and the card picture; the x and the document buttons are in the panel's header. Light, 1280x800.
25. **docs-hover.png** (05-documents.md, "A hover card over a passport name")  
   Personal vault, All documents table, no preview. Move the pointer over the name of the valid US passport and wait 1 s so its hover card shows (picture, Passport, United States, expiry, holder Jane Marie Sample, number). Light, 1280x800.
26. **docs-properties.png** (05-documents.md, "The properties of a document")  
   Personal vault, side preview of the US driver's licence. Scroll the panel so Type, Country, Holder, Number, Issuer, Issued, Expires, Tags, any extra property and "Add a property" are visible. Click "Add a property" so the Name / Value inputs show (leave them empty). Light, 1280x800.
27. **docs-related.png** (05-documents.md, "The Related tab of a passport")  
   Personal vault, side preview of the valid US passport, Related tab open (shows the old passport and other Jane Marie Sample documents with "same holder", and any page that mentions it). Light, 1280x800.
28. **docs-versions.png** (05-documents.md, "The Versions tab of an edited visa form")  
   Personal vault, side preview of the Visitor Visa Application (it has two versions from earlier PDF editor saves). Versions tab open. Light, 1280x800.
29. **docs-export.png** (05-documents.md, "Two documents ticked, with One PDF and Zip")  
   Personal vault, All documents table, no preview. Tick two rows (passport and utility bill). The header shows "2 selected", One PDF, Zip. Light, 1280x800.
30. **search-proof-of-address.png** (06-search-and-ask.md, "Search for proof of address")  
   Personal vault, All documents, type `proof of address` in the search box and wait 1 s. Results with the utility bill (PG&E) first. No preview. Light, 1280x800.
31. **palette.png** (06-search-and-ask.md, "The command palette with recent documents and commands")  
   Personal vault, Home. Press Ctrl K. Palette open with an empty input: "Recent documents", then the commands list. Light, 1280x800.
32. **palette-search.png** (06-search-and-ask.md, "The command palette while searching for passport")  
   Personal vault, Ctrl K, type `passport` and wait 1 s. Shows the Documents group with both passports (Passport · …5432 and …5678), "See all results for “passport”", Pages, then "Ask Dossier: passport". Light, 1280x800.
33. **ask-empty.png** (06-search-and-ask.md, "Ask Dossier before the first question")  
   Personal vault, click Ask Dossier in the sidebar. The empty state "What do you need?" with the five example chips. Light, 1280x800.
34. **ask-answer.png** (06-search-and-ask.md, "An answer about the passport expiry, with document cards")  
   Personal vault, Ask Dossier, click the example "When does my passport expire?" and wait for the answer (needs Ollama with qwen3:8b). Shows the answer, the document cards and the "1 search · 2.6 s" line with Save as page. Light, 1280x800.
35. **pages-list.png** (07-pages.md, "The Pages list with a row of tags")  
   Personal vault, Pages list (sidebar Pages). Shows the page cards and the "Tags:" row. Light, 1280x800.
36. **page-editor.png** (07-pages.md, "A page with linked documents and the side panel")  
   Personal vault, open the page "Visa notes" (or any page with [[ links to documents, a checklist and tags). Edit mode, side panel "Links and related" open, cursor not on a link so chips show. Light, 1280x800.
37. **page-slash-menu.png** (07-pages.md, "The slash menu")  
   Personal vault, a page in edit mode. Click at the end of the text, press Enter, type `/` so the block menu shows all items (Heading 1 … Ask AI). Light, 1280x800.
38. **page-link-picker.png** (07-pages.md, "The link list after typing [[pass")  
   Personal vault, page Visa notes in edit mode. Click at the end of the last line, press Enter, type `[[pass` so the ranked picker shows the two passports (…5432, …5678) and the page "When does my passport expire?". After the shot press Esc and delete the 7 typed characters (the line and the Enter) so the page is as before. Light, 1280x800.
39. **page-read-view.png** (07-pages.md, "A page in read view")  
   Personal vault, the same page as page-editor.png, click Read view (book icon). Light, 1280x800.
40. **page-ask-ai.png** (07-pages.md, "The Ask AI window")  
   Personal vault, a page that links 2+ documents, click Ask AI in the header. The dialog "Ask AI to write" with the five presets and an empty box. Light, 1280x800.
41. **packs-visa.png** (08-packs.md, "The Visa application pack, ready to send, with two optional lines missing")  
   Personal vault, Packs, click "Visa application". The pack's icon, summary card, the bars, One PDF / Zip, and all item rows visible. Light, 1280x800.
42. **packs-preview.png** (08-packs.md, "A pack with the passport's side preview open and the pack list shrunk to icons")  
   Personal vault, Packs → Visa application. Click the chosen document of the first line (US Passport - Jane Marie Sample) so the side preview opens on the right and the pack list shrinks to icons. Pointer away. Close with x after. Light, 1280x800.
43. **packs-editor.png** (08-packs.md, "The pack editor: the passport item open with its presets and How many, the live check on the right")  
   Personal vault, Packs → Visa application → Edit. The full-page editor: open the first item (Passport, valid 6+ months) so Accepts, How many, the Must stay valid for / Issued within the last presets, Optional and Note show; the Live check on the right lists every item. Do not save: click **Cancel** after. Light, 1280x800.
44. **pdf-editor.png** (09-pdf-editor.md, "The PDF editor with a W-2 open, Mono chosen as the text font and a Mono text box selected")  
   Personal vault, open "W-2 2025 Acme" and click Edit PDF (preview header). Choose **Mono** in the top bar's font box, press T and click under the table; type `Checked 6 Dec 2026 - JMS` in the Selection tab's Text box so the box shows in Mono and the Selection tab shows Font Mono. Do NOT save; Back → Discard after. Light, 1280x800.
45. **pdf-marks.png** (09-pdf-editor.md, "Marks on a page: a Thai text box, a highlight and a selected drawing with its resize handle")  
   Personal vault, W-2 in the PDF editor. Add a text box with `ที่อยู่ Somjai Tuayang`, a highlight over a line, and a small drawing (P). Then press V and click the drawing so its resize square shows and the Selection tab shows "Drawing". Do NOT save; Back → Discard after the shot. Light, 1280x800.
46. **pdf-signature.png** (09-pdf-editor.md, "The signature pad")  
   Personal vault, PDF editor open on any PDF, press S. The "Draw your signature" dialog with a short scribble drawn in it (Use signature enabled). Do not place it. Light, 1280x800.
47. **pdf-redact.png** (09-pdf-editor.md, "A redaction box with the warning strip")  
   Personal vault, W-2 in the PDF editor, press X and drag a box over the wages amount. The red warning strip at the top of the right panel shows "1 redaction. …". Do NOT save; Back → Discard after. Light, 1280x800.
48. **unsaved-changes.png** (09-pdf-editor.md, "The unsaved changes dialog")  
   Personal vault, any PDF in the PDF editor, add one text box (do not save). Press Ctrl K, choose Home. The dialog "You have unsaved changes" with Cancel, Discard, Save. Then click Discard. Light, 1280x800.
49. **paste-image.png** (10-clipboard-and-drop.md, "Add from the clipboard: a pasted screenshot")  
   Personal vault, Home. Copy a small PNG of a fake card (for example a crop of tmp/fixtures/Pictures/Phone/IMG_20250902_183011.jpg) to the clipboard, click an empty area of the window and press Ctrl V (or dispatch a paste event with that PNG). The dialog "Add from the clipboard" with the picture, the file line "Pasted <date>.png", Title and Tags. Do not click Add to vault; Cancel after. Light, 1280x800.
50. **paste-text.png** (10-clipboard-and-drop.md, "Paste into Dossier: text with three choices")  
   Personal vault, Home. Put this text on the clipboard: "Packing list for the Bangkok trip\n- passport\n- visa printout\n- hotel booking" and press Ctrl V outside any field (or dispatch window event 'dossier:paste' with {kind:'text', text:…}). Wait until the AI suggestion arrives ("AI pick" pill). Do not create; Cancel after. Light, 1280x800.
51. **paste-link.png** (10-clipboard-and-drop.md, "The Dossier link window")  
   Personal vault, Home. Open any document's preview, click Copy link, close the preview, click an empty area and press Ctrl V. The small "Dossier link" dialog with the title and Open. Light, 1280x800.
52. **delegation.png** (11-delegation-and-mcp.md, "The Delegation page with a live token, revoked tokens and agent activity")  
   Personal vault, Delegation page: the green "MCP server is on" card with the URL, the token list (at least one live token with tag pills and **Revoke**, revoked tokens with **Remove**), and Agent activity below. Light, 1280x800.
53. **delegation-new-token.png** (11-delegation-and-mcp.md, "The New access token window")  
   Personal vault, Delegation → New access token. Name "Claude – tax season", tag `tax` added, no type, both switches off, no expiry. Do not create. Light, 1280x800.
54. **settings-backup.png** (12-backup-restore-and-new-pc.md, "The Backup and new computer card in Settings")  
   Personal vault, Settings, scroll to the card "Backup and new computer" (Last backup …, Create backup…, the four numbered steps). Light, 1280x800.
55. **settings-ai.png** (13-settings.md, "Settings: the Local AI card")  
   Personal vault, Settings, top of the page: the Local AI card with the switch on, the address, the three models showing green "installed", and "Ollama is running with N models." Light, 1280x800.
56. **settings-security.png** (13-settings.md, "Settings: the Security card with the data-key box ticked")  
   Personal vault, Settings, scroll so the Security card is at the top: Lock after = 15 minutes, the three passphrase fields empty and aligned in one column, the **Roll words** row under New passphrase, and the box "Also replace the data key…" ticked so the long explanation shows. Do NOT click Change; untick after. Light, 1280x800.
57. **activity.png** (13-settings.md, "The Activity page")  
   Personal vault, Activity page (sidebar). Rows from you, dossier and an agent if any. Light, 1280x800.
58. **home-dark.png** (01-install-and-first-vault.md, "Home in dark mode")  
   Same as home.png in dark theme (moon button at the bottom of the sidebar). Dark, 1280x800.
59. **docs-table-dark.png** (05-documents.md, "All documents as a table in dark mode")  
   Same as docs-table.png but dark theme (sidebar moon button). Dark, 1280x800.
60. **page-editor-dark.png** (07-pages.md, "The same page in dark mode")  
   Same as page-editor.png in dark theme. Dark, 1280x800.
61. **packs-visa-dark.png** (08-packs.md, "The same pack in dark mode")  
   Same as packs-visa.png in dark theme. Dark, 1280x800.

### E. The Family vault

62. **home-backup-reminder.png** (12-backup-restore-and-new-pc.md, "The backup reminder on Home")  
   Family vault (passphrase `green field tall door`), Home, if it shows the amber backup reminder (it does when Family was never backed up). Do not click Create backup. Light, 1280x800. If no reminder shows, skip this shot.

