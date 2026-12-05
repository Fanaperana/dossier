# N. Edge cases

Run 2026-12-05, Personal vault. Edge files made by tmp/scripts/gen-edge.mjs in tmp/edge/n-src (fake people), added as a source for the run (folder dialog n/t, `add_source`) and removed afterwards.

| ID | Result | Note |
| --- | --- | --- |
| N1 | pass | Ollama made unreachable (AI on, address 127.0.0.1:11999, nothing listening; Ollama itself left running for other work): search still finds "passport" by keywords (about 2 s per query while it tries Ollama); Ask and Ask AI write say "local AI is not available: cannot reach Ollama at http://127.0.0.1:11999 …". Settings no longer claims every model is "missing" in that state (fixed, see K). |
| N2 | fixed | Password-protected PDF: Errors row, no crash, preview "No password given". Fixed: the reason was the raw Windows text "render pdf: Unable to update the password. The value provided as the current password is incorrect."; now "this PDF is protected with a password" (crates/core/src/winrt.rs). |
| N3 | fixed | Random-bytes PDF and JPEG: Errors rows, no crash. Fixed: reasons were "render pdf: " (empty) and "decode image: The component cannot be found."; now "this PDF is damaged or not a real PDF" and "this image is damaged or in a format Windows cannot read" (crates/core/src/winrt.rs); the image preview showed a broken-image icon, now "This image cannot be shown. The file may be damaged." (src/components/doc-preview.tsx). |
| N4 | fixed | 300-page PDF: read from its first pages (facts from page 1), preview draws 30 pages and says "Showing the first 30 of 300 pages." The AI called it "not a document" (Skipped). Fixed: a Skipped file added by hand got no text and no thumbnail (the Inbox keeps none for skipped files), so it could not be found by its words; import now reads the file again when the Inbox has no text (crates/core/src/inbox.rs, test added). Re-added: 28 420 chars of text up to page 300, thumbnail, found by "EX-4410". |
| N5 | pass | "ใบรับรองถิ่นที่อยู่ 🏠 residence.pdf": Inbox, preview, Add to vault, file name kept, found by "residence" and by the Thai words, zip export to tmp/edge/n5-export.zip (named by title). |
| N6 | pass | 0-byte and 81 MB files appear in no Inbox state (skipped by the sweep); files under 1 KB too (K4). |
| N7 | pass | Same water bill in a/ and b/: one "To review" row, one Duplicates row "same file as …\a\water-bill-oct-2026.txt". |
| N8 | pass | Console errors in this pass: only "toast is not defined" while editing the palette under hot reload (stale component, gone after reload). The parse errors at 1:27 in tmp/dev.log are from the earlier tester's pdf-editor edit. No Rust panics. |

Open, minor: the AI sometimes adds facts that are not in the file (gym card "expires 31 Mar 2026" from "renew every March"; residence certificate "Thailand, expires 31 Dec 2026"); the Visa application pack picks the home insurance policy for "Travel or health insurance".
