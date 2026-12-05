# A phone companion: design note

Status: not built. Dossier has no phone app, and the README lists that as a limit. This note says how
one could work later without weakening what the desktop app promises. Nothing here is a commitment.

## What it is for

Reading, not managing. The cases that come up are "show my passport number at a counter", "send the
landlord a copy of my payslip" and "is my visa still valid?" while away from the PC. Importing, AI,
packs, the PDF editor and pages stay on the desktop.

So the companion is **read-only**: it never writes to the vault. That removes the hardest problem
(two writers on one SQLCipher index, see the in-use marker in `crates/core/src/lease.rs`) instead of
solving it.

## Same crypto, no new secrets

The phone uses the vault's existing scheme (`docs/SPEC.md` section 1): the passphrase or recovery key
unwraps the DEK from `vault.json` with Argon2id, the index is SQLCipher keyed from the DEK, and blobs are
XChaCha20-Poly1305 files named by a keyed BLAKE3 hash. The Rust core (`crates/core`) already compiles
off Windows; a phone build would reuse it through a thin binding (UniFFI or Tauri mobile) so there is one
implementation of the crypto, not two. No account, no server, no key escrow. The phone keeps the
unwrapped key in memory only while the app is in the foreground, and locks on background, as the
desktop locks on idle.

Argon2id with the desktop parameters (64 MiB) takes a few seconds on a mid-range phone; that is
acceptable for an unlock and should be measured before anything is promised.

## Two ways to get the data there

1. **File-based (first choice).** The user's sync app (OneDrive, Dropbox) already copies the vault
   folder, still encrypted. The phone opens that copy read-only: SQLite in `immutable=1` mode, no WAL,
   no lease written. It never writes, so it cannot corrupt the desktop's index and needs no marker. Risk:
   the phone may read a half-synced index; it should check the index opens and fall back to "the vault is
   syncing, try again" instead of showing partial data. Phone sync clients often download files on
   demand, so the app needs the whole folder (or a chosen subset of blobs) made available offline.
2. **Local network (later, optional).** The desktop app serves a read-only view on the LAN while
   unlocked, paired once by scanning a QR code that holds a one-time key; the session is end-to-end
   encrypted with that key, so the Wi-Fi network sees nothing. This reuses the delegation model of the
   MCP server (scoped, revocable, audited, out-of-scope documents look absent) and only works while the
   PC is on and unlocked. It adds a listening port on the LAN, which Dossier avoids today (MCP binds
   127.0.0.1 only), so it needs its own threat review before it is built.

A per-device **export pack** (an encrypted zip of chosen documents, its own passphrase) is a simpler third
option for travel: it needs no live connection and limits what the phone holds.

## What it must not do

- No cloud model and no network calls besides the optional paired LAN link. The AI stays on the desktop.
- No plaintext on the phone's storage: decrypted files are shown from memory; "Share" writes one file
  to the share sheet only when the user asks, as the desktop's export does.
- No writes to a synced vault folder.

## Open questions

- Which binding (UniFFI with native UI, or Tauri mobile with the same React views)?
- iOS and Android file-provider access to a OneDrive/Dropbox folder from a third-party app, offline.
- Images: the desktop decodes HEIC and renders PDFs with Windows APIs (`winrt.rs`); the phone would
  use the platform's own decoders.
- Measure Argon2id unlock time and memory on a low-end Android phone.
