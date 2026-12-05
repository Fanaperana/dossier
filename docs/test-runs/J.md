# J. Delegation (MCP)

Run 2026-12-05, Personal vault, MCP on 127.0.0.1:47833, calls with curl (JSON-RPC over HTTP).

| ID | Result | Note |
| --- | --- | --- |
| J1 | pass | Create is disabled without a name; tag scope #passport, "Read files" on, expiry 31 Dec 2026; token shown once with Token, Claude Code and JSON snippets. |
| J2 | pass | initialize says "tags #passport; files; read-only"; search "passport" returns the 2 passports; search "bank statement" returns 0; get_document / read_document_text on the bank statement id: "no document with id …"; list_expiring lists only passports; passport text readable. Bad token: -32002. |
| J3 | pass | Revoke in the list: next call "missing, invalid, expired or revoked token"; row shows "Revoked". |
| J4 | fixed | Token "Old helper" with expiry 1 Dec 2026 is refused (-32002). Fixed: the list showed it as "until 1 Dec 2026" like a live token; it now shows a red "Expired" pill, and the date picker no longer offers past dates (src/pages/delegation.tsx). |
| J5 | pass | Agent activity lists each call with tool name; refused reads in red with the reason. |
| J6 | pass | MCP switch off in Settings: nothing listens on 47833 (curl fails, netstat has no LISTENING). Turned back on. |

Open, minor: Revoke has no confirm step.
