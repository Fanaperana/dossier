# Dossier: brief

## Goal

Find any personal document in seconds, from any country, and hand over a ready set of files when a form asks for them.

## User

One person (the owner) with IDs, tax papers, licences, bills and certificates from several countries (for example US and Thailand). The files are photos, scans, PDFs and Office files, spread over several drives.

## Problem

The files are hard to find, duplicated, badly named, and some are expired. Each new form costs a search, or a new scan of a document that already exists.

## What it does

1. **Sweep**: scan chosen folders or drives for photos, PDFs and Office files. Skip system and code folders.
2. **Read**: get text with Windows OCR and PDF and Office text extraction. A local vision model reads photos and scripts that OCR misses.
3. **Understand**: a local model (Ollama) gives the type, country, holder, number, issue date, expiry date and tags. Nothing goes to the cloud.
4. **Review**: found files go to an Inbox. One key adds a file to the vault or ignores it. The original is never changed.
5. **Vault**: an encrypted copy of each file is stored (XChaCha20-Poly1305, key from Argon2id). The index uses SQLCipher. A recovery key is shown once.
6. **Find**: keyword and semantic search, tags, filters by type, country and status, and expiry warnings.
7. **Packs**: a checklist for a form (visa, rental, tax, bank KYC). It shows what you have and what is missing, then exports one merged PDF or a zip.
8. **Delegate**: an MCP server on localhost. Each token is limited to some tags or types, read or write rights, and an end date. An agent can use some documents and see no others.
9. **Workspaces**: several vaults (Personal, Family, Business), each with its own key.

## Limits

- Local only. No network calls except to Ollama on localhost.
- Windows first (WinRT OCR and PDF rendering). Other platforms are later.
- Plaintext never goes to disk, except in an export that you start.
- A locked vault shows nothing and serves nothing over MCP.

## Done when

- On this PC, a sweep of a test folder (US passport, Thai ID, driver's licence, W-2, bank statement, utility bill, duplicates, junk photos) finds the documents, skips the junk, and fills in type, country and expiry correctly for at least 80% of them.
- A search for "proof of address" shows the newest bill or statement first.
- A "Visa application" pack exports one PDF in under 5 s.
- An MCP token limited to `#tax` cannot list or read a passport.
- Lock, then unlock with the passphrase and with the recovery key, both work. The vault files on disk hold no readable text.
- Core tests, clippy `-D warnings` and a typecheck pass. The README is tested in a fresh clone.

## Stack

Rust core (`crates/core`), MCP server (`crates/mcp`), Tauri v2 shell, and React 19 + Tailwind 4 in the SparseCore Runbook look. pnpm.

## One metric

Time from "I need my proof of address" to the file in your hand: below 10 s.

## Wave 2 (2026-12-05)

Asked: dark mode everywhere, preview in a side panel, grid and hover card, tags that bring up related items, AI that organizes and finds, a PDF editor (and Word documents), Notion-like pages with `[[file:..]]` / `[[page:..]]` links and AI writing, and a smart clipboard.

Done when (measured in README "Tests and measurements"):

- Every screen works in dark mode; a one-click toggle in the sidebar.
- Hover a document name in a table, card, pack, page or answer: picture and key facts show.
- A document's Related tab lists pages that mention it and items with shared tags or holder, with the reason.
- A page can link documents and pages with `[[`, shows them as chips, and lists backlinks.
- Ask Dossier answers 5 test questions right.
- Fill from my vault fills a fake visa form for one person, in the form's date format.
- Paste of a screenshot, a file or text gives a working action (vault or page).
- A redacted PDF page holds no text after save; every save keeps a version.
