# 13. Settings

Click **Settings** in the sidebar. The page has these cards, top to bottom: **Local AI**, **Autopilot**,
**Text recognition (OCR)**, **Security**, **MCP server (delegation)**, **Appearance**, **Backup and new computer**,
**This vault** and **About**. Changes save at once; there is no Save button.

![Settings: the Local AI card](img/settings-ai.png)

## Local AI

*The AI on this PC reads each file and fills in type, country, holder, dates and tags, answers in Ask Dossier and
finds documents by meaning. Documents are never sent anywhere else.*

### AI engine

At the top, choose the engine with three buttons:

| Button | What it does |
| --- | --- |
| **Built-in** | Dossier's own AI (the `dossier-ai` program that comes with Dossier). Needs no other program. You download its models once, below. |
| **Ollama** | Models you run yourself in [Ollama](https://ollama.com) on this PC. |
| **Off** | *Files are sorted by keywords only.* Ask Dossier, search by meaning, Ask AI in pages and Fill from my vault are off. |

Under the buttons, a status line says in plain words what works, for example
*Built-in AI is ready and runs on NVIDIA GeForce RTX 3060 (CUDA). Nothing leaves this PC.*, or what is missing, for
example *The built-in AI has no models yet. Download them below; until then files are sorted by keywords.*
Click **Check again** after you change something outside Dossier.

Until you choose, Dossier picks for you: the built-in AI when its models are on this PC, else Ollama.

### Built-in: models per role

The built-in AI has three roles. Each role lists the models that can do it; the round button picks the one in use
(marked **in use**).

| Role | What it does | Default |
| --- | --- | --- |
| **Vision & reading** | *Reads photos and scans in any script and files each document.* | Qwen3-VL 8B Instruct (5.8 GB) |
| **Brain for Ask and forms** | *Answers questions in Ask Dossier, writes pages and fills forms.* | Qwen3.5 4B (2.7 GB). It answered 31 of 40 test questions right, the vision model 25. Until it is downloaded, the vision model answers. Switching between reading and answering takes about 2.5 s. |
| **Search embeddings** | *Finds documents by meaning, in any language, not only by their words.* | Qwen3-Embedding 0.6B (0.65 GB) |

Each model row shows its download size, the memory it needs (**RAM**, and **VRAM** on the graphics card) and its
licence. On the right:

- **installed** (or **linked**, for a file used where it is) with a bin button. Click the bin, then **Delete**, to
  remove the model's files from this PC (a linked file is only forgotten: *your file is kept*). **Keep** cancels.
- **not installed** with **Download**. While it downloads, the row shows a progress bar, the size so far, the speed,
  the time left and **Cancel**. **Cancel** keeps what was downloaded: the button then says **Resume** and the pill
  shows how much is there (for example *41% downloaded*).

An amber line under a model warns when this PC is below what it needs, for example *The graphics card has 6 GB;
Qwen3-VL 8B Instruct wants 8 GB, so part of it runs on the processor (slower).* or *This PC has 8 GB of memory;
… needs 16 GB. It may fail or make the PC slow.* The model still works where it can; it is a warning, not a block.

Under the search role, a line says whether embeddings run *on the graphics card (llama.cpp)* or *on the processor*.
Changing the search model, or the engine that runs it, re-indexes your documents in the background; search by words
works meanwhile.

At the bottom:

- **Import a model file…** opens a file picker for a model file you already have (`.gguf`, or the embedding model's
  `tokenizer.json`). Dossier checks that it is exactly one of the files it knows (size and SHA-256) and copies it to
  its models folder. Tick **Use it where it is (no copy)** to use a large file on another drive without copying it.
  A file Dossier does not know is refused: *this file is not one of the models Dossier knows*.
- The folder where models are kept, and a line about this PC, for example *This PC: 64 GB memory, NVIDIA GeForce
  RTX 3060 12 GB.*

Downloads come from Hugging Face only, at a fixed version, and every file is checked by SHA-256 before use. A file
that fails the check is removed. Downloads keep going when you leave Settings: the sidebar shows **Downloading local
AI** with a progress bar until they finish. Click it to come back here.

### First start: Download local AI

When no AI can run (no built-in models and no Ollama answering), Home and this card show
**Download local AI (about 9.2 GB)**: *Reads and sorts your documents on this PC; nothing leaves it.*

| Button | What it does |
| --- | --- |
| **Download** | Downloads the models of the three roles in the background (**Resume download** after a cancel). You can use Dossier meanwhile: files are sorted by keywords until the AI is there, then the AI reads new files. |
| **Not now** | Hides the card on Home. It stays here in Settings. |
| **I have a model file** | The same as **Import a model file…** above. |
| **Cancel** | Shown while downloading. Stops all the downloads and keeps what is there. |

### Ollama

With **Ollama**, the card shows:

| Setting | What it does |
| --- | --- |
| **Ollama address** | Where Ollama listens. Default `http://127.0.0.1:11434`. *Only addresses on this PC are accepted.* |
| **Vision model** | *Reads photos and scans directly, including Thai and other scripts that OCR misses.* Default `qwen3-vl:8b-instruct`. |
| **Text model** | *Used when there is no page image (Office files) or no vision model.* Also answers Ask Dossier. Default `qwen3:8b`. |
| **Search model** | *Lets search find documents by meaning, not only by words.* Default `nomic-embed-text`. |

Each model field shows a green **installed** or an amber **missing** with the command to get it, for example
`ollama pull qwen3:8b`. The fields suggest the model names Ollama has. The status line says *Ollama is running with
N models.*, or what is wrong, for example *Local AI is not running. Start Ollama, or turn local AI off.*

To set up Ollama: install it from [ollama.com](https://ollama.com), then run in a terminal
`ollama pull qwen3-vl:8b-instruct`, `ollama pull qwen3:8b` and `ollama pull nomic-embed-text`, and click
**Check again**. Use the `-instruct` vision model: the plain `qwen3-vl:8b` "thinks" for a long time before each answer.

Note: The Ollama address must be on this PC. Any other address is refused with
*invalid input: the AI address must be on this PC (http://127.0.0.1 or http://localhost)* and the field goes back to
the saved address. Dossier never uses a cloud AI.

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

### Lock after

*The vault locks itself when you do not use Dossier for this long.* Choose **5**, **10**, **15** (default), **30** or
**60 minutes**, or **Never**.

### Change the passphrase

1. In **Current passphrase or recovery key**, type your passphrase (or your recovery key).
2. Type the new one in **New passphrase** (8 characters or more) and in **New, again**. Or pick **4**, **6** or **8**
   under it and click **Roll words**: Dossier fills both fields with random words and shows them in a numbered grid
   (see [chapter 1](01-install-and-first-vault.md#create-your-first-vault)). Write them down before you click
   **Change**.
3. Click **Change**. Message: *Passphrase changed. Your recovery key still works.*

Errors: *wrong passphrase or recovery key*, or *The new passphrases are not the same.* **Change** stays grey until the
new passphrase has 8 characters.

The grey note under the box explains a limit (it hides while **Also replace the data key** is ticked): *A passphrase change alone keeps the same data key: an old copy of this vault (a backup,
a synced folder's history) still opens with the old passphrase, and so does its copy of today's files.*

### Replace the data key

Do this if someone may know your old passphrase or has seen your recovery key.

1. Fill in the three passphrase fields as above.
2. Tick **Also replace the data key**. Its label explains: *Every file is encrypted again, you get a new recovery key, the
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
- **Vault format**: two numbers, for example `1.5` (the key file's format and the index version). *Older vaults are
  upgraded when they open; a vault from a newer Dossier is refused, not changed.* A vault made by an earlier version of
  Dossier opens in this one and is upgraded the first time you unlock it. You cannot go back: make a backup before you
  install a new version if you may want the old one again.

*Back up this folder like any other. It is useless without your passphrase or recovery key. Keep the recovery key on
paper, away from this PC.*

## About

The last card.

- **Dossier** and the version number (for example `0.1.1`), and your system (for example *Windows 11 (64-bit,
  x86_64)*).
- **Updates**. Dossier looks for a new version at most once a day when it starts, and when you click
  **Check for updates**. It asks only this project's page on GitHub, and installs nothing by itself:
  1. When a new version is there, a bar appears at the top of the window: *Dossier … is available.* with
     **Download …** and **×** (later). The same button is here in About.
  2. **Download** shows the progress (*Downloading… 40% of 18 MB*). Dossier checks the download's signature: a file
     that was not signed by the Dossier project is refused and nothing is installed.
  3. **Restart to update**: Dossier locks the vault, installs the new version and starts it. On Windows the installer
     window may show for a moment. Unlock as usual.

  The line under **Updates** says what happened last: *Dossier is up to date (checked … ago)*, *Version … is
  available*, or *Could not check: …* (no internet, for example). A copy of Dossier built without the project's
  update key says *This build cannot update itself. New versions are on the Releases page of the repository.*
- **Copy diagnostics**: copies a short text about this PC and Dossier for a bug report: the versions, the number of
  processor threads, the memory, the graphics card, which AI models are set up and installed, counts in this vault
  (only numbers: documents, pages, packs and so on) and the last error messages. In the error messages, paths, file
  names, quoted text, long numbers, tokens and e-mail addresses are replaced by `[path]`, `[text]`, `[number]` and
  so on. Nothing is sent anywhere: paste it into an e-mail or an issue yourself, and read it first.
- **Open-source licences**: the libraries, fonts, data and AI models Dossier uses, with their licences. Type in the
  search field (a name, or a licence such as *MIT* or *OFL*); click a line to see its licence text.

## Activity

**Activity** in the sidebar (not in Settings) lists every change, export and agent request, newest first, stored
encrypted. Columns: **When**, **Who** (*you*, *dossier* for automatic work, or *agent:* and the token name), **What** and
**Details**. An empty vault shows *Nothing yet. Changes, exports and agent requests show up here.*

![The Activity page](img/activity.png)
