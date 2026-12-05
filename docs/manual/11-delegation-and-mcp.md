# 11. Delegation and MCP

Delegation lets an AI agent on your PC (for example Claude Code or Claude Desktop) use **part** of your vault. You give
the agent an access token. The token decides what the agent can see and do. Documents outside the token's scope do not
exist for the agent: it cannot list them, search them or read them.

Dossier talks to agents over **MCP** (Model Context Protocol). The MCP server listens only on your own PC
(`127.0.0.1`) and answers only while the vault is unlocked.

Click **Delegation** in the sidebar.

![The Delegation page with three tokens and agent activity](img/delegation.png)
<!-- shot: [Personal] Personal vault, Delegation page: the green "MCP server is on" card with the URL, the token list (at least one live token with tag pills, one Revoked and, if present, one Expired), and Agent activity below. Light, 1280x800. -->

With no tokens yet, the list explains: *No tokens yet. A token lets an agent (for example Claude) search and read only
the documents you allow, for example only #tax for your accountant's assistant.*

![Delegation before the first token](img/delegation-empty.png)
<!-- shot: [Empty] Empty vault, Delegation page: MCP card, "No tokens yet…" box and "No agent has used the vault yet." Light, 1280x800. -->

## The MCP server card

The card at the top says one of:

- **MCP server is on**, with its address, for example `http://127.0.0.1:47833/mcp`.
- **MCP server is off**: *Turn it on in Settings.* (see [chapter 13](13-settings.md#mcp-server-delegation)).
- **The MCP server could not start**, with the reason, for example *cannot listen on port 47833: …* (another program uses
  the port: pick another port in Settings).

*Only this PC can connect · It answers only while the vault is unlocked.*

## Create a token

1. Click **New access token**. The window **New access token** opens:
   *Choose what the agent can see. Documents outside this scope do not exist for it.*
2. **Who is it for**: a name you will recognise, for example *Claude – tax season*.
3. **Only documents with one of these tags**: type tags such as `tax`. Leave empty for no tag limit.
4. **Only these types**: pick types (hold `Ctrl` to pick several). Leave empty for no type limit.
5. **Read the files and their full text**:
   - Off (the default): **facts only**. The agent sees the type, dates, holder, number, tags, notes and extra
     properties. It cannot read the file, its text or its summary.
   - On: the agent can also read the full text and get the file itself.
6. **Change facts and tags**: lets the agent edit facts and add tags. *It can never delete documents or see other tokens.*
7. **Expires**: an end date. Leave empty for no end date. Past dates cannot be picked.
8. Click **Create token**.

With no tag and no type limit, an amber line warns: *No tag or type limit: the agent can see every document.*

When you set both tags and types, a document must match both: one of the tags **and** one of the types.

![The New access token window](img/delegation-new-token.png)
<!-- shot: [Personal] Personal vault, Delegation → New access token. Name "Claude – tax season", tag `tax` added, no type, both switches off, no expiry. Do not create. Light, 1280x800. -->

## Copy the token (shown only once)

![The token window with the setup snippets](img/delegation-token-created.png)
<!-- shot: [Shots] Shots vault (so no real-looking vault gets a token), Delegation → New access token, name "Test agent", tag `passport`, Create token. Capture "Token for Test agent" with the Token, Claude Code and JSON blocks. Click Done after. Light, 1280x800 (taller if cut). -->

The window **Token for …** says *Copy it now. It is shown only once; Dossier keeps only a hash.* It has three blocks,
each with a **Copy** button:

- **Token**: the secret itself.
- **Claude Code**: a ready command:

  ```
  claude mcp add --transport http dossier http://127.0.0.1:47833/mcp --header "Authorization: Bearer <token>"
  ```

- **Other MCP clients (JSON)**: settings to paste into the client's MCP configuration:

  ```json
  {
    "mcpServers": {
      "dossier": {
        "type": "http",
        "url": "http://127.0.0.1:47833/mcp",
        "headers": { "Authorization": "Bearer <token>" }
      }
    }
  }
  ```

Click **Copy** on the block you need, paste it into your agent's settings, then click **Done**.

Warning: The token is a secret. Windows may keep what you copy in clipboard history and in the cloud clipboard. Dossier
clears the clipboard 60 seconds after a copy if it still holds the token. Paste it right away.

## Connect an agent

**Claude Code:**

1. Open a terminal.
2. Paste the **Claude Code** command and press `Enter`.
3. Start Claude Code and ask, for example, *Which of my tax forms are from 2025?*

**Another MCP client:** add the JSON block to its MCP settings file (see the client's own help), then restart it.

The agent must run on the same PC. Dossier must be running, with the vault unlocked.

## What the agent can do

| Tool the agent sees | What it does | Needs |
| --- | --- | --- |
| `search_documents` | Search the documents in scope. Facts-only tokens search the facts only (title, type, holder, number, country, dates, tags), not the text. | Any token |
| `get_document` | The facts of one document: type, country, holder, number, dates, issuer, tags, notes, extra properties, file name and size. The summary only with file access. | Any token |
| `list_expiring` | Documents that expire within N days (90 by default), and expired ones. | Any token |
| `list_packs`, `check_pack` | The packs, and what is ready or missing in one (counting only documents in scope). | Any token |
| `read_document_text` | The full text read from a document. | **Read the files** |
| `get_document_file` | The stored file itself (up to 15 MB). | **Read the files** |
| `update_document` | Change facts of a document. | **Change facts and tags** |
| `add_tags` | Add tags to a document. | **Change facts and tags** |

An agent can never delete documents, see other tokens, see pages, or see documents outside its scope. When it asks for
a document outside its scope, the answer is *no document with id …*, the same as for a document that does not exist.

Note: Notes and extra properties count as facts. Do not write anything in a document's notes that a facts-only agent
must not see.

## The token list

Each token shows its name, its scope as pills (tags, types, **All documents**, **Files + text** or **Facts only**,
**Can edit**), its end date (**until 31 Dec 2026**) or a red **Expired …** pill, and when it was last used.

### Revoke a token

1. Click **Revoke** on its row. The row asks **Revoke for good?**
2. Click **Revoke** again, or **Keep** to cancel.

The row turns grey with a red **Revoked** pill. The agent's next call is refused.

Replacing the vault's data key (see [chapter 13](13-settings.md#replace-the-data-key)) revokes every token.

## Agent activity

**Agent activity** lists the last 30 agent calls: the token name, the tool, the document id, and how long ago.
Refused calls show their reason in red. If no agent has called yet: *No agent has used the vault yet.*

Every call is also in **Activity** (sidebar), with all your own changes.

## When an agent is refused

The agent gets *missing, invalid, expired or revoked token, or the vault is locked*. Check that:

- Dossier is running and the vault is unlocked.
- The token is not revoked or expired (see the list).
- The address and port match the **MCP server** card.

Calls from other computers, or from web pages, are always refused (*only local clients may connect*).
