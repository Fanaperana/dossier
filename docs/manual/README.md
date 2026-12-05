# Dossier user manual

Dossier keeps your personal documents in an encrypted vault on your own computer.
It finds them on your drives, reads them with a local AI, and fills in the type, holder, number and dates.
Then you find any document in seconds and hand over a ready set of files when a form asks for them.

## Who this manual is for

You have passports, ID cards, tax forms, bills, bank statements and certificates, maybe from more than one
country, as photos, scans, PDFs and Word files. You want them in one safe place, and you want to find them fast.
You do not need to be technical. Each chapter tells you what to click and what you see after it.

All names and numbers in this manual are fake (Jane Marie Sample, Somjai Tuayang). Pictures come from a test
vault with fake documents.

## Contents

| Chapter | What it covers |
| --- | --- |
| [1. Install and create your first vault](01-install-and-first-vault.md) | What you need, the first vault, the recovery key |
| [2. Lock, unlock and recovery](02-lock-unlock-and-recovery.md) | Locking, unlocking, a forgotten passphrase, a vault open on another PC |
| [3. Sources and sweeping](03-sources-and-sweeping.md) | Telling Dossier where to look, and adding files by hand |
| [4. The Inbox](04-inbox.md) | Saying yes or no to the files Dossier found |
| [5. Documents](05-documents.md) | The table, cards, side preview, hover card, properties, tags, versions |
| [6. Search and Ask Dossier](06-search-and-ask.md) | The search box, the command palette, questions in your own words |
| [7. Pages](07-pages.md) | Notes with links to documents, AI writing, export to Markdown and Word |
| [8. Packs](08-packs.md) | Checklists for a visa, a rental or a bank account, exported as one PDF |
| [9. The PDF editor](09-pdf-editor.md) | Pages, text, drawing, signature, redaction, forms, Fill from my vault |
| [10. Clipboard and drag and drop](10-clipboard-and-drop.md) | Pasting files, screenshots, text and links |
| [11. Delegation and MCP](11-delegation-and-mcp.md) | Letting an AI agent use part of your vault |
| [12. Backup, restore and a new PC](12-backup-restore-and-new-pc.md) | One encrypted backup file, and moving to a new computer |
| [13. Settings](13-settings.md) | Every setting, AI setup, auto-lock, passphrase, data key, theme |
| [14. Security and privacy](14-security-and-privacy.md) | What is encrypted, what never leaves your PC, and the limits |
| [15. Troubleshooting](15-troubleshooting.md) | Every message the app can show, and what to do |
| [16. Keyboard shortcuts](16-keyboard-shortcuts.md) | All keys on one page |

## Quick start: your first 10 minutes

This gets you from an empty app to a finished pack. Each step links to the chapter with the details.

### 1. Create a vault (1 minute)

1. Start Dossier. You see **Create a vault**.
2. Keep the name **Personal**, or type your own.
3. Type a passphrase of 8 characters or more in **Passphrase**. Four random words work well, for example
   `orange river quiet lamp`. The bar under the field turns green and says **Strong**.
4. Type it again in **Passphrase again**.
5. Click **Create encrypted vault**. You see **Your recovery key**.

See [chapter 1](01-install-and-first-vault.md).

### 2. Save the recovery key (1 minute)

1. Write the key on paper, or click **Print**.
2. Tick **I wrote it down or printed it. I understand it is shown only now.**
3. Click **Open my vault**. You see Home with **Get started**.

Warning: The recovery key is the only way back in if you forget your passphrase. Nobody can reset it for you.

### 3. Add folders (2 minutes)

1. On Home, click **Sources**. You see **Suggested places** such as Documents, Downloads, Desktop and Pictures.
2. Click a place, for example **Documents**. It moves to **Your sources**.
3. Click **Sweep now** at the top right. The status card shows **Looking for files…**, then
   **Reading text (OCR)** and **The local AI is reading**.

Dossier only reads your files. It never moves, renames or deletes them. See [chapter 3](03-sources-and-sweeping.md).

### 4. Review the Inbox (3 minutes)

1. Click **Inbox** in the sidebar. The **To review** tab lists the files that look like documents.
2. Click the first row. A preview opens on the right with what the AI found.
3. Press `A` to add it to the vault, or `I` to ignore it. The preview moves to the next file.
4. If many files are right, click **Add sure ones (N)** to add every file the AI is at least 85% sure about.

See [chapter 4](04-inbox.md).

### 5. Find a document (1 minute)

1. Press `Ctrl K` (on a Mac, `⌘K`). The search box opens.
2. Type `passport`. Your passports show under **Documents**.
3. Click your passport in the list. It opens in **All documents** with its preview on the right.

You can also type what you need, for example `proof of address`. See [chapter 6](06-search-and-ask.md).

### 6. Make a pack (2 minutes)

1. Click **Packs** in the sidebar. You see the built-in packs, such as **Visa application**.
2. Click **Visa application**. Each line shows the document Dossier picked, or **Missing**.
3. Click **One PDF**. Choose where to save the file and click **Save**.
4. A message says how many documents and pages were exported.

Note: The exported PDF is not encrypted. Delete it after you send it. See [chapter 8](08-packs.md).

## Glossary

**Vault**
: A folder on your PC that holds your documents, encrypted. You can have several vaults (for example
  Personal, Family, Business). Each has its own passphrase and its own recovery key.

**Passphrase**
: The secret you type to unlock a vault. 8 characters or more. Dossier cannot show it or reset it.

**Recovery key**
: A long code (eight groups of four letters and digits) shown once when you create a vault. It unlocks the vault
  when you forget the passphrase. Keep it on paper, away from the PC.

**Data key**
: The random key that really encrypts your files. Your passphrase and your recovery key each unlock it.
  Changing the passphrase keeps the same data key. You can replace the data key in Settings (see
  [chapter 13](13-settings.md)).

**Source**
: A folder or a whole drive that Dossier looks through for documents.

**Sweep**
: One pass over your sources. Dossier finds photos, scans, PDFs and Office files, reads their text and asks the
  local AI what each one is. A second sweep reads only new or changed files.

**Inbox**
: Where swept files wait for your yes or no. A file goes into the vault only when you add it.

**Document**
: A file you added to the vault, with its facts: type, country, holder, number, issuer, dates, tags and notes.

**Tag**
: A short label such as `#tax` or `#visa`. Documents and pages share one set of tags. Shared tags connect items.

**Page**
: A note inside the vault, written in Markdown. A page can link to documents and other pages with `[[`.

**Pack**
: A checklist for one form (a visa, a rental, a bank account). Dossier picks the best document for each line and
  exports them as one PDF or a zip.

**Token (delegation)**
: A secret you give to an AI agent so it can use part of your vault over MCP. Each token has a scope: some tags or
  types, facts only or full files, read-only or edit, and an end date.

**MCP**
: Model Context Protocol, the way AI agents (for example Claude) connect to tools. Dossier runs a small MCP server
  that only programs on your own PC can reach.

**Local AI**
: AI models that run on your PC in [Ollama](https://ollama.com). Dossier never sends documents to a cloud AI.
