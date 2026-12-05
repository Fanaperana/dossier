# 5. Documents

Every document you added is in **All documents**. You can see them as a table or as cards, open one in a side
preview, and change any of its facts.

## Open the list

- Click **All documents** in the sidebar. The number next to it is how many documents the vault holds.
- Or click a filter in the sidebar:
  - **Status**: **Expiring soon** (expires within 90 days), **Expired**, **Starred**.
  - **Types**: for example **Passport**, **Utility bill**.
  - **Countries**: for example **United States**, **Thailand**.
  - **Tags**: for example **#tax**.

A filter shows as a blue chip under the header (**Filter: Passport**). Click **Clear** to see all documents again.
With a tag filter, pages with the same tag show above the table (**Pages:**).

Click a section name in the sidebar (**Status**, **Types**, **Countries**, **Tags**, **Pages**) to fold it.

![All documents as a table](img/docs-table.png)
<!-- shot: [Personal] Personal vault, All documents, table view, no preview open, Group by "No groups", sorted by Added (default). Light, 1280x800. -->

![All documents as a table in dark mode](img/docs-table-dark.png)
<!-- shot: [Personal] Same as docs-table.png but dark theme (sidebar moon button). Dark, 1280x800. -->

## The table

The header has the list name and count, a search box, **No groups** (group by), the **Table** / **Cards** switch and
**Add files**.

Columns:

| Column | What it shows |
| --- | --- |
| **Name** | The type icon and the title. A pulsing purple dot means *The AI has not read it yet*. |
| **Type** | The document type, as a coloured pill. |
| **Country** | The two-letter code. Point at it for the full name. |
| **Holder** | The person or business the document belongs to. |
| **Number** | The ID, licence or policy number. |
| **Expires** | How long until it expires (**in 5 mo**) or since it expired (**3 d ago**), with a status icon. Point at it for the date. |
| **Tags** | Up to four tags. Click a tag to filter by it. |
| **Added** | When you added it. |

**Sort**: click a column name. Click it again to reverse the order. **Number** and **Tags** do not sort.
While you search, the list is sorted by best match until you click a column.

**Group**: choose **By type**, **By country** or **By status** in the group box. Click a group name to fold it.

![The table grouped by status](img/docs-grouped.png)
<!-- shot: [Personal] Personal vault, All documents, table, group box set to "By status" (groups Expiring / Valid / No expiry / Expired). No preview. Light, 1280x800. -->

## Cards

Click the **Cards** button (four squares) next to the group box. Each document shows as a card with its picture,
type, country and a status icon. Dossier remembers your choice next time.

![All documents as cards](img/docs-cards.png)
<!-- shot: [Personal] Personal vault, All documents, Cards view, no preview. Light, 1280x800. -->

The cards view works like the table: `J` / `K` move the preview, `X` ticks the document in the preview, and `Enter`
on a card (or a click) opens its preview. Point at a card to see its tick box in the top left corner; a ticked card
keeps it shown. The header then shows **N selected** with **One PDF** and **Zip**, as in the table.

## The side preview

Click a row or a card. The document opens in a panel on the right, with its facts on top and the file below.

![A Thai ID card open in the side preview](img/docs-preview.png)
<!-- shot: [Personal] Personal vault, All documents table. Click the Thai national ID card row so the side preview shows its facts and the card picture. Light, 1280x800. -->

- Press `J` / `K` (or `↓` / `↑`) to move to the next or previous document.
- Press `Esc` or click the **x** at the top left of the panel to close it.
- Drag the left edge of the panel to make it wider or narrower. Double-click the edge to go back to the normal width.

While the preview is open, the table hides the **Number**, **Tags** and **Added** columns to make room.

## Hover cards

Rest the mouse on a document name for half a second. A card shows its picture, type, country, expiry, holder,
number, a short summary and tags. This works in tables, cards, Home, packs, pages and Ask Dossier answers.
Click the name to open the document; the card closes.

![A hover card over a passport name](img/docs-hover.png)
<!-- shot: [Personal] Personal vault, All documents table, no preview. Move the pointer over the name of the valid US passport and wait 1 s so its hover card shows (picture, Passport, United States, expiry, holder Jane Marie Sample, number). Light, 1280x800. -->

## The document panel

### Buttons

A row of buttons sits above the title:

| Button | What it does |
| --- | --- |
| Star | Star or unstar. Starred documents are listed under **Starred** in the sidebar. |
| **Open as page** (Word files only) | Turns the Word file into a page you can edit. See [chapter 7](07-pages.md#word-files-in-the-vault). |
| **Edit PDF** (PDFs and images) | Opens the PDF editor. See [chapter 9](09-pdf-editor.md). |
| **Copy link** | Copies a link to the document. Paste it into a page. Message: *Link copied. Paste it into a page.* |
| **Re-run AI** | Reads the file again with the local AI. Message: *Queued for the AI. Values you typed stay.* |
| **Save a copy** | Saves a decrypted copy of the file at a place you choose. |
| **Delete** | Asks first, then removes the document from the vault. |

Point at a button to see its name.

### Title and badges

Click the title to change it. Press `Enter` or click elsewhere to save.
Under the title:

- A status badge: **Valid**, **Expiring**, **Expired** or **No expiry**, with the time left.
- **AI pending** (purple) while the AI has not read it.
- **AI 92%** when the AI has read it: how sure it was about the type and dates. It turns amber below 80%.
  Check the values before you rely on them.

### Properties

![The properties of a document](img/docs-properties.png)
<!-- shot: [Personal] Personal vault, side preview of the US driver's licence. Scroll the panel so Type, Country, Holder, Number, Issuer, Issued, Expires, Tags, any extra property and "Add a property" are visible. Click "Add a property" so the Name / Value inputs show (leave them empty). Light, 1280x800. -->

Click a value to change it. `Enter` or a click elsewhere saves; `Esc` puts the old value back.

| Property | Notes |
| --- | --- |
| **Type** | Pick from the list, grouped as Identity, Tax, Income, Finance, Address, Property, Education, Health, Legal, Other. |
| **Country** | A code such as `US` or a name such as `Thailand`. |
| **Holder** | The person or business. |
| **Number** | ID, licence or policy number. |
| **Issuer** | Who issued it. |
| **Issued** | The issue date. |
| **Expires** | The expiry date. It decides the status (valid, expiring within 90 days, expired). |
| **Tags** | See below. |

A value Dossier cannot use is refused with a red message, and the old value comes back:

- *invalid input: Narnia is not a country (use a code such as US or a name such as Thailand)*
- *invalid input: 20261-10-04 is not a date (use YYYY-MM-DD)*

Values you type are never overwritten when the AI reads the file again.

**Extra properties**: click **Add a property**, type a name (for example *Badge ID*), press `Tab`, type the value and
press `Enter`. To remove one, point at it and click its **x**.

**Summary**: a grey box with the AI's short summary, if there is one.

**Notes**: the box under the properties. Write where the paper original is, who has a copy, and so on.
Notes save when you click outside the box.

Under the notes, a grey line shows the file name, size, number of pages, when it was added, and **from your files**
(point at it to see the original path) if it came from a sweep.

### Tags

1. Click in **Tags** and type a tag. Matching tags you already use show in a list.
2. Press `Enter` or `,` to add it. Use `↓` / `↑` to pick from the list.
3. To remove a tag, click its **x**, or press `Backspace` in the empty box to remove the last one.

Tags are written in lower case, with `-` between words: *Test Tag* becomes `test-tag`, and `#tax` becomes `tax`.
The same tags connect documents and pages. See [Related](#related).

### Tabs

- **Preview**: the file. PDFs show up to 30 pages (*Showing the first 30 of 300 pages.*). Photos have zoom and
  rotate buttons; PDFs have zoom. Word files show as a formatted page.
- **Text**: the text Dossier read from the file. *No text was read from this file.* if there is none.
- **Related**: see below.
- **Versions**: only when the file was edited. See below.

### Related

**Related** lists other items with the reason:

- **Mentioned in**: pages that link to this document.
- **Related documents**: documents with a shared tag or the same holder (for example *same holder*).
- **Related pages**: pages with a shared tag.

Click an item to open it. If nothing is related, you see **Nothing related yet**.

![The Related tab of a passport](img/docs-related.png)
<!-- shot: [Personal] Personal vault, side preview of the valid US passport, Related tab open (shows the old passport and other Jane Marie Sample documents with "same holder", and any page that mentions it). Light, 1280x800. -->

### Versions

When you save an edit in the PDF editor, the old file is kept as a version. The **Versions** tab lists each one with a
note, its size and its age.

- **Open** downloads that version.
- **Restore** asks first in the same line: *Replace the current file?* Click **Restore** to put the version back, or
  **Cancel**. The file you had becomes a version itself. Message: *Restored. The file you had is now a version.*
- **Delete older versions** (under the list) deletes every version of this document; the current file stays. It asks
  first in the same line: *Delete every earlier version? They cannot be restored.* Use it after a redaction, so the
  unredacted file is gone from the vault. Message: *Older versions deleted.*

![The Versions tab of an edited W-2](img/docs-versions.png)
<!-- shot: [Personal] Personal vault, side preview of a document with at least one version (W-2 2025 Acme if it has one; else open the W-2 in the PDF editor, add a text box, Save, Back). Versions tab open. Light, 1280x800. -->

### Password-protected PDFs

If a PDF in the vault is protected with a password, an amber strip says
*This PDF is protected with a password, so its text was not read.* Click **Enter password…**, type the password and
click **Open**. Message: *Read again. The AI fills in the details in a moment.* The password is not saved; after a
lock the strip comes back for a file that was not read yet.

### Delete a document

1. Click the bin icon in the button row. A red strip says *Delete from the vault? Your original file is not touched.*
2. Click **Delete** to delete, or **Keep** to cancel.
3. Message: *Deleted. Your original file was not touched.*

A later sweep does not offer the same file again (see [chapter 3](03-sources-and-sweeping.md#files-you-deleted-are-not-offered-again)).

## Copy a link with Ctrl C

With a document open in the preview, press `Ctrl C` (`⌘C` on a Mac) while no text is selected and no field has focus.
Message: *Copied a link to "…".* Paste it into a page to get a link chip.

## Export several documents

1. In the table or the cards view, tick the documents (or press `X` on the one in the preview). The header shows **N selected**.
2. Click **One PDF** (all files merged into one PDF) or **Zip** (the original files in one zip).
3. Choose where to save and click **Save**.
4. A message says how many files and pages were exported, and lists any file that was skipped and why.

![Two documents ticked, with One PDF and Zip](img/docs-export.png)
<!-- shot: [Personal] Personal vault, All documents table, no preview. Tick two rows (passport and utility bill). The header shows "2 selected", One PDF, Zip. Light, 1280x800. -->

Warning: Exports are decrypted copies. Delete them when you no longer need them.

Note: In **One PDF**, Word and Excel files become plain text pages, and password-protected PDFs are left out (the
message says so). Use **Zip** to keep the original files.

## Empty lists

- **No documents here yet**: *Add files, or add a folder under Sources to sweep it.*
- **Nothing matches** (while searching): *Try other words, a number, or a type such as "passport".*
