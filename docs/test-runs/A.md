# A. Vault, lock and passphrase

Run 2026-12-05, `pnpm dev:app`, driven with the Tauri MCP server. Vaults in `tmp/test-vaults/` (Personal, Family).

| ID | Result | Note |
| --- | --- | --- |
| A1 | pass | First launch showed "Create a vault" with the "Moving from another PC?" link. |
| A2 | pass | 7-character passphrase: "Create encrypted vault" disabled, meter "Weak". |
| A3 | pass | Different repeat: "The passphrases are not the same.", no folder created. |
| A4 | pass | Empty name and a name of spaces: button disabled. |
| A5 | pass | Create "Clash" into `test-vaults/personal`: "a vault already exists in …", `vault.json` unchanged. |
| A6 | pass | `abcdefg` one red bar "Weak"; `orange river quiet lamp` four green bars "Strong". |
| A7 | pass | Key shown; Copy put the exact key on the clipboard and showed "Copied"; "Open my vault" disabled until the box is ticked. Print opened the WebView2 print preview, cancelled with `dialog.ps1 -Title "Print" -Cancel` (Throwaway vault, wave 5), via scripts/dialog.ps1. |
| A8 | pass | Footer Lock, workspace menu "Lock now" and Ctrl K "Lock the vault" each showed the lock screen; page text then held only the vault name, path and lock form. |
| A9 | pass | Wrong passphrase: "wrong passphrase or recovery key", field cleared, still locked. |
| A10 | pass | `vm94 8fsv v5pd …` (lower case, spaces) unlocked Personal. |
| A11 | pass | `AAAA-BBBB-…` refused with the same error. |
| A12 | pass | Lock screen lists Personal and Family; each unlock showed only its own documents (Personal 10 from tmp/fixtures, Family 9 from tmp/edge copies). |
| A13 | pass | "Open a vault…" → folder picker "Open a vault folder (it has vault.json)" → `tmp/l-restored/Personal` added to the lock screen (wave 5), via scripts/dialog.ps1. Earlier: `workspace_add` of a non-vault folder gives "no vault at …". |
| A14 | pass | In Family: wrong current → "wrong passphrase or recovery key"; new of 5 chars → Change disabled; mismatch → "The new passphrases are not the same."; correct → fields cleared. Then the old passphrase is refused, the recovery key and the new one unlock. Family passphrase set back to `green field tall door` afterwards. |
| A15 | pass | Settings → Lock after 5 minutes: saved (`workspaces.json` `auto_lock_minutes: 5`). Family left idle from 01:07:30; at 01:13:31 the lock screen was showing (observed, not shortened). Set back to 15 minutes. |
| A16 | pass | Locked: `http://dossier.localhost/doc/<id>/file` and `/thumb` answer 423 "locked" (200 while unlocked); MCP `tools/list` answers 503 "the Dossier vault is locked". |
