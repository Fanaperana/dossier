# 4. The Inbox

The Inbox holds every file a sweep found. Nothing goes into the vault until you say yes. One key per file:
`A` adds it, `I` ignores it.

Click **Inbox** in the sidebar. A blue number next to it shows how many files wait for you.

![The Inbox, To review tab, with the preview of a passport open](img/inbox-review.png)
<!-- shot: [Shots] Shots vault after the sweep of tmp/fixtures has finished (the card says Up to date). Inbox, To review tab. Click the passport row (IMG_20240311_101532 / "Passport … Jane Marie Sample") so the preview panel shows its facts and the picture. Light, 1280x800. -->

## The tabs

| Tab | What it holds |
| --- | --- |
| **To review** | Files that look like documents. Add them to the vault or ignore them. |
| **Skipped** | Photos and screenshots that are not documents. Add one by hand if the AI was wrong. |
| **Duplicates** | Exact copies of a file that is already in the vault or in the Inbox. |
| **Ignored** | Files you said no to. They are not shown again unless they change. |
| **Added** | Files already copied into the vault. |
| **Errors** | Files that could not be read (locked, damaged or password protected). |

The grey number after a tab name is how many files it holds. The line under the tabs repeats the hint of the tab.

## The columns

- **Document**: a small picture and the name the AI gave the file (or the file name).
- **Looks like**: the document type.
- **Country**: a two-letter code, for example `US` or `TH`.
- **Expires**: the expiry date, if any.
- **Sure**: how sure the guess is. Green at 85% or more, amber from 50%, red below. Point at it to see whether the
  local AI made the guess (*How sure the local AI is*) or keywords only (*From keywords only (AI was off or failed)*).
- **Found in**: the folder. Point at it to see the full path.
- **Why** (Skipped, Duplicates and Errors tabs only): the reason, for example *no text found*,
  *the AI says this is not a document*, *already in the vault*, *same file as …*, or *this PDF is damaged or not a
  real PDF*.

## Review one file at a time

1. Click a row. A preview opens on the right: the title, a short summary, **Type**, **Country**, **Holder**,
   **Number**, **Dates**, **Tags**, **File** (folder, size, when it was found), and the file itself.
2. Check the values. *You can correct every value after you add it.*
3. Press `A` or click **Add to vault**. A message says *Added to the vault: 1 file.* The preview moves to the next file.
4. Or press `I` or click **Ignore**. The file moves to **Ignored** and the preview moves on.

Other keys while the list is open:

- `J` or `↓`: next file. `K` or `↑`: previous file.
- `X`: tick or untick the file in the preview.
- `Esc`: close the preview.

Quick presses of `A` all count: three presses add three files.

## Review many files at once

1. Tick the boxes at the left of the rows, or the box in the header to tick all. The header shows **N selected**.
2. Click **Add to vault** or **Ignore**.

**Add sure ones (N)** (on **To review**) adds every file the AI is at least 85% sure about, in one click.
It does not show when no file is that sure. With the AI off, keyword guesses can also reach 85%: check them first.

## Other tabs

- **Skipped**: click a file, then **Add to vault** (or press `A`) if it is a document after all.
- **Ignored**: tick files and click **Move back to review**, or **Add to vault**.
  A file you deleted from the vault shows here with the note *you deleted this from the vault*.
- **Duplicates**: the note says which file it copies. You can still add it.
- **Added**: what you already added. No buttons here.

## Password-protected PDFs

A PDF that opens only with a password goes to **Errors** with the reason *this PDF is protected with a password* and
an **Enter password…** button.

![The Open a protected PDF dialog from the Errors tab](img/inbox-pdf-password.png)
<!-- shot: [Shots] In the Shots vault, add the source tmp/edge/n-src and sweep. Inbox → Errors tab: the row locked-statement.pdf shows "Enter password…". Click it so the dialog "Open a protected PDF" shows with an empty password field. Light, 1280x800. -->

1. Click **Enter password…**. The dialog **Open a protected PDF** opens.
2. Type the password of the PDF and click **Open**.
3. A message says *Reading the PDF. It moves to To review when it is read.*

The password is used only to read the file now. It is not saved, and the vault keeps the original, still protected,
file. A wrong password shows *wrong password for this PDF* in red.

## When Add does not work

- *invalid input: the file changed since it was read; it is queued again*: the file on disk changed after Dossier
  read it. Dossier reads it again. Wait a moment, then add it.
- *not found: the file … was moved or deleted*: the original is gone. Put it back, or remove the row by ignoring it.

## Empty Inbox

When there is nothing to review, the list says **Nothing to review** and *Add a folder under Sources, or add files
by hand.* While files are still being read, it says **Reading files…** and the header shows a pill such as
**3 files to read**.

![The Inbox when everything is reviewed](img/inbox-empty.png)
<!-- shot: [Personal] Personal vault, Inbox, To review tab with nothing pending: "Nothing to review". No preview open. Light, 1280x800. -->

## After you add a file

The file is copied into the vault, encrypted. Your original stays where it was. The new document appears in
**All documents** with the facts from the Inbox. A purple dot next to its name means the AI has not finished with it
yet.
