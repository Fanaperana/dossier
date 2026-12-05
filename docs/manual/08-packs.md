# 8. Packs

A pack is a checklist for one form: a visa, a rental, a new bank account, a tax return. For each line, Dossier picks
the best document in your vault (still valid, new enough), shows what is missing, and exports the set as one PDF or a
zip.

Click **Packs** in the sidebar. The list of packs is on the left. Click a pack to check it.

![The Visa application pack with ready, too old and missing lines](img/packs-visa.png)
<!-- shot: [Personal] Personal vault, Packs, click "Visa application". Summary card, the bars, One PDF / Zip, and all item rows visible. Light, 1280x800. -->

![The same pack in dark mode](img/packs-visa-dark.png)
<!-- shot: [Personal] Same as packs-visa.png in dark theme. Dark, 1280x800. -->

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

The card at the top says **Ready to send** (green) or **N required items need attention** (amber). The small bars show
each required line: green is ready, amber has a problem, grey is missing.

Each line shows:

- An icon and the line name, for example **Passport, valid 6+ months**. **Optional** lines have a grey pill.
- A state pill when the line is not ready (see below).
- A grey line with what counts: the accepted types (or *anything that proves address*) and the rules (*valid 180+ more
  days*, *issued within 90 days*).
- A note, if the line has one (*Most countries ask for 6 months of validity after arrival.*).
- The problem in words, for example *66 days old; 30 days or newer needed*.
- On the right, the chosen document with its expiry or issue date. Click the name to open it; rest the mouse on it for a
  hover card. If nothing fits: *No matching document in the vault*.

### States

| State | Meaning | Problem text |
| --- | --- | --- |
| **Ready** | The document meets every rule. | — |
| **Missing** | No document of an accepted type. | — |
| **Expired** | The best document has expired. | *expired on 2019-06-01* |
| **Expires too soon** | Valid, but not for long enough. | *valid only 120 more days; 180 needed* |
| **Too old** | Issued too long ago. | *66 days old; 30 days or newer needed* |
| **Needs a date** | The line asks for a recent document, but this one has no issue date, so Dossier cannot tell its age. | *needs a date: add the issue date to show it is from the last 90 days* |

For **Needs a date**: open the document (click its name), fill in **Issued** with the date on the paper, and come back.
The line turns **Ready** if the date is recent enough.

### How Dossier picks

- Documents without a problem come first.
- For lines that must stay valid (a passport), the one valid the longest wins.
- For other lines, the most recently issued wins.
- **Travel or health insurance** accepts only insurance that mentions travel or health, so a home insurance policy is not
  picked.

### Choose another document

If more than one document fits, a small up-down arrow button (*Choose another document*) shows next to the chosen one.

1. Click it. A list of up to 8 fitting documents opens.
2. Pick one. The line checks it again.

Your choice stays when you switch packs. To let Dossier pick again, click the **x** (*Let Dossier choose again*).

## Export a pack

1. Click **One PDF** (all chosen documents merged, in pack order) or **Zip** (the original files, numbered, for example
   *01 Passport, valid 6+ months - …*).
2. Choose where to save and click **Save**.
3. A message says, for example, *Exported 4 documents (5 pages) in 0.0 s to …*, and lists any file that was skipped
   and why.

The buttons are grey while no line has a document.

Warning: *Exports are decrypted copies at a place you choose. Delete them after you send them.*

Note: In **One PDF**, Word and Excel files become plain text pages and password-protected PDFs are skipped. Use
**Zip** to send the original files.

## Edit a pack

1. Open the pack and click **Edit**. The window **Edit Visa application** opens.
2. Change **Name** and **Description**.
3. For each line:
   - The line name (*What the form asks for*).
   - **Optional**: an optional line does not stop the pack from being ready.
   - **Accepted types**: pick one or more types (hold `Ctrl` to pick several).
   - **Or anything that proves**: used when no type is picked: identity, address, income, status, education,
     ownership or nationality.
   - **Must stay valid (days)**: how many more days the document must be valid. `0` means only "not expired".
     Empty means no rule.
   - **Issued within (days)**: how recent the document must be. Empty means no rule.
   - The bin icon removes the line.
4. Click **Add item** to add a line.
5. Click **Save**. The pack is checked again.

![The pack editor](img/packs-editor.png)
<!-- shot: [Personal] Personal vault, Packs → Visa application → Edit. The dialog "Edit Visa application" with the first two items visible. Do not save. Light, 1280x800 (or taller if the dialog is cut). -->

**Save** is grey while the pack has no name or a line has no name.

Other buttons in the editor:

- **Save as a copy**: saves your changes as a new pack named *… (copy)* and leaves the original as it was.
- **Delete pack**: click once, the button asks **Delete for good?**, click again to delete.
- **Cancel**: closes without saving.

## Make a new pack

1. Click **+** (*New pack*) next to **Packs** at the top of the list. The window **New pack** opens.
2. Type a name (for example *Schengen visa*) and a description.
3. Click **Add item** for each document the form asks for, and fill it in as above.
4. Click **Save**.

## Packs on Home

Home lists up to six packs with their bars and how many required lines are ready (**3/5**). Click one to open it.
