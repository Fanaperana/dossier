# 13. Settings

Click **Settings** in the sidebar. The page has these cards, top to bottom: **Local AI**, **Autopilot**,
**Text recognition (OCR)**, **Security**, **MCP server (delegation)**, **Appearance**, **Backup and new computer**
and **This vault**. Changes save at once; there is no Save button.

![Settings: the Local AI card](img/settings-ai.png)
<!-- shot: [Personal] Personal vault, Settings, top of the page: the Local AI card with the switch on, the address, the three models showing green "installed", and "Ollama is running with N models." Light, 1280x800. -->

## Local AI

*Ollama on this PC reads each file and fills in type, country, holder, dates and tags. Documents are never sent
anywhere else.*

| Setting | What it does |
| --- | --- |
| **Use local AI** | Off: *files are sorted by keywords only*. Ask Dossier, Ask AI in pages and Fill from my vault need it on. |
| **Ollama address** | Where Ollama listens. Default `http://127.0.0.1:11434`. *Only addresses on this PC are accepted.* |
| **Vision model** | *Reads photos and scans directly, including Thai and other scripts that OCR misses.* Default `qwen3-vl:8b-instruct`. |
| **Text model** | *Used when there is no page image (Office files) or no vision model.* Also answers Ask Dossier. Default `qwen3:8b`. |
| **Search model** | *Lets search find documents by meaning, not only by words.* Default `nomic-embed-text`. |

Each model field shows a green **installed** or an amber **missing** with the command to get it, for example
`ollama pull qwen3:8b`. The fields suggest the model names Ollama has.

The line at the bottom says *Ollama is running with N models.*, or what is wrong, for example
*Local AI is not running. Start Ollama, or turn local AI off.* Click **Check again** after you fix it.

### Set up Ollama, step by step

1. Install Ollama from [ollama.com](https://ollama.com). On Windows it starts by itself and sits in the system tray.
2. Open a terminal (on Windows: PowerShell) and run:

   ```
   ollama pull qwen3-vl:8b-instruct
   ollama pull qwen3:8b
   ollama pull nomic-embed-text
   ```

3. In Dossier, open **Settings** and click **Check again**. All three models show **installed**.
4. Make sure **Use local AI** is on.

Note: Use the `-instruct` vision model. The plain `qwen3-vl:8b` model "thinks" for a long time before each answer and
makes every file slow.

Note: The address must be on this PC. Any other address is refused with
*invalid input: the AI address must be on this PC (http://127.0.0.1 or http://localhost)* and the field goes back to the
saved address. Dossier never uses a cloud AI.

## Autopilot

*Let Dossier organize by itself: new files in your sources are read as soon as they appear, and sure ones are filed
without asking.*

| Setting | What it does |
| --- | --- |
| **Watch sources live** | *New or changed files in your source folders are read within seconds, without a sweep.* |
| **File sure documents by themselves** | *When the AI is at least 85% sure, the file goes into the vault with its type, facts and tags, not to the Inbox.* Only AI guesses count, not keyword guesses. |

Both are off by default.

## Text recognition (OCR)

On Windows, this card lists the OCR languages installed in Windows as blue pills (for example `en-US`).
If Thai is not among them, the card shows how to add it: Windows Settings → Time & language → Language, or this command
in an administrator PowerShell:

```
Add-WindowsCapability -Online -Name "Language.OCR~~~th-TH~0.0.1.0"
```

*The vision model reads these scripts already, so this is optional.*

On macOS and Linux (support is being added), the card says *Dossier reads the text in photos and scans with its
built-in OCR (Tesseract). These languages come with it.* and lists them. There is nothing to install, so the Windows
steps above are not shown.

## Security

![Settings: the Security card with the data-key box ticked](img/settings-security.png)
<!-- shot: [Personal] Personal vault, Settings, Security card: Lock after = 15 minutes, the three passphrase fields empty, and the box "Also replace the data key…" ticked so the long explanation shows. Do NOT click Change. Light, 1280x800. -->

### Lock after

*The vault locks itself when you do not use Dossier for this long.* Choose **5**, **10**, **15** (default), **30** or
**60 minutes**, or **Never**.

### Change the passphrase

1. In **Current passphrase or recovery key**, type your passphrase (or your recovery key).
2. Type the new one in **New passphrase** (8 characters or more) and in **New, again**.
3. Click **Change**. Message: *Passphrase changed. Your recovery key still works.*

Errors: *wrong passphrase or recovery key*, or *The new passphrases are not the same.* **Change** stays grey until the
new passphrase has 8 characters.

The grey note explains a limit: *A passphrase change alone keeps the same data key: an old copy of this vault (a backup,
a synced folder's history) still opens with the old passphrase, and so does its copy of today's files.*

### Replace the data key

Do this if someone may know your old passphrase or has seen your recovery key.

1. Fill in the three passphrase fields as above.
2. Tick **Also replace the data key**. The text explains: *Every file is encrypted again, you get a new recovery key, the
   old one stops working, and access tokens are revoked. It takes about as long as a backup; the vault closes and
   reopens.*
3. Click **Change**. Wait: the vault closes, every file is encrypted again, and the vault opens again.
4. The window **Your new recovery key** shows the new key: *The data key was replaced. Your old recovery key no longer
   works: this one is shown only now. Close only after you saved it.*
5. Write it down or click **Print**, then click **I wrote it down**. If you press `Esc` or click **×** instead, the window
   asks *Did you save the new recovery key?*: **Yes, close** closes it, **Go back** keeps the key on screen.
6. Make a new backup and delete the old ones: *Backups made before today still open with the old passphrase and old
   recovery key.*
7. Make new tokens for your agents if you need them ([chapter 11](11-delegation-and-mcp.md)).

If the PC loses power during the change, the next unlock finishes it or undoes it. The vault then opens with either the
old or the new passphrase.

## MCP server (delegation)

*Lets AI agents on this PC use documents you allow with an access token.*

| Setting | What it does |
| --- | --- |
| **Run the MCP server** | On (default) or off. Off: no agent can connect. |
| **Port** | Default `47833`, *On 127.0.0.1 only.* A whole number from 1024 to 65535. Change it if another program uses the port. |

A wrong port gives *The port must be a whole number from 1024 to 65535.* and the field goes back to the saved port.
After a port change, update the address in your agents' settings.

## Appearance

Click **System** (follow the operating system), **Light** or **Dark**. The colours change at once and stay after a
restart. The moon / sun button at the bottom of the sidebar switches between light and dark in one click.

## Backup and new computer

See [chapter 12](12-backup-restore-and-new-pc.md).

## This vault

- **Location**: the vault folder.
- **Created**: the date.
- **Size on disk**: *Encrypted files, thumbnails and the index.*

*Back up this folder like any other. It is useless without your passphrase or recovery key. Keep the recovery key on
paper, away from this PC.*

## Activity

**Activity** in the sidebar (not in Settings) lists every change, export and agent request, newest first, stored
encrypted. Columns: **When**, **Who** (*you*, *dossier* for automatic work, or *agent:* and the token name), **What** and
**Details**. An empty vault shows *Nothing yet. Changes, exports and agent requests show up here.*

![The Activity page](img/activity.png)
<!-- shot: [Personal] Personal vault, Activity page (sidebar). Rows from you, dossier and an agent if any. Light, 1280x800. -->
