# 10. Clipboard and drag and drop

You can paste almost anything into Dossier: files copied in Explorer or Finder, screenshots, text, and links to
documents. Dossier asks what to do with it.

## Where to paste

Press `Ctrl V` (`⌘V` on a Mac) anywhere in Dossier, as long as the cursor is **not** in a text field.
In a text field (a search box, a title, the notes), paste works as normal and no window opens.

Inside a page, pasting a file or screenshot works differently: see [chapter 7](07-pages.md#paste-files-and-screenshots).

You can also press `Ctrl K` and choose **Paste from clipboard…**. The first time, the window may ask whether Dossier may
*See text and images copied to the clipboard*: choose **Allow**. If the clipboard is empty or cannot be read, you see
*The clipboard is empty or could not be read. Press Ctrl V in the window instead.*

## Paste a file or a screenshot

![Add from the clipboard: a pasted screenshot](img/paste-image.png)
<!-- shot: [Personal] Personal vault, Home. Copy a small PNG of a fake card (for example a crop of tmp/fixtures/Pictures/Phone/IMG_20250902_183011.jpg) to the clipboard, click an empty area of the window and press Ctrl V (or dispatch a paste event with that PNG). The dialog "Add from the clipboard" with the picture, the file line "Pasted <date>.png", Title and Tags. Do not click Add to vault; Cancel after. Light, 1280x800. -->

1. Copy a file in Explorer, or take a screenshot (for example with `Win Shift S`).
2. In Dossier, click an empty spot and press `Ctrl V`. The window **Add from the clipboard** opens with a preview and the
   file name. A screenshot gets a name such as *Pasted 2026-12-05 14.30.png*.
3. For one file, you can type a **Title** (*optional, the AI names it otherwise*) and **Tags**.
4. Click **Add to vault**. Message: *1 file added. The AI fills in the facts in a moment.* The new document opens.

If the same file is already in the vault, the existing document opens instead.

## Paste text

![Paste into Dossier: text with three choices](img/paste-text.png)
<!-- shot: [Personal] Personal vault, Home. Put this text on the clipboard: "Packing list for the Bangkok trip\n- passport\n- visa printout\n- hotel booking" and press Ctrl V outside any field (or dispatch window event 'dossier:paste' with {kind:'text', text:…}). Wait until the AI suggestion arrives ("AI pick" pill). Do not create; Cancel after. Light, 1280x800. -->

1. Copy some text (an email, a note, an address).
2. In Dossier, press `Ctrl V` outside a text field. The window **Paste into Dossier** opens with the text.
3. The local AI looks at it (*The local AI is looking at it…*, *AI suggestion…*) and proposes a choice, a title and
   tags. Its choice has a purple **AI pick** pill. Anything you change yourself is kept, even if the AI answers later.
4. Choose one:
   - **New page**: *Keep it as a note you can edit and link.* Type a **Title**, then click **Create page**. The page opens.
   - **Add to a page**: *Put it at the end of a page.* Search a page under **Page**, click it, then click **Add to page**.
     Message: *Added to "…".*
   - **Vault document**: *File it as a text document; the AI reads it.* Click **Add to vault**. A `.txt` document is
     made and opens.
5. Add **Tags** if you like. With **Add to a page**, the tags are added to that page.

With the AI off, Dossier picks by simple rules instead.

## Paste a Dossier link

If the text is a single Dossier link (`[[file:…|Title]]` or `[[page:…|Title]]`, for example from **Copy link**), the
window **Dossier link** shows its title and an **Open** button. Click **Open** to go to the document or page.

![The Dossier link window](img/paste-link.png)
<!-- shot: [Personal] Personal vault, Home. Open any document's preview, click Copy link, close the preview, click an empty area and press Ctrl V. The small "Dossier link" dialog with the title and Open. Light, 1280x800. -->

## Drag and drop

Drag one or more files from Explorer (or Finder) onto the Dossier window.

1. A dashed box says **Drop to add to the vault (encrypted)**.
2. Let go. Message: *N files added. They appear in the vault as soon as they are read.*
3. The Inbox opens. Dossier reads the files and adds them to the vault by itself.

## Copy from Dossier

- **Copy link** on a document (or `Ctrl C` with a document open in the list) copies `[[file:id|Title]]`. It pastes as a
  chip in a page, and as plain text in other apps.
- **Copy** on a recovery key or an access token copies a secret. Dossier warns you:
  *Windows may keep what you copy in clipboard history (Win+V) and, if clipboard sync is on, in the cloud.* (on a Mac:
  Universal Clipboard and clipboard managers; on Linux: clipboard managers). Dossier clears the
  clipboard 60 seconds later if it still holds that secret. Paste it right away.

Warning: To stop Windows from keeping copies, turn off **Clipboard history** and **Sync across devices** in Windows
Settings → System → Clipboard.
