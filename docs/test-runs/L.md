# L. Backup and restore

Run 2026-12-05, Personal vault. Files under tmp/l-backup and tmp/l-restored only. File and folder pickers are native dialogs: the `invoke` used by the dialog plugin is read-only, so it cannot be stubbed; the commands behind them were called instead.

| ID | Result | Note |
| --- | --- | --- |
| L1 | n/t | Save dialog n/t. `backup_export` to tmp/l-backup/Dossier Personal 2026-12-05.dossier: 30 files, 1.35 MB, 27 ms; the zip holds vault.json, index.db (after a WAL checkpoint), blobs and manifest.json. Settings card then shows "Last backup 4 min ago · 5 Dec 2026". |
| L2 | n/t | Open dialog n/t. `backup_inspect` (Personal, 15 documents, 3 pages) and `backup_restore` into tmp/l-restored/Personal; it then appears on the lock screen and opens with the passphrase: 15 documents, 3 pages, the paste added to "Visa notes" this run, both tokens, sources; files open (Thai ID preview and facts). |
| L3 | pass | Into the restored vault folder: "a vault already exists in …"; into tmp/edge: "… is not empty; choose an empty folder". |
| L4 | pass | 16 bytes flipped inside one blob: inspect still reads the manifest, restore refuses "blobs/0e/… is damaged in the backup" and leaves no folder. Half-length file: "this is not a Dossier backup file", nothing left. |
| L5 | pass | A zip export, a PDF and a missing path: "this is not a Dossier backup file" / "not found". |
| L6 | pass | Home shows "You have no backup yet…" with Create backup…; gone after the backup. The empty vault shows no reminder (nothing to back up). |

Open, minor: a truncated backup is reported as "not a Dossier backup file" rather than "damaged"; two vaults with the same name ("Personal") are told apart only by the path line on the lock screen.
