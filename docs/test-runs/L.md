# L. Backup and restore

Run 2026-12-05, Personal vault. Files under tmp/l-backup and tmp/l-restored only. File and folder pickers are native dialogs: the `invoke` used by the dialog plugin is read-only, so it cannot be stubbed; the commands behind them were called instead.

| ID | Result | Note |
| --- | --- | --- |
| L1 | pass | Create backup… → "Save an encrypted backup" → `tmp/w-backup/empty-w38.dossier` (370 KB); card then shows "Last backup just now" (wave 5, Empty vault), via scripts/dialog.ps1. |
| L2 | pass | Restore a backup… → "Choose a Dossier backup" → "Where should the vault live?" (folder picker) → `tmp/w-restore/Empty`; it opens with the passphrase, 2 documents with previews (wave 5), via scripts/dialog.ps1. |
| L3 | pass | Into the restored vault folder: "a vault already exists in …"; into tmp/edge: "… is not empty; choose an empty folder". |
| L4 | pass | 16 bytes flipped inside one blob: inspect still reads the manifest, restore refuses "blobs/0e/… is damaged in the backup" and leaves no folder. Half-length file: "this is not a Dossier backup file", nothing left. |
| L5 | pass | A zip export, a PDF and a missing path: "this is not a Dossier backup file" / "not found". |
| L6 | pass | Home shows "You have no backup yet…" with Create backup…; gone after the backup. The empty vault shows no reminder (nothing to back up). |

Open, minor: a truncated backup is reported as "not a Dossier backup file" rather than "damaged"; two vaults with the same name ("Personal") are told apart only by the path line on the lock screen.
