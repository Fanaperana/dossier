# 3. Sources and sweeping

A **source** is a folder or a whole drive. A **sweep** looks through your sources, reads each likely document and
puts it in the Inbox for you to review. Your files are never moved, renamed or changed. A copy goes into the
vault only when you add it.

## Open Sources

Click **Sources** in the sidebar. The page has three parts: the status card, **Your sources** and
**Suggested places**.

![The Sources page with two sources](img/sources.png)

## Add a source

**From the suggestions:**

1. Under **Suggested places**, click a place: **Documents**, **Downloads**, **Desktop**, **Pictures**, a cloud folder
   (for example OneDrive), or a whole drive such as **Drive D:**.
2. A message says *Added … Press "Sweep now" to look for documents.* The place moves to **Your sources**.

**Any folder:**

1. Click **Add folder…** at the top right.
2. Pick a folder and confirm. It appears under **Your sources**.

Or drag one or more folders from Explorer (or Finder) onto the Sources page. A box says **Drop a folder to sweep it,
subfolders included**. Let go: each folder appears under **Your sources**, the sweep starts at once, and a message says
*1 folder added as a source. Sweeping now, subfolders included.* Files dropped there with the folders are added by hand.

Dossier refuses some places:

- The vault folder itself: *invalid input: the vault folder cannot be a source*. A parent folder is fine; the sweep
  skips the vault inside it.
- System folders (Windows, Program Files, ProgramData): *access denied: … is a system folder; choose a folder of your own*.

## Sweep

1. Click **Sweep now**. A message says *Sweeping. New files show up in the Inbox as they are read.*
2. Watch the status card. It goes through these steps:
   - **Looking for files… N files seen**
   - **Reading text (OCR)**, with the file name
   - **The local AI is reading**, with the file name
   - **Indexing for search**
   - **Up to date**, with *N to review · N added · N skipped as not documents*
3. When files wait for you, a red **Review N** button appears. Click it to open the Inbox.

![A sweep in progress: the local AI is reading a file](img/sources-sweeping.png)

**Sweep now** is grey when you have no sources, or while a sweep is already looking for files.

### Pause and resume

The AI reads one file at a time, which can take several seconds per file.

- Click **Pause** on the status card to stop after the current file. The card says **Paused**.
- Click **Resume** to go on.

The Inbox has the same buttons: **Pause** and **Resume reading**.

### The status in the sidebar

While Dossier works, a small card at the bottom of the sidebar shows what it does: **Looking for files**,
**Reading**, **AI is reading**, **Indexing for search** or **Paused**, with the file name and how many files wait.
Click it to open the Inbox.

### Is the local AI on?

The bottom line of the status card says one of:

- *Local AI is ready: files are named and sorted automatically.*
- *Local AI is off or not reachable: files are sorted by keywords only.* Click **Set up AI** to open Settings
  ([chapter 13](13-settings.md#local-ai)).

If the last file had an AI problem, an amber line under it shows the message (for example
*local AI is not available: no answer from Ollama at http://127.0.0.1:11434: …*).

## What a sweep looks at

- Photos (JPG, PNG, HEIC, TIFF, WebP), PDFs and Office files (DOCX, XLSX).
- It skips system, program, app-data, code, game and cache folders, and hidden folders.
- It skips photos under 25 KB (icons), other files under 1 KB, and files over 80 MB.
- Photos with almost no text are skipped without asking the AI. You find them under **Skipped** in the Inbox.
- A second sweep reads only new or changed files.
- Two copies of the same file give one document; the other copy is listed under **Duplicates**.

### How Dossier reads a file

1. The text layer of a PDF, if it has one.
2. OCR for photos and scans. On Windows this is the built-in Windows OCR. On macOS and Linux it is Tesseract.
3. The local vision model, for scripts the OCR misses (Thai, for example).
4. The local AI then names the file and fills in type, country, holder, number, dates and tags.

Thai Buddhist-era dates (for example 2570) become Gregorian dates (2027).

### The AI only keeps what it read

The AI sometimes guesses a value that is not in the file (for example an expiry date from "renew every March").
Dossier checks every date, number and country against the text it read. A value the text does not show is
dropped, and the file's confidence goes down to 50%, so you review it instead of it being filed by itself.

## Remove a source

1. Under **Your sources**, click the bin icon at the end of the row. Its tooltip says
   *Stop sweeping this place. Documents already added stay.*
2. The row disappears. Documents you already added stay in the vault.

A source that no longer exists (a removed USB drive, a renamed folder) shows a red **Not found** pill.
The sweep skips it.

## Files you deleted are not offered again

When you delete a document from the vault, the next sweep does not offer the same file again. It goes to the
Inbox tab **Ignored** with the note *you deleted this from the vault*. To add it again, use **Add files** (below)
or **Add to vault** on the **Ignored** tab.

## Add files by hand

You do not need a source to add a file. Files you add by hand go straight into the vault. Dossier reads them
and fills in their facts in the background.

- Click **Add files** at the bottom of the sidebar, or **Add files** at the top of **All documents**, or press `Ctrl K`
  and choose **Add files…**. Pick one or more files (PDF, JPG, PNG, HEIC, TIFF, WebP, BMP, DOCX, XLSX, ODT, TXT).
- Drag files from Explorer (or Finder) onto the Dossier window. A box says **Drop to add to the vault (encrypted)**.
  Let go. A message says *N files added. They appear in the vault as soon as they are read.* and the Inbox opens.
  A dropped folder is read once, subfolders included, with the sweep's rules (supported types, size limits, no system
  or hidden folders); its files go to the Inbox like a sweep's. To keep sweeping a folder, drop it on the Sources page.
- Paste files or screenshots: see [chapter 10](10-clipboard-and-drop.md).

## Let Dossier file by itself (Autopilot)

In **Settings → Autopilot** you can let Dossier watch your sources live and file documents the AI is sure about
without the Inbox. See [chapter 13](13-settings.md#autopilot).
