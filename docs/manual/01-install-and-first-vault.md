# 1. Install and create your first vault

## What you need

- **A computer with Windows 10 or 11.** Windows reads the text in photos and scans with its built-in OCR.
  Support for macOS and Linux is being added. There, Dossier reads text with Tesseract instead of the Windows OCR.
- **About 12 GB of free disk space** for the local AI models, if you want the AI (recommended).
  A graphics card with 8 GB of memory or more makes the AI fast. Without one it works, but slowly.
- **Ollama** (optional, free) to run the AI on your PC. Without it, Dossier sorts files by keywords only.
- **HEIC photos** (from iPhones): on Windows, install the free *HEIF Image Extensions* from the Microsoft Store.
  On Linux, the system needs `libheif`. On macOS nothing extra is needed.

Dossier has no account and no cloud. It does not need the internet, except to download Ollama and its models once.

## Install Dossier

1. Run the Dossier setup file you were given (on Windows it ends in `-setup.exe`).
2. Follow the installer. It puts **Dossier** in the Start menu.
3. Start **Dossier**. You see the first screen (see below).

Note: To build Dossier yourself from the source code, follow the README in the main folder of the project.

## Set up the local AI (optional, 15 minutes)

You can do this now or later. Chapter 13 has the details.

1. Download Ollama from [ollama.com](https://ollama.com) and install it.
2. Open a terminal (on Windows: **PowerShell**) and run these three commands, one at a time:

   ```
   ollama pull qwen3-vl:8b-instruct
   ollama pull qwen3:8b
   ollama pull nomic-embed-text
   ```

   Each one downloads a model. The first is the largest.
3. Later, in Dossier, open **Settings**. The **Local AI** card says **Ollama is running with N models.** and each
   model shows a green **installed**.

## Create your first vault

The first time you start Dossier, you see **Create a vault**.

![The Create a vault screen with the name Personal and a strong passphrase](img/create-vault.png)
<!-- shot: [Lock] Lock screen of the test app. Click **New vault** (it opens "Create a vault"). Keep the name Personal. Replace the Folder with the full path of tmp/test-vaults/preview (the suggested one holds the Windows user name). Type `orange river quiet lamp` in Passphrase so the meter shows 4 green bars and "Strong". Leave "Passphrase again" empty. Do not click Create. Light theme, 1280x800. -->

1. In **Name**, keep **Personal** or type another name, for example **Family**.
   One vault per area of life works well.
2. **Folder** shows where the encrypted files will go, for example `C:\Users\…\Documents\Dossier\Personal`.
   To choose another place, click the folder button next to it and pick a folder. Dossier adds the vault name to it.
3. In **Passphrase**, type 8 characters or more. A bar shows how strong it is: **Weak** (red), **Fair** (amber),
   **Good** or **Strong** (green). Four or more random words are strong and easy to type.
4. In **Passphrase again**, type it again.
5. Click **Create encrypted vault**. After a moment you see **Your recovery key**.

The button stays grey until the name and folder are filled in, the passphrase has 8 characters or more, and the
second field is filled in.

If the two passphrases differ, you see **The passphrases are not the same.** and nothing is created.

Note: A synced folder (OneDrive, Dropbox) works as an off-site copy, because everything in it is encrypted.
Use the vault on one PC at a time. See [chapter 2](02-lock-unlock-and-recovery.md#a-vault-open-on-another-pc).

## Save your recovery key

![The recovery key screen with Copy, Print and the confirmation box](img/recovery-key.png)
<!-- shot: [Shots] Lock screen → New vault. Name: Shots. Folder: tmp/test-vaults/shots (full path). Passphrase `shots vault test pass` in both fields. Click Create encrypted vault. Capture the "Your recovery key" screen with the box NOT ticked (Open my vault is grey). Write the key into tmp/test-vaults/keys.txt as "Shots: <key>" for later shots. Light, 1280x800. -->

The recovery key looks like `AB12-CD34-EF56-GH78-JK90-MN12-PQ34-RS56` (eight groups of four letters and digits). It is shown **only now**.

1. Write the key on paper, or click **Print** to print it.
2. Keep the paper somewhere safe, away from the PC.
3. Tick **I wrote it down or printed it. I understand it is shown only now.** The **Open my vault** button turns blue.
4. Click **Open my vault**. You see Home.

If you click **Copy**, the button says **Copied** and a note appears under it:
*Copied. Windows may keep it in clipboard history (Win+V) and, if clipboard sync is on, in the cloud. Dossier clears
the clipboard in 60 s if it still holds it; paste it now.* On a Mac the middle sentence says *macOS may pass what you
copy to your other Apple devices (Universal Clipboard), and a clipboard manager may keep it.*; on Linux *A clipboard
manager, if you use one, may keep what you copy.*

Warning: Paper is the safest place for the recovery key. Clipboard history and cloud clipboard can keep a copy.
**Print** sends the key to your printer, and the system can keep a copy in the print queue until the page prints.

Warning: Without your passphrase or your recovery key, nobody can open the vault. Not even you, and not the
makers of Dossier.

## Home on an empty vault

![Home of an empty vault with the three Get started steps](img/home-empty.png)
<!-- shot: [Empty] Unlock the Empty vault (passphrase `empty vault test pass`). Home screen with "Get started" steps 1 to 3. Light, 1280x800. -->

A new vault shows **Get started** with three steps:

1. **Choose where to look**: the **Sources** button opens the list of folders to sweep ([chapter 3](03-sources-and-sweeping.md)).
2. **Let the local AI read them**: this happens by itself after a sweep.
3. **Review the Inbox**: the **Inbox** button opens the files waiting for you ([chapter 4](04-inbox.md)).

A green tick replaces the number when a step is done. Under the steps, **add files by hand** opens a file picker.

## Home with documents

Once the vault holds documents, Home shows what needs you. Click **Home** in the sidebar to come back here.

![Home of a vault with documents](img/home.png)
<!-- shot: [Personal] Personal vault, Home (after unlock). Search box, the four counters, Needs attention, Packs and Recently added visible. If the amber backup reminder shows, keep it. Light, 1280x800. -->

![Home in dark mode](img/home-dark.png)
<!-- shot: [Personal] Same as home.png in dark theme (moon button at the bottom of the sidebar). Dark, 1280x800. -->

- **The search box**: type and press `Enter` ([chapter 6](06-search-and-ask.md)).
- **Four counters**: **Documents**, **Waiting in the Inbox**, **Expire within 90 days** and **Expired**. Click one to
  see that list.
- **Needs attention**: documents that expired or expire within 90 days, soonest first, with the date and the time
  left. If none: *Nothing expires in the next 90 days.*
- **Packs**: up to six packs with a bar per required line and how many are ready ([chapter 8](08-packs.md)).
- **Recently added**: the last eight documents as cards. Rest the mouse on one for a hover card; click to open it.
- **A backup reminder** (amber) when you have no backup or the last one is more than a month old
  ([chapter 12](12-backup-restore-and-new-pc.md)).

## The sidebar

- At the top, the vault name and folder. Click it for **Lock now** and **Switch or create vault…**.
- **Search** (`Ctrl K`), **Home**, **Ask Dossier**, **All documents**, **Inbox** (with the number waiting), **Pages**,
  **Packs**, **Sources**, **Delegation**, **Activity**, **Settings**.
- **Pages**: your starred and latest pages, and **New page**.
- **Status**, **Types**, **Countries**, **Tags**: filters with counts. Click a section name to fold it.
- At the bottom: what Dossier is doing (during a sweep), **Add files**, the light / dark button, and **Lock**.

## More than one vault

You can keep several vaults, each with its own passphrase.

1. Lock the vault: click **Lock** at the bottom of the sidebar. You see the lock screen.
2. Click **New vault**. You see **Create a vault**, with a back arrow to return.
3. Fill it in as above.

The lock screen lists every vault. See [chapter 2](02-lock-unlock-and-recovery.md).

## Moving from another PC?

If you already have a Dossier backup from another computer, do not create a new vault.
On **Create a vault**, click **Moving from another PC?** (top right). See [chapter 12](12-backup-restore-and-new-pc.md).
