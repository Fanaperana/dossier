# 7. Pages

A page is a note inside the vault, encrypted like your documents. Use pages for a visa plan, a list of what to bring,
a letter, or notes about a document. A page can link to documents and to other pages, and the local AI can write
parts of it for you.

## Open and create pages

- **Pages** in the sidebar opens the list of all pages, newest first.
- The **Pages** section in the sidebar shows up to 8 pages: starred ones first, then the latest edited.
  Click **New page** at its end to make one.
- **New page** at the top right of the Pages list, or `Ctrl K` → **New page**.

A new page is called *Untitled* and opens at once.

![The Pages list with a row of tags](img/pages-list.png)
<!-- shot: [Personal] Personal vault, Pages list (sidebar Pages). Shows the page cards and the "Tags:" row. Light, 1280x800. -->

In the list, each card shows the icon, title, a star if starred, the start of the text, up to three tags and when it was
edited. Rest the mouse on a card to see more. The **Tags:** row above the cards filters the list: click a tag to see
**Pages tagged #visa**. Click **All pages** to go back. A new page made from a tag-filtered list gets that tag.

## The page screen

![A page with linked documents and the side panel](img/page-editor.png)
<!-- shot: [Personal] Personal vault, open the page "Visa notes" (or any page with [[ links to documents, a checklist and tags). Edit mode, side panel "Links and related" open, cursor not on a link so chips show. Light, 1280x800. -->

![The same page in dark mode](img/page-editor-dark.png)
<!-- shot: [Personal] Same as page-editor.png in dark theme. Dark, 1280x800. -->

At the top:

- **Pages ›** and the page title. Click **Pages** to go back to the list.
- The save state: **Saved**, **Editing…**, **Saving…** or **Not saved** (red).
- **Edit** (pencil) and **Read view** (book): switch between writing and reading.
- **Link**: **Link a document** or **Link a page** at the cursor.
- **Ask AI**: the local AI writes for you (see below).
- The side panel button: shows or hides **Links and related**.
- **More** (three dots): **Star** / **Unstar**, **Export as Markdown…**, **Export as Word…**,
  **Save to the vault as Word**, **Delete page**.

Under that:

- **+ Icon**: pick an emoji for the page. Click the icon again to change it, or **Remove icon**.
- The title. Press `Enter` in the title to jump to the text.
- **Tags**: *Add tags to connect this page*. Works like document tags.
- **Edited**: when it was edited and created, and how many documents it links.

### Saving

Pages save by themselves less than a second after you stop typing. `Ctrl S` (`⌘S`) saves at once.
Leaving the page, opening a link or locking also saves first. If a save fails, the state turns red **Not saved** and
Dossier asks before you leave (see [chapter 9](09-pdf-editor.md#leaving-with-unsaved-changes) for that dialog).

## Write

The editor uses Markdown, but shows it formatted as you type: `# ` makes a heading, `- ` a bullet, `**bold**` bold.
The marks hide when the cursor is elsewhere.

### The / menu

Type `/` at the start of a line or after a space. A menu of blocks opens. Type to filter (`/che` shows **Checklist**),
then press `Enter` or click.

![The slash menu](img/page-slash-menu.png)
<!-- shot: [Personal] Personal vault, a page in edit mode. Click at the end of the text, press Enter, type `/` so the block menu shows all items (Heading 1 … Ask AI). Light, 1280x800. -->

| Item | What it inserts |
| --- | --- |
| **Heading 1**, **Heading 2**, **Heading 3** | A heading (`#`, `##`, `###`). |
| **Bulleted list** | A bullet (`- `). |
| **Numbered list** | A numbered item (`1. `). |
| **Checklist** | A box to tick (`- [ ] `). Click the box to tick or untick it. |
| **Quote** | A quote (`> `). |
| **Divider** | A line across the page. |
| **Code** | A code block. |
| **Table** | A two-column table with the header *Item* and *Notes*. |
| **Link to document** | Opens the link list with documents only. |
| **Link to page** | Opens the link list with pages only. |
| **Ask AI** | Opens the Ask AI window. |

### Link documents and pages with [[

1. Type `[[`. A list opens with **Documents** and **Pages**. Each document shows its type. Two items with the
   same title get more details to tell them apart: the holder, the country, the end of the number (`…5678`), the
   expiry year (`until 2031`) or the file name; pages get *edited 3 d ago*.
2. Type a few words to filter, for example `w-2`.
3. Press `Enter` or click. A link chip with the title appears.

Type `[[file:` to see only documents, or `[[page:` to see only pages. The **Link** button at the top does the same.
If nothing matches, the list says **No match**.

![The link list after typing [[pass](img/page-link-picker.png)
<!-- shot: [Personal] Personal vault, a page in edit mode, on an empty line type `[[pass` so the picker shows both passports with their different details. Light, 1280x800. -->

**Chips**: rest the mouse on a chip to see a card with the picture, type and expiry (*Click to open*). Click a chip to
open the document or page. If the item was deleted, the card says *This document is not in the vault any more.* or
*This page was deleted.* To edit a chip's text, put the cursor on it with the arrow keys: it turns back into
`[[file:…|Title]]`.

You can also copy a link from a document (**Copy link**, or `Ctrl C` in the documents list) and paste it into the page.

### Paste files and screenshots

Paste a file or a screenshot into the text. Dossier adds it to the vault and puts a link to it at the cursor.
Message: *1 file added to the vault. The AI reads it in the background.*

### Find in the page

Press `Ctrl F` (`⌘F`) to search the page text.

## Read view

Click the book button. The page shows as a finished document: headings, lists, ticked boxes, quotes, code, tables and
chips. Click a chip to open it. Click the pencil to edit again. The **Link** and **Ask AI** buttons work only in edit
mode.

![A page in read view](img/page-read-view.png)
<!-- shot: [Personal] Personal vault, the same page as page-editor.png, click Read view (book icon). Light, 1280x800. -->

## Links and related

The side panel lists:

- **Linked from this page**: documents and pages this page links to.
- **Backlinks**: pages that link to this page.
- **Related**: documents and pages that share a tag with this page, or the holder of a document linked here, with the
  reason.

Click a group name to fold it. Click an item to open it. *Related items share a tag or the holder with the documents
linked here. Add tags to connect more.*

## Ask AI to write

The local AI reads the page and the facts of the documents it links, then writes Markdown into the page.

![The Ask AI window](img/page-ask-ai.png)
<!-- shot: [Personal] Personal vault, a page that links 2+ documents, click Ask AI in the header. The dialog "Ask AI to write" with the five presets and an empty box. Light, 1280x800. -->

1. Click **Ask AI** (or choose **Ask AI** in the `/` menu).
2. Click a ready task: **Summarize the linked documents**, **Make a checklist for this trip or application**,
   **Draft a letter**, **Continue writing**, **List what is missing or expires soon**.
   Or type your own (*for example: a packing list for the Japan visa appointment*) and click **Write**
   (or press `Ctrl Enter`).
3. You see *Writing… this can take 10 to 30 s*. The text then appears at the cursor (at the end of the page if you have
   not clicked in the text yet).

To work on part of the text, select it first, then click **Ask AI**. The window says *It works on the selected text.*
and the result replaces the selection.

If the AI is off, you see *Local AI is off. Turn it on in Settings.*

## Export a page

**More → Export as Markdown…**: saves a `.md` file with the title as the first heading.

**More → Export as Word…**: saves a `.docx` file. It keeps headings, bold, italic, lists, checklists (☐ and ☑), quotes,
code, dividers and tables (with a bold header row and borders). Links become their titles. A line that holds only a
link to an image document (for example a pasted screenshot) becomes the picture itself.

Both are decrypted copies at a place you choose. A message says *Exported to …*.

**More → Save to the vault as Word**: makes a Word document of the page *inside* the vault, encrypted, with the page's
tags. A line *Saved as Word:* with a link to it is added at the end of the page. Message:
*Saved to the vault as a Word document (encrypted).*

## Word files in the vault

A Word document in the vault shows as a formatted page in its preview. To edit it:

1. Open the document and click **Open as page** (the notebook icon).
2. A new page opens with the 📄 icon. Its first line links back to the Word document (*Converted from …*).
3. Edit the page, then use **Export as Word…** or **Save to the vault as Word**.

Note: Only the text, headings, lists, tables and links come over. Fonts, pictures and page layout of the original
Word file are not kept.

## Star and delete

- **More → Star**: the page goes to the top of the sidebar's **Pages** section with a star.
- **More → Delete page**: a window asks **Delete this page?** *The page and its text are removed from the vault. Linked
  documents stay.* Click **Delete** or **Keep**. Links to the page from other pages stop working.
