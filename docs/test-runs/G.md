# G. Packs

Run 2026-12-05, Personal vault (G6 in a new empty vault).

| ID | Result | Note |
| --- | --- | --- |
| G1 | pass | All 6 built-in packs show the right states from the data: e.g. Thai visa extension 2 of 4 (bank statement "Too old: 66 days old; 30 days or newer needed", visa and marriage certificate missing), US tax filing W-2 "Too old" (AI set issue date 2025-01-01). Fixed while here: the document column was a fixed 300 px and labels wrapped one word per line at 1028 px; it is now 42% up to 300 px (src/pages/packs.tsx). |
| G2 | fixed | The "Choose another document" select was invisible (transparent text, no icon), so a user could not find it. Now a ChevronsUpDown button over the native select (src/pages/packs.tsx). Choosing the Thai household registration kept after switching packs; the x reset went back to the PG&E bill. |
| G3 | pass | Edit: add two items, remove a third, types (passport), "proves address", must stay valid 180 → 2000 days (state became "Expires too soon: valid only 1560 more days"), issued within 90, Optional switch; all saved. |
| G4 | fixed | New pack and Delete work. Fixed: "Save as a copy" only renamed the form and left "Delete pack" pointing at the original (a user deleting "the copy" would delete the original); it now saves the copy at once. Delete pack had no confirmation and no error toast; now asks "Delete for good?" first (src/pages/packs.tsx). |
| G5 | pass | One PDF → "Export the pack (decrypted)" → `tmp/edge/w13-thai-pack.pdf`, 5 pages, Thai text renders (wave 5), via scripts/dialog.ps1. |
| G6 | pass | New vault "Empty" (tmp/test-vaults/empty): every item of all 6 packs "missing", optional ones marked Optional, export buttons disabled. |

Open, minor: an item "issued within N days" counts a document with no issue date by its added date, so a just-added undated file (an AI-misread "property deed") passed "Proof of address (last 3 months)". Design choice in `packs::problem`; left as is.
