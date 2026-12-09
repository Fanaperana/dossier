# 15. Troubleshooting

This chapter lists the messages Dossier can show, where you see them, and what to do. Messages are shown as they
appear in the app. `…` stands for a name, a path or a number.

Green messages at the bottom right close by themselves. Red ones stay until you click their **x**.

Many messages start with a short word that says what kind of problem it is:

| Start of the message | Kind of problem |
| --- | --- |
| *invalid input:* | Something you typed or chose cannot be used. |
| *not found:* | A file, document, page or vault is not there (any more). |
| *access denied:* | Dossier refuses on purpose (a system folder, a bad token). |
| *the vault file is damaged:* | A file of the vault or of a backup failed its check. |
| *local AI is not available:* | Ollama cannot be reached or gave a bad answer. |
| *cannot read this file:* | Dossier could not read the text or the picture of a file. |

## Lock screen and passphrase

| Message | What to do |
| --- | --- |
| *wrong passphrase or recovery key* | Type it again. Check `Caps Lock`. Or use **Forgot it? Use the recovery key**. |
| *The passphrases are not the same.* / *The new passphrases are not the same.* | Type the same passphrase in both fields. |
| *invalid input: the passphrase must have 8 or more characters* | Use a longer passphrase. |
| *invalid input: the vault needs a name* | Type a name for the vault. |
| *invalid input: a vault already exists in …* | Choose another folder for the new vault. |
| *not found: no vault at …* | The folder you opened has no `vault.json`. Pick the vault folder itself. |
| *This vault is open on another PC (last seen … min ago). Lock it there first, or choose Open anyway.* | Lock it on the other PC, or click **Open anyway** if you are sure it is not in use. See [chapter 2](02-lock-unlock-and-recovery.md#a-vault-open-on-another-pc). |
| *Your sync app made conflict copies of the index (…). The vault was open on two PCs at once. …* | Check that your recent documents and pages are there. Then delete the files the message names from the vault folder. |
| *This vault was restored from a backup made by an older Dossier, which has no tamper check. …* | If you made that backup yourself, go on. If not, restore from a newer backup. |
| *the vault file is damaged: this vault was restored from a backup that was changed after it was made …* | Do not use this vault. Restore again from another copy of the backup. |
| *the vault file is damaged: vault format … is newer than this app* | The vault was made by a newer Dossier. Update Dossier. |
| *the vault is locked* | The vault locked (by you or by auto-lock) while something was running. Unlock and try again. |

## Sources and sweeping

| Message | What to do |
| --- | --- |
| *invalid input: the vault folder cannot be a source* | Pick a folder that is not the vault folder. |
| *access denied: … is a system folder; choose a folder of your own* | Pick a folder outside Windows, Program Files and ProgramData. |
| *invalid input: … is not a folder* | The path is not a folder. Pick a folder. |
| Red **Not found** pill on a source | The folder or drive is gone. Plug the drive in, or remove the source. |
| *Local AI is off or not reachable: files are sorted by keywords only.* | Turn the AI on and start Ollama ([chapter 13](13-settings.md#local-ai)). |
| *local AI is not available: no answer from Ollama at …* | Ollama is not running, or the address is wrong. Start Ollama, then **Settings → Check again**. |
| *local AI is not available: Something answers at …, but it is not Ollama. Check the address.* | Another program uses that port. Fix the address in Settings. |
| *local AI is not available: Ollama at … answered with a redirect, which is not followed. Check the address.* | Fix the address in Settings. |
| *local AI is not available: the model reply is not valid: …* / *the model reply has no JSON* | The model gave a bad answer for one file. Use **Re-run AI** on that document later, or check the model names in Settings. |

## Inbox

Reasons in the **Why** column:

| Reason | Meaning and what to do |
| --- | --- |
| *no text found* | A photo with almost no text. If it is a document, click it and **Add to vault**. |
| *the AI says this is not a document* / *no document words found* | Same: add it by hand if the AI was wrong. |
| *already in the vault* | The same file is in the vault. Nothing to do. |
| *same file as …* | Another copy of the file is in the Inbox. Review that one. |
| *you deleted this from the vault* | You deleted its document earlier. **Add to vault** if you want it back. |
| *this PDF is protected with a password* | Click **Enter password…** ([chapter 4](04-inbox.md#password-protected-pdfs)). |
| *wrong password for this PDF* | Type the PDF's password again. |
| *this PDF is damaged or not a real PDF* | The file is broken. Get a new copy of it. |
| *this image is damaged or in a format Windows cannot read* | The photo is broken, or it is HEIC without the HEIF extension. Install *HEIF Image Extensions* from the Microsoft Store. |
| *cannot read this file: image is larger than the OCR limit of … px* | The picture is very large. Make a smaller copy and add that. |
| *cannot read this file: .… files are not supported* | Dossier cannot read this type of file. |
| *cannot read this file: not a valid … file: …* | The file is damaged or has the wrong extension. |
| *cannot read this file: image reading needs Windows in this version* | Photos can be read only on Windows in this version. |

Messages when you add files:

| Message | What to do |
| --- | --- |
| *invalid input: the file changed since it was read; it is queued again* | Wait until it is read again, then add it. |
| *not found: the file … was moved or deleted* | Put the file back, or ignore the row. |
| *invalid input: the file is empty or larger than 80 MB* | Dossier does not take empty files or files over 80 MB. Split or compress large PDFs first. |
| *invalid input: … is not a supported file type* | Use PDF, a photo, DOCX, XLSX, ODT or TXT. |

## Documents

| Message | What to do |
| --- | --- |
| *invalid input: … is not a country (use a code such as US or a name such as Thailand)* | Type a two-letter code or a country name. The old value stays. |
| *invalid input: … is not a date (use YYYY-MM-DD)* | Use the date picker, or type the date as 2027-08-15. |
| *invalid input: the title cannot be empty* | Type a title. |
| *invalid input: the tag name cannot be empty* | Type letters or digits, not only `#`. |
| *invalid input: there is nothing to export* | Tick at least one document. |
| *invalid input: no document could be added to the PDF (…)* | None of the chosen files can go into one PDF (for example all are password protected). Use **Zip**. |
| *Skipped: …* (after an export) | The files named were left out, with the reason. Use **Zip** for them. |
| *The vault is locked.* (in a preview) | Unlock and open the document again. |
| *The file could not be read.* (in a preview) | Close the preview and open it again. If it stays, the stored file may be damaged; restore it from a backup. |
| *This image cannot be shown. The file may be damaged.* | Use **Save a copy** to check the file, or add a new copy. |
| *No preview for .… files.* | The file type has no preview. The **Text** tab shows what was read. |
| *This Word file has no text.* | The Word file is empty or holds only pictures. |
| *not found: document …* | The document was deleted. Go back to **All documents**. |

## Pages

| Message | What to do |
| --- | --- |
| **Not saved** (red, in the header) | The last save failed. Press `Ctrl S` to try again. Dossier asks before you leave. |
| **This page could not be opened** | The page was deleted, or the vault locked. Go back to **Pages**. |
| *invalid input: the page needs a title* | Type a title. |
| *Local AI is off. Turn it on in Settings.* | Turn on **Use local AI** in Settings. |
| *The AI gave an empty answer.* | Try again, or ask in other words. |
| *This document is not in the vault any more.* / *This page was deleted.* (on a chip's card) | The linked item was deleted. Remove the chip. |

## Ask Dossier

| Message | What to do |
| --- | --- |
| *Local AI is off. Turn it on in Settings.* | Turn on **Use local AI** in Settings. |
| *local AI is not available: …* | Start Ollama. Check **Settings → Local AI**. |
| *I could not finish in a few steps. Try a more specific question.* | Ask about one thing at a time. |
| **Check this in the document:** *… is not in the documents I read.* | The answer may be wrong. Open the document and read the value there. |

## Packs

| Message | What to do |
| --- | --- |
| *invalid input: the pack needs a name* | Type a name. |
| **Needs a date** | Fill in **Issued** on the chosen document ([chapter 8](08-packs.md#states)). |
| *No matching document in the vault* | Add a document of an accepted type, or edit the line. |

## PDF editor

| Message | What to do |
| --- | --- |
| *.… files cannot be edited here. Open a PDF or an image.* | Only PDFs and photos open in the editor. |
| *The AI found nothing to fill from those documents.* | Choose other documents, or fill the form by hand. |
| *local AI is not available: the form answer is not valid: …* | Try **Fill from my vault** again. |
| *invalid input: the same file is already in the vault as "…"* | The result is the same as another document. Nothing to save. |
| *Restore this version? Your unsaved changes are lost.* | Click **OK** to restore, or **Cancel** and save first. |

## Clipboard

| Message | What to do |
| --- | --- |
| *The clipboard is empty or could not be read. Press Ctrl V in the window instead.* | Copy again, click an empty spot in Dossier and press `Ctrl V`. |

## Delegation and MCP

| Message | What to do |
| --- | --- |
| *invalid input: the token needs a name* | Type who the token is for. |
| *invalid input: "…" is not a tag* / *"…" is not a document type* | Remove that tag or type from the scope. |
| **The MCP server could not start** — *cannot listen on port …* | Another program uses the port. Choose another port in **Settings → MCP server**. |
| The agent gets *missing, invalid, expired or revoked token, or the vault is locked* | Unlock the vault. Check the token is not revoked or expired. Make a new token if needed. |
| The agent gets *no document with id …* | That document is outside the token's scope, or does not exist. |
| The agent gets *the file is larger than 15 MB* | Agents can fetch files up to 15 MB. |
| *only local clients may connect* | Agents must run on this PC. |

## Settings

| Message | What to do |
| --- | --- |
| *invalid input: the AI address must be on this PC (http://127.0.0.1 or http://localhost)* | Use `http://127.0.0.1:11434` unless you changed Ollama's port. |
| Amber **missing** next to a model | Run the `ollama pull …` command shown next to it. |
| *Local AI is not running. Start Ollama, or turn local AI off.* | Start Ollama, then click **Check again**. |
| *The port must be a whole number from 1024 to 65535.* | Type a port in that range. |
| *No OCR language is installed.* | Add a language in Windows Settings → Time & language → Language. |
| *Could not check: …* under **About → Updates** | No internet, or the project's page did not answer. Try again later; Dossier also tries again tomorrow. |
| A red message after **Download** in the update bar (for example about a signature) | The file was not the one the Dossier project signed, or the download broke. Nothing was installed. Try again later; if it keeps happening, download the installer from the Releases page. |
| *This build cannot update itself.* | This copy was built without the update key. Install new versions from the Releases page. |
| *The licence list is not in this build.* | A development build: run `node scripts/licenses.mjs` and build again. |

## Opening a vault

| Message | What to do |
| --- | --- |
| *This vault was made by a newer version of Dossier (… format …; this app reads up to …). Update Dossier to open it. The vault was not changed.* | Install the newest Dossier (Settings → About → **Check for updates**, or the Releases page), then unlock again. Nothing in the vault was changed. |

## Reporting a problem

Settings → **About** → **Copy diagnostics**, then paste the text into your message. It holds versions, counts and
recent error messages with paths, names and numbers removed. Read it before you send it.

## Backup and restore

See the table in [chapter 12](12-backup-restore-and-new-pc.md#when-a-restore-is-refused).

| Message | What to do |
| --- | --- |
| *access denied: … is a system folder; choose a folder of your own* | Save the backup somewhere else, for example Documents or a USB drive. |

## A screen shows "This screen hit an error"

One screen failed, the rest of Dossier still works. The grey box shows the technical message.

1. Click **Go home**.
2. Try again. If it happens again, note the message and what you clicked.

## Other problems

**The AI is very slow.** One file takes a few seconds on a graphics card with 8 GB or more, and much longer without one.
Use the `-instruct` vision model (see [chapter 13](13-settings.md#local-ai)). Click **Pause** while you need the PC.

**The AI got a value wrong.** Click the value in the document panel and type the right one. Your value stays, even after
**Re-run AI**.

**I cannot find a document I added.** Check the filter chip under the header and click **Clear**. Search by a number or
the holder's name. Check the Inbox: files from a sweep are in the vault only after you add them.

**The vault locks too often.** Change **Settings → Security → Lock after**.

**I forgot my passphrase and lost the recovery key.** The vault cannot be opened. Nobody can reset it. If you have a
backup made with another passphrase you remember, restore that.
