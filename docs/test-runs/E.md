# E. Pages

Run 2026-12-05, Personal vault, AI on (qwen3:8b).

| ID | Result | Note |
| --- | --- | --- |
| E1 | pass | New page from the sidebar, the Pages list (tag-filtered list pre-fills the tag) and Ctrl K "New page"; typed text autosaved (checked with `page_get` after ~1 s). |
| E2 | pass | Title, icon (🛂), tag `visa` and Star (More menu) all saved; sidebar shows icon, title and star. |
| E3 | fixed | All 13 `/` items insert the right block (H1-H3, bullets, numbers, checklist, quote, divider, code, table, link to document/page open the picker, Ask AI opens the dialog). Fixed: list text was drawn grey (`t.list` tagged faint in the highlight style), now normal text like the read view (src/components/editor/cm-editor.tsx). |
| E4 | pass | Checkbox click toggles `- [ ]` / `- [x]` and saves. |
| E5 | pass | `[[` lists documents and pages and filters ("w-2" → W-2 only); `[[page:` only pages; "/link to document" only documents. Enter inserts the chip. Two passports with the same title look identical in the picker (minor). |
| E6 | pass | Hover card on a chip (thumbnail, type, expiry); click opens the page / the document panel; side-panel and read-view chips open too. |
| E7 | pass | Read view renders headings, lists, checkbox, quote, code, table and chips; chip click opens. |
| E8 | fixed | Presets, free text (Ctrl Enter) and selection (replaced "Trip to Bangkok checklist" with the capitals version) all insert Markdown; AI off → toast "Local AI is off. Turn it on in Settings." Fixed: with no cursor placed yet the AI text went above the whole page (cursor 0); now it goes at the end until the user clicks into the text (src/components/editor/cm-editor.tsx). |
| E9 | pass | Synthetic paste of a PNG: added to the vault (toast), `[[file:…\|Pasted 2026-12-05 06.21]]` inserted at the cursor. |
| E10 | n/t | Save dialog not driven; same code path (`markdownToDocx` + `write_export`) wrote tmp/edge/visa-notes.md (424 B) and .docx (10 KB, all headings, list items, checklist and chip titles in document.xml). |
| E11 | pass | "Save to the vault as Word" made `Untitled.docx` with the page tag `visa` and added a "Saved as Word" chip to the page. |
| E12 | fixed | Links (3) and backlinks right, click opens. Fixed: Related ignored the holder of linked documents although the panel says "share a tag or the holder with the documents linked here"; pages now take the holders of their linked documents (crates/core/src/pages.rs, test extended). Visa notes now lists the other Jane Marie Sample documents as "same holder". |
| E13 | pass | Delete page: Keep keeps it, Delete removes it and goes to Pages; the page that linked to it no longer lists it (`links_pages` 0). |
| E14 | fixed | Pages list right, newest first. Fixed: the tag filter (`Pages tagged #…`) existed but nothing led to it; the list now has a "Tags:" row of clickable tags (src/pages/page-editor.tsx). Also fixed the card excerpt showing a cut-off 4th line. |

Also fixed: opening a link, the read view or leaving a page saved it even when nothing changed, so "Edited" jumped to "just now" and the list order changed on every visit (src/pages/page-editor.tsx, saves only when dirty).
