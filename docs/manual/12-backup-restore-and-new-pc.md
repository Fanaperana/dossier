# 12. Backup, restore and a new PC

A backup is one `.dossier` file with every document, page, tag, pack, token and setting of a vault. It stays encrypted:
it is a copy of the vault as it is on disk, never decrypted. Without your passphrase or recovery key nobody can open it.
Each file inside has a checksum, so a damaged copy is refused instead of restored half.

## Make a backup

1. Open **Settings** and find the card **Backup and new computer**. It says **Last backup 3 d ago** (green shield) or
   **No backup yet** (amber).
2. Click **Create backup…**.
3. Choose where to save. The name is ready, for example *Dossier Personal 2026-12-05.dossier*. Click **Save**.
4. A message says, for example, *Backup saved: 30 files, 1.4 MB, in 0.1 s.* and the path.

![The Backup and new computer card in Settings](img/settings-backup.png)
<!-- shot: [Personal] Personal vault, Settings, scroll to the card "Backup and new computer" (Last backup …, Create backup…, the four numbered steps). Light, 1280x800. -->

Keep the backup on a USB drive or in cloud storage, away from this PC.

### The reminder on Home

If the vault has documents and the last backup is more than a month old (or there is none), Home shows an amber line:
*You have no backup yet. One encrypted file moves everything to a new PC.* (or *Your last backup is more than a month
old.*) with a **Create backup…** button. It goes away after a backup.

![The backup reminder on Home](img/home-backup-reminder.png)
<!-- shot: [Family] Family vault (passphrase `green field tall door`), Home, if it shows the amber backup reminder (it does when Family was never backed up). Do not click Create backup. Light, 1280x800. If no reminder shows, skip this shot. -->

## Move to a new PC

1. On the old PC, make a backup (above).
2. Copy the `.dossier` file to the new PC (USB drive, cloud folder, network).
3. Install Dossier on the new PC (see [chapter 1](01-install-and-first-vault.md)).
4. Start Dossier. On **Create a vault**, click **Moving from another PC?**. (If the new PC already has a vault, click
   **Restore a backup…** on the lock screen instead.)
5. Follow **Restore a backup** below.
6. Unlock the restored vault with your passphrase or your recovery key.
7. Set up the local AI on the new PC ([chapter 13](13-settings.md#local-ai)), and check **Sources**: folders of the old PC
   that do not exist here show **Not found**. Remove them and add the new ones.

## Restore a backup

![Restore a backup, before a file is chosen](img/restore-start.png)
<!-- shot: [Lock] Lock screen, click "Restore a backup…". The "Restore a backup" card with "Choose backup file…" and Back. Light, 1280x800. -->

1. On the lock screen, click **Restore a backup…**. You see **Restore a backup**:
   *Moving to a new computer? Choose the .dossier file you made on the old one.*
2. Click **Choose backup file…** and pick the `.dossier` file.
3. Dossier checks the file and shows the vault name, the number of documents and pages, the date it was made, and the
   file path.
4. **Restore into (an empty folder)** shows where the vault will go, for example `…\Documents\Dossier\Personal`.
   Change it, or click the folder button to pick a place.
5. Click **Restore**. You see the lock screen with the restored vault chosen.
6. Type your passphrase (or use **Forgot it? Use the recovery key**) and click **Unlock**.

![A backup file checked and ready to restore](img/restore-ready.png)
<!-- shot: [Lock] Lock screen → Restore a backup… → Choose backup file… → pick tmp/Personal-backup.dossier (native dialog: use scripts/dialog.ps1 -Title "Choose a Dossier backup"). Replace the "Restore into" field with the full path of tmp/test-vaults/restore-preview (the suggested one holds the Windows user name). Capture the card with vault name, counts, date, path and the "Restore into" field. Do NOT click Restore. Click Back after. Light, 1280x800. If the native dialog cannot be driven, skip this shot. -->

Click **Back** to leave without restoring.

### When a restore is refused

Nothing is left behind when a restore fails. The red message says why:

| Message | What to do |
| --- | --- |
| *invalid input: this is not a Dossier backup file* | You picked another kind of file. Pick the `.dossier` file. |
| *the vault file is damaged: this Dossier backup file is incomplete or damaged (it may not have finished copying). Use another copy of the backup.* | The copy is cut short. Copy it again from the original place. |
| *the vault file is damaged: blobs/… is damaged in the backup* | One file inside the backup changed. Use another copy. |
| *invalid input: … is not empty; choose an empty folder* | Pick or type a folder that does not exist yet, or an empty one. |
| *invalid input: a vault already exists in …* | That folder holds a vault already. Pick another folder. |
| *invalid input: backup format N is newer than this app* | Update Dossier on this PC, then restore again. |

## Other ways to keep a copy

- **The vault folder itself** can go in your normal backups (File History, Time Machine, a USB drive). It is useless
  without your passphrase or recovery key.
- **A synced folder** (OneDrive, Dropbox) keeps an off-site encrypted copy. Use the vault on one PC at a time. See
  [chapter 2](02-lock-unlock-and-recovery.md#a-vault-open-on-another-pc).

Note: After you replace the data key (Settings), old backups still open with the old passphrase and the old recovery
key. Make a new backup and delete the old ones.

Note: Dossier does not sync two PCs. There is no phone app yet.
