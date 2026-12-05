# M. Global

Run 2026-12-05, Personal vault (M6 in the Empty vault).

| ID | Result | Note |
| --- | --- | --- |
| M1 | pass | Every palette command run from Ctrl K: Home, Ask Dossier, Pages, New page (made "Untitled", deleted after), All documents, Inbox, Packs, Sources, Delegation, Activity, Settings, Paste from clipboard… (see I5), Sweep sources now, Light theme, Dark theme, Lock the vault (lock screen, vault locked). "Add files…" opens a native dialog: n/t (I6 covers `add_files`). |
| M2 | pass | Sidebar moon button switches to dark (label becomes "Light mode"), sun button back to light. |
| M3 | pass | Dark on Home, Ask, All documents (with peek), Inbox, Pages, a page with the side panel, Packs (Visa application), Sources, Delegation, Activity, Settings and the PDF editor: no light panel found (script check of backgrounds) except the document paper, which is white on purpose. |
| M4 | fixed | 980 px: Home's Packs column ran past the window ("All pac…", counts cut, horizontal scroll) because the two grid columns could not shrink below their content; now `minmax(0, …)` columns (src/pages/home.tsx). All other pages, the doc peek and the PDF editor (toolbar wraps to two rows) have no cut buttons; the documents table scrolls sideways by design. |
| M5 | fixed | Crash simulated by setting the error boundary's state (no real crash at hand): "This screen hit an error" with the message and Go home, which returns Home. Fixed: when the broken screen was Home itself, Go home did nothing (route unchanged, so the boundary never reset); it now clears the error first (src/components/error-boundary.tsx). |
| M6 | fixed | Empty vault: Home "Get started", Ask (answers "No passport found…"), All documents / Expiring / Expired / Starred ("No documents here yet"), Inbox, Pages, Packs (6 built-in), Sources, Delegation, Settings, palette: no errors. Fixed: Activity showed only the column headers; it now says "Nothing yet. Changes, exports and agent requests show up here." (src/pages/settings.tsx). |
