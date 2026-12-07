# 8. Packs

A pack is a checklist for one form: a visa, a rental, a new bank account, a tax return. For each line, Dossier picks
the best document in your vault (still valid, new enough), shows what is missing, and exports the set as one PDF or a
zip.

Click **Packs** in the sidebar. The list of packs is on the left. Click a pack to check it.

![The Visa application pack, ready to send, with two optional lines missing](img/packs-visa.png)

![The same pack in dark mode](img/packs-visa-dark.png)

## Built-in packs

Six packs come with every vault. They are ordinary packs: you can change or delete them.

| Pack | Lines (optional ones in italics) |
| --- | --- |
| **Visa application** | Passport, valid 6+ months; *ID photo*; Proof of address (last 3 months); Bank statement (last 3 months); Proof of employment or income; *Travel or health insurance* |
| **Rental application** | Photo ID; Recent payslip; *Employment letter*; Bank statement (last 3 months); *Previous lease or landlord reference* |
| **Bank account / KYC** | Photo ID; Proof of address (last 3 months); *Tax ID / social security* |
| **US tax filing** | W-2 / 1099 forms; *Last year's return*; *Social security card*; Photo ID |
| **Thai visa extension** | Passport; Current visa / entry stamp; Proof of address (house registration or lease); Thai bank book, updated; *Marriage certificate* |
| **Driver's licence renewal** | Current licence; Passport or national ID; Proof of address; *Medical certificate* |

Note: The visa checklist is typical, not official. Check the embassy site for the exact list.

## Read a pack

Each pack in the list has its icon and colour. At the top of a pack: its icon, name and description, and **For …** when
the pack is for one person (see *For* below).

The card at the top says **Ready to send** (green) or **N required items need attention** (amber). The small bars show
each required line: green is ready, amber has a problem, grey is missing.

Each line shows:

- An icon and the line name, for example **Passport, valid 6+ months**. **Optional** lines have a grey pill. A line
  that needs more than one document shows how many are ready, for example **2/3**.
- A state pill when the line is not ready (see below).
- A grey line with what counts, in plain words: the accepted types (or *Anything that proves address*) and the rules
  (*valid 6+ months*, *issued in the last 3 months*).
- The line's note, with a note icon, if it has one (*Bring the original*).
- The problem in words, for example *66 days old; 30 days or newer needed*.
- On the right, the chosen document (or documents) with its expiry or issue date. Rest the mouse on it for a hover
  card. If nothing fits: *No matching document in the vault*. If the line needs more documents than the vault has:
  *1 more document needed*.

### Look at a document without leaving the pack

Click a chosen document's name. It opens in the side preview on the right, the same preview as in **All documents**
(file, details, text, related items, versions; its actions are in the preview's header). The pack stays on screen; the
pack list shrinks to icons while the preview is open (rest the mouse on an icon for the pack's name).

![A pack with the passport's side preview open and the pack list shrunk to icons](img/packs-preview.png)

- The document shown has a tinted (orange) box in the checklist.
- `J` or `↓` shows the next chosen document, `K` or `↑` the one before, in checklist order.
- Drag the preview's left edge to make it wider or narrower (double-click the edge for the normal width).
- `Esc` or **×** closes the preview.
- If you delete the document in the preview, the preview closes and the pack is checked again.

### States

| State | Meaning | Problem text |
| --- | --- | --- |
| **Ready** | The document meets every rule. | — |
| **Missing** | No document of an accepted type. | — |
| **Not enough** | The line needs several documents (for example 3 bank statements) and fewer meet the rules. | *2 of 3* (and why the others do not count) |
| **Expired** | The best document has expired. | *expired on 2019-06-01* |
| **Expires too soon** | Valid, but not for long enough. | *valid only 120 more days; 180 needed* |
| **Too old** | Issued too long ago. | *66 days old; 30 days or newer needed* |
| **Needs a date** | The line asks for a recent document, but this one has no issue date, so Dossier cannot tell its age. | *needs a date: add the issue date to show it is from the last 90 days* |

For **Needs a date**: click the document's name, fill in **Issued** in the preview with the date on the paper. The line
turns **Ready** if the date is recent enough.

### How Dossier picks

- When the pack is **For** one person, only documents whose holder is that person count.
- Documents without a problem come first.
- For lines that must stay valid (a passport), the one valid the longest wins.
- For other lines, the most recently issued wins.
- A line that needs N documents takes the best N.
- **Travel or health insurance** accepts only insurance that mentions travel or health, so a home insurance policy is not
  picked.

### Choose another document

If more than one document fits, a small up-down arrow button (*Choose another document*) shows next to the chosen one
(on a line with several documents: next to the first one).

1. Click it. A list of up to 8 fitting documents opens.
2. Pick one. The line checks it again, and the document you picked opens in the side preview.

Your choice stays when you switch packs. To let Dossier pick again, click the **x** (*Let Dossier choose again*).

## Export a pack

1. Click **One PDF** (all chosen documents merged, in pack order) or **Zip** (the original files, numbered, for example
   *01 Passport, valid 6+ months - …*). A line with several documents exports all of them, best first, named
   *… Bank statements (1) - …*, *… Bank statements (2) - …*.
2. Choose where to save and click **Save**.
3. A message says, for example, *Exported 4 documents (5 pages) in 0.0 s to …*, and lists any file that was skipped
   and why.

The buttons are grey while no line has a document.

Warning: *Exports are decrypted copies at a place you choose. Delete them after you send them.*

Note: In **One PDF**, Word and Excel files become plain text pages and password-protected PDFs are skipped. Use
**Zip** to send the original files.

## Edit a pack

Open the pack and click **Edit**. The pack editor fills the window: the form on the left, a **Live check** on the
right.

![The pack editor: the passport item open with its presets and How many, the live check on the right](img/packs-editor.png)

### The pack

- **Icon**: click the big icon left of the name. Pick one of 16 icons or an emoji, and a colour. The pack list and the
  pack page show it.
- **Name** and **description**: click and type.
- **For**: the person the pack is for. Click **Anyone** and pick a holder found on your documents, or type a name and
  pick *Use "…"*. Only that person's documents count. Names match loosely: case, commas and word order do not matter
  (*SAMPLE, Jane* is *Jane Sample*), and a name of two or more words also matches a longer one (*Jane Sample* matches
  *Jane Marie Sample*). A document with no holder does not count for such a pack: add the holder on the document.
  Pick *Anyone* to count everyone's documents again.

### Items

Each item is a card. A closed card shows its name and one line in plain words, for example *Passport or National ID
card · valid 6+ months · optional*, and its state from the live check. Click the card (or the arrow) to open it.
**Expand all** / **Collapse all** is above the list.

- **Move**: drag the grip (six dots) left of the card; a line shows where it lands. Or press `Alt+↑` / `Alt+↓` while
  the card has the keyboard focus.
- **Duplicate** and **Delete**: the two buttons at the right of the card (they show when the mouse is on it). After a
  delete, *Removed "…". Undo* shows next to **Add item** for 8 seconds.
- **Add item**: pick a start: **Photo ID**, **Proof of address**, **Bank statements** (3, last 3 months),
  **Payslips** (3, last 3 months), **Tax return**, **Insurance**, or **Custom** (empty). Change anything after.

An open card has:

- **Name**: what the form asks for.
- **Accepts**: **These types** (click **Choose types**, search, click types to add or remove them; the types show as
  chips in their group colour, the **x** on a chip removes it) or **Anything that proves…** (identity, address,
  income, status, education, ownership, nationality).
- **How many**: `−` / `+`. With 3, the 3 best documents are picked; fewer is **Not enough** (*2 of 3*).
- **Must stay valid for**: **No rule**, **Not expired** (valid today is enough), **1 month**, **3 months**,
  **6 months**, **1 year**, or **Custom** (a number and days, weeks, months or years).
- **Issued within the last**: **No rule**, **30 days**, **3 months**, **6 months**, **1 year**, or **Custom**. A
  document without an issue date does not count.
- **Optional**: an optional item does not stop the pack from being ready.
- **Note**: shown under the item in the pack, for example *Bring the original*.
- **More rules** (a dot shows when one is set):
  - **Tagged with**: one of these tags must be on the document.
  - **Mentions a word**: whole words; one must be in the document's title, tags, summary or text (*travel* matches
    *travel insurance*, not *travelling*).
  - **From country**: only documents from this country.

Dossier stores the rules in days: a month is 30 days and a year 365.

### Live check

The right side checks the pack with your unsaved changes, with the same rules as the pack page: for each item, the
documents it would pick, the state and the problem. It updates a moment after each change. Click an item there to open
its card. Nothing is saved until you click **Save**.

### Save or leave

- **Save**: saves and goes back to the pack. `Ctrl+S` saves and stays in the editor. **Save** is grey while the pack
  has no name or an item has no name.
- **Save as a copy**: saves your changes as a new pack named *… (copy)* and leaves the original as it was.
- **Delete pack**: click once, the button asks **Delete for good?**, click again to delete.
- **Cancel** or the back arrow: goes back to the pack. With unsaved changes, Dossier asks first: **Save**, **Discard**
  or **Cancel**. Leaving by the sidebar, locking or closing the window asks the same.

Built-in packs are edited in place: **Save** changes the built-in pack itself. To keep the original, use **Save as a
copy**.

## Make a new pack

1. Click **+** (*New pack*) next to **Packs** at the top of the list. The editor opens as **New pack**.
2. Type a name (for example *Schengen visa*), pick an icon, and if the pack is for one person, set **For**.
3. Click **Add item** for each document the form asks for, and fill it in as above. Watch the live check.
4. Click **Save**.

## Packs on Home

Home lists up to six packs with their bars and how many required lines are ready (**3/5**). Click one to open it.
