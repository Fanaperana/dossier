# I. Clipboard and drop

Run 2026-12-05, Personal vault. Pastes are real `paste` events (DataTransfer) on the window; the palette read the real Windows clipboard.

| ID | Result | Note |
| --- | --- | --- |
| I1 | fixed | New page made "packing list for the trip" with the AI title and tags; Add to a page appended the text to "Visa notes"; Vault document filed a .txt that the AI read ("Library card - Somchai Testperson"). Fixed: a late AI suggestion overwrote the choice, title and tags the user had already set (picked "Vault document", the AI answer switched it to "Add to a page"); user edits now win (src/components/paste-catcher.tsx). |
| I2 | pass | Pasted PNG shows a preview and "Pasted 2026-12-05 06.42.png 9 KB"; Add to vault, AI named it "Parking Permit P-2291 - Alex Testman". |
| I3 | pass | `[[file:id|title]]` opens the "Dossier link" dialog; Open peeks the Thai bank statement. |
| I4 | pass | Paste into the documents search field: no dialog, event not cancelled. |
| I5 | fixed | Palette "Paste from clipboard…" opens the same dialog (after WebView2's one-time "See text and images copied to the clipboard" prompt, answered Allow). Fixed: with an empty or unreadable clipboard the command did nothing; it now says so in a toast (src/components/command-palette.tsx). |
| I6 | n/t | Native OS drop cannot be driven. Emitted `tauri://drag-drop` with tmp/edge/dropped-dentist.txt: the app's drop handler called `add_files`, toast "1 file added", Inbox opened, file read. |
