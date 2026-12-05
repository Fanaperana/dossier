# 9. The PDF editor

The PDF editor changes a PDF in the vault: reorder and rotate pages, add text, a date, highlights, boxes, drawings,
your signature or an image, black out (redact) what must not be seen, and fill in PDF forms, also with values from
your other documents. Every save keeps the old file as a version you can restore.

## Open the editor

1. Open a PDF or a photo in **All documents** (see [chapter 5](05-documents.md)).
2. In the button row above the title, click **Edit PDF** (the pen-on-page icon).

The editor fills the whole window (the sidebar is hidden).

A photo (JPG, PNG, HEIC, TIFF, WebP, BMP) opens as a one-page PDF. Its save button says **Save as PDF**: the photo stays
as it is, and the result is a new PDF document, which then opens in the editor.

Other files (Word, Excel, text) cannot be edited here: *.docx files cannot be edited here. Open a PDF or an image.*

![The PDF editor with a W-2 open](img/pdf-editor.png)
<!-- shot: [Personal] Personal vault, open "W-2 2025 Acme" (or any multi-page PDF) and click Edit PDF. Nothing changed yet. Light, 1280x800. -->

## The screen

- **Top bar**, left to right: **Back** (arrow), the title, **Unsaved** (amber, when there are changes), the tools, six
  colours, the text size (8 to 24 pt), **Undo**, **Redo**, zoom out, the zoom percent (click it to fit the page width),
  zoom in, **Export a decrypted copy** (download icon), **Save as new**, and **Save** (`Ctrl S`).
  On a narrow window the bar wraps to two rows.
- **Left**: the page thumbnails with page tools on top.
- **Middle**: the pages.
- **Right**: three tabs: **Form**, **Selection** and **Versions**.

## Tools

Click a tool, or press its key (when you are not typing in a field). Point at a tool to see its name and key.

| Tool | Key | How to use it |
| --- | --- | --- |
| **Select and move** | `V` | Click a mark to select it. Drag it to move it. Drag the small square at its bottom-right corner to resize it. |
| **Text box** | `T` | Click on a page. Type the text. |
| **Today's date** | `D` | Click on a page. A red, framed date appears. |
| **Highlight** | `H` | Drag over text. |
| **Box** | `R` | Drag to draw a frame. |
| **Draw** | `P` | Draw with the mouse or a pen. |
| **Signature** | `S` | Draw your signature once, then click on a page to place it. |
| **Image from the vault** | `I` | Pick a photo from the vault (a stamp, a logo, an ID photo), then click on a page. |
| **Redact (removes what is under it)** | `X` | Drag over what must disappear. |

While a tool other than **Select** is on, a hint shows above the pages: *Click on a page to place it.*,
*Drag on a page to draw the box.* or *Draw on a page.*, and *Esc to stop*. A click without a drag makes a box of a normal
size. After you place a mark, the tool goes back to **Select**.

![Marks on a page: a Thai text box, a highlight and a selected drawing with its resize handle](img/pdf-marks.png)
<!-- shot: [Personal] Personal vault, W-2 in the PDF editor. Add a text box with `ที่อยู่ Somjai Tuayang`, a highlight over a line, and a small drawing (P). Then press V and click the drawing so its resize square shows and the Selection tab shows "Drawing". Do NOT save; Back → Discard after the shot. Light, 1280x800. -->

### Change a mark

1. Press `V` (or click the arrow tool) and click the mark. The **Selection** tab shows its settings.
2. Change what you need:
   - **Text**: the text, **Size** (8 to 32 pt), **Border**, **Colour**. Double-click a text box on the page to type in it
     directly.
   - **Highlight**: four colours (yellow, green, blue, pink).
   - **Box** and **Drawing**: **Colour** and **Line** width.
   - The grey line at the bottom shows size and position in points.
3. **Delete** (or the `Delete` / `Backspace` key) removes the mark.

Resizing: images keep their shape; drawings stretch to the new size.

Text in Thai and other scripts works in text boxes. The saved PDF embeds a font that has these letters.

### Undo and redo

- **Undo**: the button, or `Ctrl Z` (`⌘Z`).
- **Redo**: the button, or `Ctrl Y`, or `Ctrl Shift Z`.
- `Esc`: back to **Select** and nothing selected.

## Signature

1. Click **Signature** (or press `S`). The window **Draw your signature** opens: *It stays in this session only.*
2. Sign in the white box with the mouse, a pen or a finger. **Clear** starts again.
3. Click **Use signature**.
4. Click on a page where it should go. Drag the corner to resize it.

The same signature is used again until you leave the editor. It is not stored anywhere.

![The signature pad](img/pdf-signature.png)
<!-- shot: [Personal] Personal vault, PDF editor open on any PDF, press S. The "Draw your signature" dialog with a short scribble drawn in it (Use signature enabled). Do not place it. Light, 1280x800. -->

## Redact

1. Click **Redact** (or press `X`) and drag over the text or picture to hide.
2. A red strip on the right warns: *N redactions. On save, pages with a redaction become images: the hidden text is
   removed for good, and the rest of that page can no longer be selected as text.*
3. Click **Save**. Because a normal save keeps the file you opened (without the redactions) under **Versions**, Dossier
   asks first: **This document has redactions**, with two choices:
   - **Save as new document (original untouched)**: the redacted copy becomes a new document named *… (edited)*. This
     document stays as it is, unredacted.
   - **Save and delete older versions**: the redacted file replaces this one and every earlier version of the document
     is deleted, so the hidden text is gone from the vault. Message: *Saved. The older versions, with the unredacted
     file, are deleted.*
   - **Cancel** goes back to the editor.
4. The busy message says *Removing redacted content…*.

What was under the box is really gone from the saved file, not just covered.

![A redaction box with the warning strip](img/pdf-redact.png)
<!-- shot: [Personal] Personal vault, W-2 in the PDF editor, press X and drag a box over the wages amount. The red warning strip at the top of the right panel shows "1 redaction. …". Do NOT save; Back → Discard after. Light, 1280x800. -->

Warning: Backups made before, and copies you exported before, still hold the unredacted file. Delete them if the
hidden text must be gone everywhere.

## Pages

Select pages in the thumbnail rail:

- Click a page to select it and jump to it.
- `Ctrl`-click (`⌘`-click) to add or remove a page.
- `Shift`-click to select a range.
- Drag a page up or down to move it. A blue line shows where it lands.

The bottom of the rail says how many pages there are and how many are selected.

| Button (top of the rail) | What it does |
| --- | --- |
| **Rotate left** / **Rotate right** | Turns the selected pages by 90°. |
| **Duplicate** | Copies the selected pages, with their marks, right after them. |
| **Delete pages** | Removes the selected pages. You cannot delete every page. |
| **Insert a blank page** | Adds a blank page after the selection, the size of the current page. |
| **Insert pages from the vault** | Pick a PDF (all its pages) or a photo (one page) from the vault. They go after the selection. |
| **Extract selected pages to a new document** | Makes a new PDF document of the selected pages, for example *W-2 2025 Acme (pages 1)*. This document does not change. |
| **Split here: this page and the rest become a new document** | Select one page (not the first). That page and all after it become a new document, and they leave this one. *Save to remove them from this one.* |

## Forms

If the PDF has form fields, the **Form** tab lists them. Otherwise it says *This PDF has no fillable form fields. Use the
text tool to type on it.*

1. Type in a field, tick a box, or pick a value. The value shows on the page right away, where the saved PDF will draw it.
2. Use **Filter fields** to find a field by name.
3. Click **Save**.

**Flatten on save**: *Values become part of the page and can no longer be edited.* It is always on when you changed the
pages (moved, deleted, added or redacted).

### Fill from my vault

The local AI reads the facts of the documents you choose (holder, numbers, dates, address) and proposes a value for each
field it can fill. You check every value before it is applied.

![Fill from my vault: purple suggestions in the Form tab](img/pdf-fill.png)
<!-- shot: [Shots] Shots vault with the fixtures added to the vault and tmp/fixtures-form/visa-form.pdf added (Add files). Open the visa form in the PDF editor, Form tab, click Fill from my vault, keep the suggested documents, click Use, wait for the AI. Capture the purple values, the ✓ buttons and "AI suggested N of 11 · 0 accepted" with Apply all / Discard. Do not apply. Light, 1280x800. -->

1. In the **Form** tab, click **Fill from my vault**. The window **Fill the form from your documents** opens.
2. Dossier ticks the ID documents of one person: the holder of the newest valid passport, ID card, licence or
   residence permit. Change the ticks if needed. The bottom says **N chosen**.
3. Click **Use N**. The AI works for a few seconds.
4. Proposed values show in purple. The box at the top says, for example, *AI suggested 8 of 11 · 0 accepted* and
   *Check the purple values, then apply them.*
5. For each field: click its **✓** to use the value, or type over it to use your own.
   Or click **Apply all**, or **Discard** to drop all suggestions.
6. Click **Save**.

The AI fills only what the facts of those documents cover (not, for example, your phone number), and writes dates in
the form's own format (for example DD/MM/YYYY). If it finds nothing, you see
*The AI found nothing to fill from those documents.*

## Save

| Button | What it does |
| --- | --- |
| **Save** (`Ctrl S`) | Replaces the file in the vault. The old file is kept under **Versions**. Message: *Saved. The previous file is kept under Versions.* |
| **Save as new** | Keeps this document as it is and saves the edit as a new document, *… (edited)*. |
| **Save as PDF** (photos only) | Saves a new PDF document and opens it. |
| **Export a decrypted copy** (download icon) | Saves a plain PDF at a place you choose. Message: *Exported to …* |

**Save** is grey when nothing changed. While Dossier saves, a pill says *Saving…*.

If the edited file is the same as another document already in the vault, you see
*invalid input: the same file is already in the vault as "…"*.

## Versions

The **Versions** tab lists earlier files of this document: the note (what changed, for example
*PDF editor: 2 texts, 1 redaction*), age and size.

- Point at a version and click the download icon to save that version.
- Click the restore icon (*Restore (the current file becomes a version)*). If you have unsaved changes, Dossier asks
  first: *Restore this version? Your unsaved changes are lost.* Message: *Restored. The file you had is now a version.*

## Leaving with unsaved changes

**Back** opens the document again in **All documents**. If you have unsaved changes, any way out (Back, `Ctrl K`, a link,
**Lock**, closing the window) shows **You have unsaved changes**:

![The unsaved changes dialog](img/unsaved-changes.png)
<!-- shot: [Personal] Personal vault, any PDF in the PDF editor, add one text box (do not save). Press Ctrl K, choose Home. The dialog "You have unsaved changes" with Cancel, Discard, Save. Then click Discard. Light, 1280x800. -->

- **Save**: saves (as a new version) and goes on.
- **Discard**: drops the changes and goes on.
- **Cancel**: stays in the editor.

The text under the title says where you were going: *Save them before you leave this screen?*,
*Save them before the vault locks?* or *Save them before Dossier closes?*

Before the vault locks itself, Dossier warns and saves your edits as a version if you do nothing (see
[chapter 2](02-lock-unlock-and-recovery.md#unsaved-changes)). Leaving, Lock and the auto-lock save do not show the
redaction choice below: they save as a version and keep the unredacted file under **Versions**.
