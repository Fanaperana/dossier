# D. Documents

Run 2026-12-05. Personal (10 documents from `tmp/fixtures`) unless noted; D17, D20, D21 in Family so Personal keeps every fixture.

| ID | Result | Note |
| --- | --- | --- |
| D1 | pass | "passport" → both passports; "A12345678" → the valid passport first; "#tax-2025" → the W-2 only; "proof of address" → PG&E bill, bank statement, licence, house book first. Results update after a short delay (semantic step). |
| D2 | pass | "zzqxv nomatch": "Nothing matches" with hint; Clear (x) empties the field and shows all 10. |
| D3 | pass | Expired, Passport, TH and #1990 each give the right rows and a filter chip; Clear goes back to all 10. |
| D4 | pass | Name, Type, Country, Holder, Expires, Added sort both ways (checked the cell order); Number and Tags are not sortable. |
| D5 | pass | By status: Expiring 1 / Valid 2 / No expiry 6 / Expired 1; by type 9 groups; by country United States 7 / Thailand 3; collapsing "No expiry" hid its 6 rows. |
| D6 | pass | Cards view shows thumbnails; still cards after a reload; back to table. |
| D7 | pass | J/K move the preview, Esc closes it, `/` focuses search without typing a slash. |
| D8 | fixed | Title, type, country, holder, number, issuer, issue and expiry date all saved and showed in the list (values set back afterwards). Fixed: custom-property rows were 46 px instead of 28 px because the remove button wrapped under the full-width input (src/components/doc-panel.tsx). Fixed: a country that is not a country ("Narnia") silently erased the stored one; now refused with a clear message and the old value kept (crates/core/src/docs.rs, test added). |
| D9 | fixed | Date `20261-10-04`: error toast and the old value kept in the vault, but the field kept showing the bad value. Fixed: `Editable` goes back to the saved value when the save is refused (src/components/doc-panel.tsx). |
| D10 | pass | "pass" suggested #passport, Enter added it; "Test Tag" saved as `test-tag`; Backspace on the empty input removed the last chip; the chip x removed one. Tags set back. |
| D11 | pass | "Badge ID" = "B-77" added and saved; its x removed it. |
| D12 | pass | Notes saved only on blur (empty before, text after). |
| D13 | pass | Star: sidebar Starred 1 and the Starred view lists it; unstar: view empty. |
| D14 | pass | Typed number "EMP-0042" and a note, then Re-run AI: toast "Queued for the AI. Values you typed stay."; after the AI ran both were kept. |
| D15 | pass | "Save a decrypted copy" → `tmp/edge/w41-doc-copy.png`, 61 383 bytes = the original birth cert.png (wave 5), via scripts/dialog.ps1. |
| D16 | pass | Copy link button and a copy event on the previewed row both put `[[file:<id>\|<title>]]` on the clipboard (toast "Copied a link …"). |
| D17 | fixed | Family: Delete → Keep kept it, Delete → confirm removed it, original file byte-identical. Bug: in the side panel the confirm wrapped into four lines and pushed Keep out of view, and with a Versions tab the Delete button itself was cut off. Fixed: Delete is an icon in the action row and the confirm is its own full-width strip under the title (src/components/doc-panel.tsx). After deleting, the file shows in To review again and can be re-added. |
| D18 | pass | Two rows selected → Zip → "Export decrypted copies" → `tmp/edge/w41-docs.zip` with "01 Document - …" and "02 Document - …" (wave 5); One PDF uses the same dialog, via scripts/dialog.ps1. |
| D19 | pass | Hover cards (real pointer events) on a table name, a card, a Home "Recently added" card and a pack item; a click on the name closed the card and opened the document. |
| D20 | pass | Related: other passport first, then same-holder documents. Versions (Family, after a changed save): tab "Versions 1" with note, size, Open and Restore. |
| D21 | pass | 170-character title wraps in the panel and truncates in table and cards; Thai title renders in table, cards and panel. |
