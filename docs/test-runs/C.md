# C. Inbox

Run 2026-12-05. C1, C2, C11 in Personal; the rest in Family with copies under `tmp/edge/family-src` (AI off, so keyword confidences 66–100%).

| ID | Result | Note |
| --- | --- | --- |
| C1 | fixed | Six tabs with right rows and hint text (Skipped: 2 with reasons "no text found" / "the AI says this is not a document"; Duplicates: the passport twin "same file as …"). Fixed: a stray vertical scrollbar on the tab strip (`overflow-y-hidden`, src/pages/inbox.tsx). |
| C2 | pass | Previews: image (passport), PDF (W-2), DOCX (letter), text (`lease-agreement.txt`). |
| C3 | pass | Three quick A presses (40 ms apart) added three files, one each, preview moved on. |
| C4 | pass | I ignored "kbank copy" and the preview moved to the next row. |
| C5 | pass | Select all (3) → Ignore: 3 ignored. Ignored → select all → Add to vault: "Added 2 files" plus a clear error for the deleted one. |
| C6 | pass | Ignored → select → "Move back to review": back in To review. |
| C7 | pass | Skipped "photo copy" (0%, no text) → Add to vault: added. |
| C8 | fixed | "Add sure ones (3)" added only the 100% files; 84% and 66% stayed. Fixed: the Sure column was green from 80%, so 84% looked sure but was not added; colour now uses the same 85% constant, and the button is hidden when no file is sure instead of showing "(0)" (src/pages/inbox.tsx). |
| C9 | pass | `c9-change.docx` changed after reading → Add: "the file changed since it was read; it is queued again"; it was read again and then added with the new bytes. |
| C10 | pass | `c10-delete.jpg` deleted → Add: "the file … was moved or deleted"; row stays in To review. |
| C11 | pass | Personal with every file decided: "Nothing to review" with the hint text. |
