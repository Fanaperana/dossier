# 6. Search and Ask Dossier

There are three ways to find something:

- **The search box** on Home and at the top of **All documents**: a list of matching documents.
- **The command palette** (`Ctrl K`, or `⌘K` on a Mac): documents, pages and commands from anywhere.
- **Ask Dossier**: a question in your own words, answered by the local AI with the documents it used.

## What you can search for

| You type | Dossier finds |
| --- | --- |
| Words: `passport`, `kbank` | Documents with those words in their title, facts or text. |
| A name: `Jane Marie Sample` | Documents of that holder. |
| A number: `A12345678` | The document with that number first. |
| A tag: `#tax-2025` | Documents with that tag first. |
| A need: `proof of address` | Bills, bank statements and other address proofs, newest first. |
| A meaning: `money from my job` | Payslips, employment letters, tax forms (needs the search model, see [chapter 13](13-settings.md#local-ai)). |

Results update a moment after you stop typing. Matching words are highlighted in the table.

## Search on Home

1. Click **Home** in the sidebar.
2. Type in the big box (*Try "passport", "proof of address", "W-2 2025" or a document number*).
3. Press `Enter`. **Search** opens with the results.

## Search in All documents

1. Click in the search box at the top, or press `/` anywhere in the list.
2. Type. The list filters as you type.
3. Click the **x** in the box to clear it.

The search works inside the current filter. For example, under **Expired** it searches only expired documents.

![Search for proof of address](img/search-proof-of-address.png)
<!-- shot: [Personal] Personal vault, All documents, type `proof of address` in the search box and wait 1 s. Results with the utility bill (PG&E) first. No preview. Light, 1280x800. -->

## The command palette

Press `Ctrl K` (`⌘K` on a Mac), or click **Search** at the top of the sidebar. Press `Ctrl K` again or `Esc` to close it.

![The command palette with recent documents and commands](img/palette.png)
<!-- shot: [Personal] Personal vault, Home. Press Ctrl K. Palette open with an empty input: "Recent documents", then the commands list. Light, 1280x800. -->

With nothing typed, it lists **Recent documents** and all commands. Type to search:

![The command palette while searching for passport](img/palette-search.png)
<!-- shot: [Personal] Personal vault, Ctrl K, type `passport`. Shows the Documents group with both passports, "See all results for “passport”", then "Ask Dossier: passport". Light, 1280x800. -->

- **Documents**: matching documents. Choose one to open it in the side preview.
- **See all results for “…”**: opens the full result list.
- **Pages**: matching pages.
- **Ask**: *Ask Dossier: your words* (once you typed 3 or more characters). Opens Ask Dossier with the question.
- The commands that match your words.

Use `↑` / `↓` to move and `Enter` to choose, or click.

`Enter` right away opens the top document, so a search such as `passport` opens the first passport. When your words
read like a question (they end with `?`, or start with *what*, *when*, *where*, *which*, *who*, *how*, *is*, *do*,
*does* or *can*), **Ask** is the first line instead and `Enter` asks the AI.

Commands:

| Command | What it does |
| --- | --- |
| **Home**, **Ask Dossier**, **Pages**, **All documents**, **Inbox**, **Packs**, **Sources**, **Delegation**, **Activity**, **Settings** | Opens that screen. |
| **New page** | Makes a new empty page and opens it. |
| **Add files…** | Opens the file picker. Files go straight into the vault. |
| **Paste from clipboard…** | Shows what is on the clipboard and what to do with it ([chapter 10](10-clipboard-and-drop.md)). |
| **Sweep sources now** | Starts a sweep. |
| **Light theme**, **Dark theme** | Changes the colours. |
| **Lock the vault** | Locks at once. |

## Ask Dossier

Ask in your own words: *When does my passport expire?*, *Am I ready for a visa application?* The local AI searches
your vault with its own tools (search, lists, expiring documents, document facts, pages and packs) and answers with
the documents it used. Nothing leaves your PC. Ask Dossier needs the local AI ([chapter 13](13-settings.md#local-ai)).

![Ask Dossier before the first question](img/ask-empty.png)
<!-- shot: [Personal] Personal vault, click Ask Dossier in the sidebar. The empty state "What do you need?" with the five example chips. Light, 1280x800. -->

1. Click **Ask Dossier** in the sidebar (or press `Ctrl K`, type your question, and choose **Ask Dossier: …**).
2. Click one of the examples, or type your question in *Ask about your documents…* and press `Enter`.
3. You see *Looking through your vault…*, then the answer.

![An answer about the passport expiry, with document cards](img/ask-answer.png)
<!-- shot: [Personal] Personal vault, Ask Dossier, click the example "When does my passport expire?" and wait for the answer (needs Ollama with qwen3:8b). Shows the answer, the document cards and the "1 search · 2.6 s" line with Save as page. Light, 1280x800. -->

An answer has:

- The text of the answer.
- **Document cards** for the documents it used. Click one to open it; rest the mouse on it for a hover card.
- **Page buttons** for pages it used.
- A small line such as **1 search · 2.6 s**. Click it to see each step the AI took.
- **Save as page**: makes a page with the question as title, the answer, and links to the documents. Message:
  *Saved as a page.*

The first question after a start can take about 15 seconds while the model loads. Later questions take 1 to 4 seconds
on a good graphics card.

### Check this in the document

Dossier checks the dates and numbers in each answer against the documents the AI read. If the answer states a value
that is not in those documents, a last line in an amber note box says, for example:

**Check this in the document:** *2031-03-15 is not in the documents I read.*

The AI may have misread the question or mixed up two documents. Open the document and read the value there.

Note: Always check important numbers in the document itself. The answer links to each document it used.

### When Ask does not work

The message shows in red under your question. Your question stays in the box, so you can fix the cause and press
`Enter` again:

- *Local AI is off. Turn it on in Settings.*: the AI is switched off.
- *local AI is not available: no answer from Ollama at …*: Ollama is not running. Start it, then ask again.
- *I could not finish in a few steps. Try a more specific question.*: ask about one thing at a time.
