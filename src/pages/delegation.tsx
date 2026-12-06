import { Bot, CircleAlert, KeyRound, Plus, ShieldCheck, ShieldOff } from 'lucide-react';
import { useEffect, useState } from 'react';
import { CLIPBOARD_KEEPS, CopySecretButton } from '@/components/secret';
import { TagInput } from '@/components/tag-input';
import { Button, Dialog, Field, Input, Pill, SectionLabel, Switch, TagPill, Tip } from '@/components/ui';
import { api, type AuditEntry, type McpInfo, type Scope, type TokenInfo } from '@/lib/api';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, daysUntil, message, modKey, relative } from '@/lib/utils';

/** A block that holds the token: Copy clears the clipboard after 60 s (`copySecret`). */
function CopyBlock({ label, text }: { label: string; text: string }) {
  return (
    <div>
      <div className="mb-1 flex items-center text-[12px] font-medium text-muted-foreground">
        <span className="flex-1">{label}</span>
        <CopySecretButton small text={text} />
      </div>
      <pre className="overflow-x-auto whitespace-pre-wrap break-all rounded-md border border-border bg-code p-2.5 font-mono text-[11.5px] leading-relaxed">{text}</pre>
    </div>
  );
}

export function DelegationPage() {
  const { version, type } = useApp();
  const [tokens, setTokens] = useState<TokenInfo[]>([]);
  const [mcp, setMcp] = useState<McpInfo | null>(null);
  const [log, setLog] = useState<AuditEntry[]>([]);
  const [creating, setCreating] = useState(false);
  const [secret, setSecret] = useState<{ name: string; token: string } | null>(null);
  /** The token whose Revoke was clicked once: it asks "Revoke for good?" before it acts. */
  const [revoking, setRevoking] = useState<string | null>(null);
  const toast = useToast();

  const load = () => {
    void api.tokens().then(setTokens);
    void api.mcpInfo().then(setMcp);
    void api.audit(300).then((a) => setLog(a.filter((e) => e.actor.startsWith('agent:')).slice(0, 30)));
  };
  useEffect(load, [version]);

  const scopeView = (s: Scope) => (
    <span className="flex flex-wrap items-center gap-1">
      {!s.tags_any.length && !s.types_any.length && <Pill tone="amber">All documents</Pill>}
      {s.tags_any.map((t) => (
        <TagPill key={t} tag={t} />
      ))}
      {s.types_any.map((t) => (
        <Pill key={t} tone="blue">{type(t)?.label ?? t}</Pill>
      ))}
      <Pill tone={s.read_files ? 'purple' : 'gray'}>{s.read_files ? 'Files + text' : 'Facts only'}</Pill>
      {s.write && <Pill tone="red">Can edit</Pill>}
    </span>
  );

  return (
    <div className="h-full overflow-y-auto">
      <header className="flex h-12 items-center gap-3 border-b border-border px-6">
        <h1 className="font-heading text-[14px] font-bold">Delegation</h1>
        <span className="text-[12px] text-faint">Let an AI agent use part of your vault through MCP</span>
        <Button size="md" variant="primary" className="ml-auto" onClick={() => setCreating(true)}>
          <Plus /> New access token
        </Button>
      </header>
      <div className="mx-auto max-w-[920px] space-y-8 px-8 py-6">
        <div className="flex items-center gap-3 rounded-lg border border-border bg-card p-3">
          {mcp?.error ? <CircleAlert className="size-5 text-red" /> : mcp?.enabled ? <ShieldCheck className="size-5 text-green" /> : <ShieldOff className="size-5 text-faint" />}
          <div className="min-w-0 flex-1">
            <div className="text-[13px] font-medium">{mcp?.error ? 'The MCP server could not start' : mcp?.enabled ? 'MCP server is on' : 'MCP server is off'}</div>
            <div className="text-[12px] text-muted-foreground">
              {mcp?.error ?? (mcp?.enabled ? <span className="font-mono">{mcp.url}</span> : 'Turn it on in Settings.')} · Only this PC can connect · It answers only while the vault is unlocked.
            </div>
          </div>
        </div>

        <section>
          <SectionLabel>Access tokens</SectionLabel>
          {tokens.length === 0 ? (
            <div className="rounded-lg border border-dashed border-border p-6 text-center text-[13px] text-muted-foreground">
              No tokens yet. A token lets an agent (for example Claude) search and read only the documents you allow, for example only <TagPill tag="tax" /> for your accountant's assistant.
            </div>
          ) : (
            <div className="overflow-hidden rounded-lg border border-border">
              {tokens.map((t) => (
                <div key={t.id} className={cn('flex items-center gap-3 border-b border-border/70 px-3 py-2.5 text-[13px] last:border-0', t.revoked && 'opacity-50')}>
                  <KeyRound className="size-4 shrink-0 text-muted-foreground" />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2 font-medium">
                      {t.name}
                      {t.revoked && <Pill tone="red">Revoked</Pill>}
                      {!t.revoked && t.expires_at && ((daysUntil(t.expires_at) ?? 0) < 0 ? <Pill tone="red">Expired {day(t.expires_at)}</Pill> : <span className="text-[11.5px] font-normal text-faint">until {day(t.expires_at)}</span>)}
                    </div>
                    <div className="mt-1">{scopeView(t.scope)}</div>
                  </div>
                  <span className="text-[12px] text-faint">{t.last_used ? `used ${relative(t.last_used)}` : 'never used'}</span>
                  {t.revoked && (
                    <Tip label="Delete it from this list. Activity keeps its history.">
                      <Button
                        onClick={async () => {
                          try {
                            await api.apply({ op: 'remove_token', id: t.id });
                          } catch (e) {
                            toast(message(e), 'error');
                          }
                          load();
                        }}
                      >
                        Remove
                      </Button>
                    </Tip>
                  )}
                  {!t.revoked && revoking !== t.id && (
                    <Button variant="danger" onClick={() => setRevoking(t.id)}>
                      Revoke
                    </Button>
                  )}
                  {!t.revoked && revoking === t.id && (
                    <span className="flex items-center gap-1.5">
                      <span className="text-[12px] font-medium text-red">Revoke for good?</span>
                      <Button autoFocus onClick={() => setRevoking(null)}>
                        Keep
                      </Button>
                      <Button
                        variant="danger"
                        onClick={async () => {
                          try {
                            await api.apply({ op: 'revoke_token', id: t.id });
                          } catch (e) {
                            toast(message(e), 'error');
                          }
                          setRevoking(null);
                          load();
                        }}
                      >
                        Revoke
                      </Button>
                    </span>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>

        <section>
          <SectionLabel>Agent activity</SectionLabel>
          {log.length === 0 ? (
            <div className="text-[12.5px] text-faint">No agent has used the vault yet.</div>
          ) : (
            <div className="overflow-hidden rounded-lg border border-border">
              {log.map((e) => (
                <div key={e.id} className="flex h-8 items-center gap-3 border-b border-border/70 px-3 text-[12.5px] last:border-0">
                  <Bot className="size-3.5 text-purple" />
                  <span className="w-40 truncate text-muted-foreground">{e.actor.replace('agent:', '')}</span>
                  <span className="font-mono text-[11.5px]">{e.action.replace('mcp.', '')}</span>
                  <span className={cn('min-w-0 flex-1 truncate text-faint', e.detail && 'text-red')}>{e.detail ?? e.target ?? ''}</span>
                  <span className="text-faint">{relative(e.at)}</span>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      {creating && (
        <CreateToken
          onClose={() => setCreating(false)}
          onCreated={(name, token) => {
            setCreating(false);
            setSecret({ name, token });
            load();
          }}
        />
      )}
      {secret && mcp && (
        <Dialog open onOpenChange={(o) => !o && setSecret(null)} title={`Token for ${secret.name}`} description="Copy it now. It is shown only once; Dossier keeps only a hash." width={640}>
          <div className="space-y-3">
            <CopyBlock label="Token" text={secret.token} />
            <CopyBlock label="Claude Code" text={`claude mcp add --transport http dossier ${mcp.url} --header "Authorization: Bearer ${secret.token}"`} />
            <CopyBlock
              label="Other MCP clients (JSON)"
              text={JSON.stringify({ mcpServers: { dossier: { type: 'http', url: mcp.url, headers: { Authorization: `Bearer ${secret.token}` } } } }, null, 2)}
            />
            <p className="text-[11.5px] text-faint">{CLIPBOARD_KEEPS} Dossier clears the clipboard 60 s after a copy if it still holds the token: paste it into your agent's settings now.</p>
            <div className="flex justify-end">
              <Button variant="primary" onClick={() => setSecret(null)}>
                Done
              </Button>
            </div>
          </div>
        </Dialog>
      )}
    </div>
  );
}

function CreateToken({ onClose, onCreated }: { onClose(): void; onCreated(name: string, token: string): void }) {
  const { meta } = useApp();
  const toast = useToast();
  const [name, setName] = useState('');
  const [scope, setScope] = useState<Scope>({ tags_any: [], types_any: [], read_files: false, write: false });
  const [expires, setExpires] = useState('');
  const everything = !scope.tags_any.length && !scope.types_any.length;
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()} title="New access token" description="Choose what the agent can see. Documents outside this scope do not exist for it." width={560}>
      <div className="space-y-3">
        <Field label="Who is it for">
          <Input autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder="Claude – tax season" />
        </Field>
        <Field label="Only documents with one of these tags" hint="Leave empty for no tag limit.">
          <div className="rounded-md border border-input bg-card px-1">
            <TagInput value={scope.tags_any} onChange={(t) => setScope({ ...scope, tags_any: t })} placeholder="tax, income…" />
          </div>
        </Field>
        <Field label="Only these types" hint={`${modKey}-click to choose several. Leave empty for no type limit.`}>
          <select multiple value={scope.types_any} onChange={(e) => setScope({ ...scope, types_any: [...e.target.selectedOptions].map((o) => o.value) })} className="h-28 w-full rounded-md border border-input bg-card text-[12.5px]">
            {meta.doc_types.map((t) => (
              <option key={t.id} value={t.id}>{t.group} · {t.label}</option>
            ))}
          </select>
        </Field>
        <div className="space-y-2 rounded-md border border-border p-3 text-[13px]">
          <label className="flex items-center gap-3">
            <Switch checked={scope.read_files} onChange={(v) => setScope({ ...scope, read_files: v })} label="Read files" />
            <span className="flex-1">Read the files and their full text<span className="block text-[11.5px] text-faint">Off: the agent sees facts only (type, dates, holder, number, tags).</span></span>
          </label>
          <label className="flex items-center gap-3">
            <Switch checked={scope.write} onChange={(v) => setScope({ ...scope, write: v })} label="Edit" />
            <span className="flex-1">Change facts and tags<span className="block text-[11.5px] text-faint">It can never delete documents or see other tokens.</span></span>
          </label>
        </div>
        <Field label="Expires" hint="Leave empty for no end date. You can revoke it at any time.">
          <Input type="date" min={new Date().toLocaleDateString('sv')} value={expires} onChange={(e) => setExpires(e.target.value)} />
        </Field>
        {everything && <div className="flex items-center gap-2 rounded-md bg-amber-soft px-3 py-2 text-[12.5px] text-amber"><CircleAlert className="size-4" /> No tag or type limit: the agent can see every document.</div>}
        <div className="flex justify-end gap-2 border-t border-border pt-3">
          <Button onClick={onClose}>Cancel</Button>
          <Button
            variant="primary"
            disabled={!name.trim()}
            onClick={async () => {
              try {
                const out = await api.apply({ op: 'create_token', name, scope, expires_at: expires || null });
                onCreated(name, String(out.token));
              } catch (e) {
                toast(message(e), 'error');
              }
            }}
          >
            Create token
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
