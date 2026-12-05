# H. PDF editor

Run 2026-12-05, Personal vault. Edits on W-2 were undone with Versions → Restore; created test documents deleted afterwards.

| ID | Result | Note |
| --- | --- | --- |
| H1 | pass | W-2 PDF opens with thumbnail and page; a PNG opens as a 1-page PDF with "Save as PDF". |
| H2 | pass | Text box, today's date, highlight, box, draw, signature (pad, "Use signature"), image from the vault and redact all placed (pointer events in the page). |
| H3 | pass | Select, move (224, 520), resize keeps the image ratio (160 → 120 pt wide), Delete key removes. |
| H4 | pass | Undo/redo buttons, Ctrl Z, Ctrl Y and Ctrl Shift Z. |
| H5 | pass | Insert blank, rotate right (90°), duplicate, insert from vault (PG&E page), drag reorder (page 3 to top), delete pages. |
| H6 | pass | Extract page 1 and Split at page 2 made two new PDF documents "(pages 1)" and "(pages 2-3)"; the split pages left the open document. |
| H7 | fixed | 11 fields, Fill from my vault (passport + licence) filled 8, per-field ✓, Apply all, Discard, flatten → saved file has 0 fields and the values in the page text. Fixed: a purple AI value could not be corrected; typing was ignored because the suggestion stayed on top. Typing now replaces that suggestion (src/pages/pdf-editor.tsx). |
| H8 | fixed | Save keeps the previous file as a version ("PDF editor: 2 texts, …"); Save as new makes "(edited)". Export: dialog n/t, `write_export` wrote tmp/edge/visa-form-filled.pdf. Fixed: text written by the editor lost most glyphs in the saved PDF ("Dec 5, 2026" showed as "D 5 6") because pdf-lib's font subsetting drops glyphs; Latin text now uses Helvetica and other scripts the full Thai/Latin font, not subset (src/components/pdf/build.ts). Verified: new save renders "Dec 5, 2026" and "Hello Somjai ทดสอบ". |
| H9 | pass | Versions tab lists the version; its download URL answers the 52 769-byte original; Restore (with confirm) put the original back and kept the edited one as a version. |
| H10 | pass | Back with unsaved changes calls confirm "Leave the editor? Your changes are not saved."; No stays, Yes leaves (confirm stubbed). |
| H11 | pass | Saved file: page text layer gone (only the added marks are text), redacted words absent from the stored text. |

Open, minor: leaving the editor through the sidebar (not Back) drops unsaved edits without asking; the live page does not preview form values (only the side panel shows them); the font-size select was cut to "12 p" (widened, src/pages/pdf-editor.tsx).
