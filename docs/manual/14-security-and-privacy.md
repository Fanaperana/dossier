# 14. Security and privacy

This chapter says, in plain words, what Dossier protects, how, and where the limits are.

## What stays on your PC

Everything. Dossier has no account, no cloud and no server of its own.

- The local AI runs in Ollama on your PC. Dossier refuses any AI address that is not on this PC
  (`127.0.0.1` or `localhost`).
- The MCP server for agents listens only on this PC and refuses calls from other computers and from web pages.
- Dossier does not send usage data anywhere.

The only times files leave the vault decrypted are when **you** export or save a copy, or when an agent you gave a token
with **Read the files** asks for a file.

## What is encrypted

| What | How |
| --- | --- |
| Your files, their thumbnails and preview images | Each in its own encrypted file (XChaCha20-Poly1305). File names on disk are random-looking codes, not your file names. |
| The index: facts, text read from files, tags, pages, packs, tokens, the activity log | An encrypted database (SQLCipher). |
| The key that encrypts all this (the data key) | Stored twice: locked with your passphrase and locked with your recovery key (Argon2id, 64 MiB, 3 passes). |
| Backups (`.dossier` files) | A copy of the encrypted vault, never decrypted. |

On a test vault, a search of the vault folder for names and numbers from the documents found nothing.

## What is not encrypted

- **Exports** you make (One PDF, Zip, Save a copy, Export as Word, Export a decrypted copy). They are plain files at the
  place you choose. Delete them after use.
- **Your original files** on your drives. Dossier never changes, moves or deletes them. If you want them gone, delete them
  yourself after you added them to the vault.
- **The vault name and folder**, shown on the lock screen.
- **The in-use marker** (`in-use.json`) in the vault folder while it is open. It holds a scrambled code for the PC, a
  process number and a time. No names, no paths, no document data.

## When the vault is locked

A locked vault shows nothing and serves nothing. The window shows only the lock screen. Agents get the same answer as for a
wrong token, so they cannot even tell whether the vault exists. Passwords you typed for protected PDFs are forgotten.

The vault locks itself after 15 idle minutes (you can change this; see [chapter 13](13-settings.md#lock-after)).

## While the vault is unlocked

Decrypted files go from memory straight to the window. They are not written to disk, except when you export or save a
copy.

## Passphrase, recovery key and data key

- Nobody can reset your passphrase. Not the makers of Dossier, not anyone else.
- The recovery key is the only other way in. Keep it on paper, away from the PC.
- **Copy** on a recovery key or a token goes through the clipboard. Windows may keep it in clipboard history (`Win+V`) and,
  with sync on, in the cloud. Dossier clears the clipboard 60 seconds later if it still holds the secret.
- **Print** goes through the print queue, which can keep a copy until the page prints.
- Changing the passphrase keeps the same data key. An old backup still opens with the old passphrase. To shut out an old
  passphrase or a seen recovery key completely, replace the data key ([chapter 13](13-settings.md#replace-the-data-key)),
  then make a new backup and delete old ones.

## The AI

- The AI can be wrong. Dossier drops dates, numbers and countries the file does not show, and Ask Dossier marks values it
  could not find in the documents (*Check this in the document*). Still, check important values in the document itself.
- Values you type are never overwritten by a new AI run.
- Photos with no text are skipped without AI, and Dossier keeps no thumbnail of skipped or non-document files.

## Agents (delegation)

- A token sees only the documents in its scope. Others do not exist for it.
- A facts-only token cannot read files, their text or their summaries. It does see notes and extra properties.
- No token can delete documents or see other tokens.
- Every agent call is written to the activity log.
- The token itself is shown once; Dossier keeps only a hash of it.

## Limits, honestly

- Dossier protects the vault on disk and in backups. It cannot protect you from malware already running on your PC while
  the vault is unlocked, or from someone who watches you type your passphrase.
- A synced vault folder used on two PCs at once can be damaged. Dossier warns you (see
  [chapter 2](02-lock-unlock-and-recovery.md#a-vault-open-on-another-pc)), but it does not sync.
- A redaction in the PDF editor removes the text from the saved file, but **Save** keeps the old file as a version inside
  the vault. Use **Save as new** and delete the original if the text must leave the vault too.
- Exports are plain files. Anyone with access to your PC can open them.
- The test documents used to measure the AI are clean, fake renders. Real phone photos (blur, glare, folds) give worse
  results. Every value can be corrected.
