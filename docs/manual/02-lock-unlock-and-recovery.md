# 2. Lock, unlock and recovery

A locked vault shows nothing and serves nothing, not even to AI agents (see [chapter 11](11-delegation-and-mcp.md)).
Only the vault name and folder are visible on the lock screen.

## Lock the vault

Use any of these:

- Click **Lock** at the bottom of the sidebar.
- Click the vault name at the top of the sidebar, then **Lock now**.
- Press `Ctrl K` (`⌘K` on a Mac), type `lock`, and choose **Lock the vault**.
- Do nothing: the vault locks itself after 15 idle minutes. You can change this in **Settings → Security → Lock after**.

You see the lock screen.

![The vault menu at the top of the sidebar, with Lock now and Switch or create vault](img/vault-menu.png)
<!-- shot: [Personal] Unlocked Personal vault, Home. Click the vault name "Personal" at the top left of the sidebar so its menu opens (document count, Lock now, Switch or create vault…). Light, 1280x800. -->

**Switch or create vault…** in the same menu locks the vault and shows the list of your vaults, even if you have only
one, with **Open a vault…**, **New vault** and **Restore a backup…** under it. Pick a vault and type its passphrase, or
choose one of those buttons.

### Unsaved changes

If a screen has changes that are not saved yet (for example the PDF editor), Lock first asks
**You have unsaved changes** with **Cancel**, **Discard** and **Save**. Pages save by themselves, so they ask only
if saving failed. See [chapter 9](09-pdf-editor.md#leaving-with-unsaved-changes).

If the vault is about to lock itself while a screen has unsaved changes (the PDF editor, a page still saving), a box
at the bottom right says about 30 to 50 seconds before: *Dossier will lock in N s. You have unsaved changes; if you do
nothing, they are saved as a version first.*

- **Keep working** (or any click or key press) counts as activity, so the vault does not lock yet.
- **Save now** saves at once. The vault still locks on time if you then leave the PC.
- If you do nothing, Dossier saves a version a few seconds before the lock. The lock is never delayed.

### What keeps the vault open

Clicks, key presses and scrolling in the Dossier window count as activity. Work that Dossier does by itself (a sweep,
the AI reading files) does not keep the vault open.

## Unlock

![The lock screen with the Personal and Family vaults](img/lock-screen.png)
<!-- shot: [Lock] Lock screen with at least the Personal and Family vaults listed (lock first if needed). Click Personal so it has the blue border and tick. Passphrase field empty. Light, 1280x800. -->

1. If you have more than one vault, click the one you want. It gets a blue border and a tick.
2. Type your passphrase.
3. Press `Enter` or click **Unlock**. You see Home.

Each vault row shows the vault name, the end of its folder path and when it was last opened. Two vaults with the
same name get a grey badge with the folder that tells them apart, for example **in Documents**, and the one opened
last says **last opened**.

If the passphrase is wrong, you see **wrong passphrase or recovery key** in red, the field is cleared, and the vault
stays locked.

![The lock screen in dark mode with the wrong-passphrase message](img/lock-screen-wrong-dark.png)
<!-- shot: [Lock] Switch to the dark theme first: run `localStorage.setItem('dossier-theme','dark'); location.reload()` in the webview (or unlock any vault, Ctrl K → Dark theme, lock again); switch back to light the same way after. Lock screen, Personal chosen, type `wrong words here` and click Unlock so "wrong passphrase or recovery key" shows in red. Dark, 1280x800. -->

### Open a vault Dossier does not list

A vault folder (it holds a file named `vault.json`) can come from a USB drive or a synced folder.

1. On the lock screen, click **Open a vault…**.
2. Pick the vault folder. The vault appears in the list.

If the folder holds no vault, you see **not found: no vault at …**.

## Forgot your passphrase? Use the recovery key

![The lock screen in recovery-key mode](img/unlock-recovery.png)
<!-- shot: [Lock] Lock screen, Personal chosen. Click "Forgot it? Use the recovery key" so the field label is "Recovery key" with the XXXX-XXXX… placeholder. Field empty. Light, 1280x800. -->

1. On the lock screen, click **Forgot it? Use the recovery key**. The field label changes to **Recovery key**.
2. Type the recovery key. Upper or lower case, dashes or spaces: all work. The letters O, I and L count as 0, 1 and 1.
3. Click **Unlock**. You see **Set a new passphrase**.

![Set a new passphrase, shown after a recovery-key unlock](img/new-passphrase.png)
<!-- shot: [Lock] Lock screen, Personal chosen, "Forgot it? Use the recovery key", type the Personal recovery key from tmp/test-vaults/keys.txt, Unlock. Capture "Set a new passphrase" with both fields empty. Then click **Not now** (do NOT set a new passphrase). Light, 1280x800. -->

4. Type a new passphrase in **New passphrase** and again in **New passphrase again**.
5. Click **Set passphrase**. A message says **New passphrase set. Your recovery key still works.** You see Home.

If you click **Not now**, the vault opens and your old passphrase stays as it was.

To go back to the passphrase field, click **Use the passphrase**.

Note: The recovery key keeps working after you set a new passphrase. If you think someone else has seen it, get a
new one: replace the data key in **Settings** ([chapter 13](13-settings.md#replace-the-data-key)).

## A vault open on another PC

Dossier does not sync between computers. If you keep the vault in a synced folder (OneDrive, Dropbox) and open it
on two PCs at once, the sync app can copy one PC's half-written index over the other's and damage it.

While a vault is unlocked, Dossier leaves a small marker in its folder and renews it every minute. If you try to
unlock a vault whose marker is fresh from another PC, you see:

*This vault is open on another PC (last seen 2 min ago). Lock it there first, or choose Open anyway.*

![The warning for a vault that is open on another PC, with Open anyway](img/unlock-in-use.png)
<!-- shot: [Lock] Lock any vault. Write the file tmp/test-vaults/family/in-use.json with {"machine":"000000000000000000000000","pid":1,"heartbeat":<current unix seconds minus 120>}. On the lock screen choose Family, type `green field tall door`, click Unlock. Capture the red message, the grey box and the "Open anyway" button. Then delete in-use.json. Light, 1280x800. -->

1. Best: go to the other PC and lock the vault there. Then click **Unlock** again.
2. If the other PC is off or you are sure it is not using the vault, click **Open anyway**.

Your passphrase stays in the field, so you do not need to type it again.
A marker older than 3 minutes (a PC that crashed or went to sleep) is ignored.

### Warnings after unlock

After an unlock, Dossier can show a red message at the bottom right. Read it before you go on:

- *Your sync app made conflict copies of the index (index (1).db). The vault was open on two PCs at once. Dossier uses
  index.db; keep the copies until you have checked that nothing is missing, then delete them.*
- *This vault was restored from a backup made by an older Dossier, which has no tamper check. If you did not make that
  backup yourself, restore from a newer one.*

Red messages stay until you close them with the **x**.

If a restored vault does not open at all and says *the vault file is damaged: this vault was restored from a backup
that was changed after it was made…*, the backup file was altered after it was made. Do not use that vault. Restore
again from another copy of the backup ([chapter 12](12-backup-restore-and-new-pc.md)).

## Change the passphrase

Go to **Settings → Security**. See [chapter 13](13-settings.md#change-the-passphrase).
