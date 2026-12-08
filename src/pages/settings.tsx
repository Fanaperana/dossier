import { CircleAlert, CircleCheck, LoaderCircle, Monitor, Moon, Sun } from 'lucide-react';
import { DicewarePicker } from '@/components/diceware';
import { useEffect, useState, type ReactNode } from 'react';
import { BackupCard } from '@/components/backup';
import { RecoveryKeyBox } from '@/components/secret';
import { Button, Dialog, Field, Input, Pill, Select, Switch } from '@/components/ui';
import { api, type AiBackend, type AiConfig, type AiStatus, type AppSettings, type AuditEntry, type ModelsView } from '@/lib/api';
import { useApp } from '@/lib/store';
import { setTheme, storedTheme, type Theme } from '@/lib/theme';
import { useToast } from '@/lib/toast';
import { bytes, cn, day, message, modKey, platform, plural, relative } from '@/lib/utils';

function Card({ title, description, children }: { title: string; description?: ReactNode; children: ReactNode }) {
  return (
    <section className="rounded-lg border border-border bg-card">
      <div className="border-b border-border px-4 py-3">
        <h2 className="font-heading text-[13px] font-bold">{title}</h2>
        {description && <p className="mt-0.5 text-[12.5px] text-muted-foreground">{description}</p>}
      </div>
      <div className="space-y-3 p-4">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className="flex items-center gap-4">
      <div className="min-w-0 flex-1">
        <div className="text-[13px]">{label}</div>
        {hint && <div className="text-[12px] text-faint">{hint}</div>}
      </div>
      {children}
    </div>
  );
}

function ModelState({ ok, name }: { ok: boolean | undefined; name: string }) {
  if (ok === undefined) return null;
  return ok ? (
    <Pill tone="green" icon={CircleCheck}>installed</Pill>
  ) : (
    <span className="flex items-center gap-1.5">
      <Pill tone="amber" icon={CircleAlert}>missing</Pill>
      <code className="rounded bg-code px-1 font-mono text-[11px]">ollama pull {name}</code>
    </span>
  );
}

export function SettingsPage() {
  const { info, meta } = useApp();
  const toast = useToast();
  const [ai, setAi] = useState<AiConfig | null>(null);
  const [app, setApp] = useState<AppSettings | null>(null);
  const [autoImport, setAutoImport] = useState(false);
  const [watch, setWatch] = useState(false);
  const [lastBackup, setLastBackup] = useState<string | null>(null);
  const [disk, setDisk] = useState(info.disk_bytes);
  useEffect(() => void api.lockState().then((l) => l.info && setDisk(l.info.disk_bytes)), []);
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [models, setModels] = useState<ModelsView | null>(null);
  const [checking, setChecking] = useState(false);
  const [theme, setThemeState] = useState<Theme>(storedTheme());
  const [pw, setPw] = useState({ current: '', next: '', again: '' });
  const [pwBusy, setPwBusy] = useState(false);
  const [rotate, setRotate] = useState(false);
  const [newKey, setNewKey] = useState<string | null>(null);
  const [askClose, setAskClose] = useState(false);
  const closeNewKey = () => {
    setAskClose(false);
    setNewKey(null);
  };

  const check = async () => {
    setChecking(true);
    try {
      setStatus(await api.aiStatus());
      setModels(await api.aiModels());
    } finally {
      setChecking(false);
    }
  };
  useEffect(() => {
    void api.settings().then((s) => {
      setAi(s.ai);
      setApp(s.app);
      setAutoImport(s.auto_import);
      setWatch(s.watch);
      setLastBackup(s.last_backup);
    });
    void check();
  }, []);

  const saveAi = async (next: AiConfig) => {
    setAi(next);
    try {
      await api.setAi(next);
      void check();
    } catch (e) {
      toast(message(e), 'error');
      void api.settings().then((s) => setAi(s.ai));
    }
  };
  const saveApp = async (next: AppSettings) => {
    if (!Number.isInteger(next.mcp_port) || next.mcp_port < 1024 || next.mcp_port > 65535) {
      toast('The port must be a whole number from 1024 to 65535.', 'error');
      void api.settings().then((s) => setApp(s.app));
      return;
    }
    setApp(next);
    try {
      await api.setApp(next);
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  const hasThai = meta.ocr_languages.some((l) => l.startsWith('th'));

  return (
    <div className="h-full overflow-y-auto">
      <header className="flex h-12 items-center border-b border-border px-6">
        <h1 className="font-heading text-[14px] font-bold">Settings</h1>
      </header>
      <div className="mx-auto max-w-[760px] space-y-5 px-8 py-6">
        {ai && (
          <Card title="Local AI" description="The AI on this PC reads each file and fills in type, country, holder, dates and tags. Documents are never sent anywhere else.">
            <Row label="Use local AI" hint="Off: files are sorted by keywords only.">
              <Switch checked={ai.enabled} onChange={(v) => void saveAi({ ...ai, enabled: v })} label="Use local AI" />
            </Row>
            <Row label="AI engine" hint="Built-in runs Dossier's own models and needs no other program. Ollama uses models you run yourself.">
              <Select
                value={ai.backend ?? 'auto'}
                onChange={(e) => void saveAi({ ...ai, backend: e.target.value === 'auto' ? null : (e.target.value as AiBackend) })}
                className="w-48"
              >
                <option value="auto">Automatic</option>
                <option value="builtin">Built-in</option>
                <option value="ollama">My own Ollama</option>
              </Select>
            </Row>
            {status?.backend === 'builtin' && models && (
              <div className="space-y-1 text-[12.5px]">
                {models.models.map((m) => (
                  <div key={m.id} className="flex items-center gap-2">
                    <span className="flex-1">
                      {m.name} <span className="text-faint">({m.roles.join(', ')}, {bytes(m.size)})</span>
                    </span>
                    {m.installed ? <Pill tone="green" icon={CircleCheck}>{m.linked ? 'linked' : 'installed'}</Pill> : <Pill tone="amber" icon={CircleAlert}>not downloaded</Pill>}
                  </div>
                ))}
              </div>
            )}
            {status?.backend !== 'builtin' && (
              <>
                <Field label="Ollama address" hint="Only addresses on this PC are accepted.">
                  <Input value={ai.url} onChange={(e) => setAi({ ...ai, url: e.target.value })} onBlur={() => void saveAi(ai)} className="font-mono" />
                </Field>
                {(
                  [
                    ['vision_model', 'Vision model', 'Reads photos and scans directly, including Thai and other scripts that OCR misses.', status?.vision_ready],
                    ['text_model', 'Text model', 'Used when there is no page image (Office files) or no vision model.', status?.text_ready],
                    ['embed_model', 'Search model', 'Lets search find documents by meaning, not only by words.', status?.embed_ready],
                  ] as const
                ).map(([key, label, hint, ok]) => (
                  <Field key={key} label={label} hint={hint}>
                    <div className="flex items-center gap-2">
                      <Input list="ollama-models" value={ai[key]} onChange={(e) => setAi({ ...ai, [key]: e.target.value })} onBlur={() => void saveAi(ai)} className="w-56 font-mono" />
                      <ModelState ok={status?.reachable ? ok : undefined} name={ai[key]} />
                    </div>
                  </Field>
                ))}
                <datalist id="ollama-models">
                  {status?.models.map((m) => (
                    <option key={m} value={m} />
                  ))}
                </datalist>
              </>
            )}
            <div className="flex items-center gap-2 text-[12.5px]">
              {checking ? <LoaderCircle className="size-4 animate-spin text-faint" /> : status?.reachable && !status.error ? <CircleCheck className="size-4 text-green" /> : <CircleAlert className="size-4 text-red" />}
              <span className="flex-1 text-muted-foreground">{!status ? 'Checking…' : status.backend === 'builtin' && status.reachable && !status.error ? `Built-in AI with ${plural(status.models.length, 'model')} installed.` : status.reachable && !status.error ? `Ollama is running with ${status.models.length} models.` : (status.error ?? 'Local AI is not running. Start Ollama, or turn local AI off.')}</span>
              <Button onClick={() => void check()}>Check again</Button>
            </div>
          </Card>
        )}

        <Card title="Autopilot" description="Let Dossier organize by itself: new files in your sources are read as soon as they appear, and sure ones are filed without asking.">
          <Row label="Watch sources live" hint="New or changed files in your source folders are read within seconds, without a sweep.">
            <Switch
              checked={watch}
              onChange={async (v) => {
                setWatch(v);
                await api.apply({ op: 'set_setting', key: 'watch', value: String(v) });
              }}
              label="Watch sources"
            />
          </Row>
          <Row label="File sure documents by themselves" hint="When the AI is at least 85% sure, the file goes into the vault with its type, facts and tags, not to the Inbox.">
            <Switch
              checked={autoImport}
              onChange={async (v) => {
                setAutoImport(v);
                await api.apply({ op: 'set_setting', key: 'auto_import', value: String(v) });
              }}
              label="Auto file"
            />
          </Row>
          <div className="text-[12px] text-faint">To find things for you, use Ask Dossier (sidebar, or {modKey} K and type a question).</div>
        </Card>

        <Card
          title="Text recognition (OCR)"
          description={
            platform === 'windows'
              ? 'Windows reads the text in photos and scans. It uses the OCR languages installed in Windows.'
              : 'Dossier reads the text in photos and scans with its built-in OCR (Tesseract). These languages come with it.'
          }
        >
          <div className="flex flex-wrap gap-1.5">
            {meta.ocr_languages.map((l) => (
              <Pill key={l} tone="blue">{l}</Pill>
            ))}
            {!meta.ocr_languages.length && <span className="text-[12.5px] text-red">No OCR language is installed.</span>}
          </div>
          {!hasThai && platform === 'windows' && (
            <div className="text-[12.5px] text-muted-foreground">
              To read Thai (or another script) with OCR too, add the language in Windows Settings → Time &amp; language → Language, or run in an admin PowerShell:
              <code className="mt-1 block rounded bg-code px-2 py-1 font-mono text-[11.5px]">Add-WindowsCapability -Online -Name "Language.OCR~~~th-TH~0.0.1.0"</code>
              The vision model reads these scripts already, so this is optional.
            </div>
          )}
        </Card>

        {app && (
          <Card title="Security">
            <Row label="Lock after" hint="The vault locks itself when you do not use Dossier for this long.">
              <Select value={app.auto_lock_minutes} onChange={(e) => void saveApp({ ...app, auto_lock_minutes: Number(e.target.value) })} className="w-36">
                {[5, 10, 15, 30, 60, 0].map((m) => (
                  <option key={m} value={m}>{m ? `${m} minutes` : 'Never'}</option>
                ))}
              </Select>
            </Row>
            <form
              className="space-y-2 border-t border-border pt-3"
              onSubmit={async (e) => {
                e.preventDefault();
                if (pw.next !== pw.again) return toast('The new passphrases are not the same.', 'error');
                setPwBusy(true);
                try {
                  if (rotate) {
                    setNewKey(await api.rotateKey(pw.current, pw.next));
                  } else {
                    await api.changePassphrase(pw.current, pw.next);
                    toast('Passphrase changed. Your recovery key still works.');
                  }
                  setPw({ current: '', next: '', again: '' });
                } catch (err) {
                  toast(message(err), 'error');
                } finally {
                  setPwBusy(false);
                }
              }}
            >
              {/* A shared label column: one label per row, so the three fields line up. */}
              <div className="grid grid-cols-[max-content_minmax(0,320px)] items-center gap-x-3 gap-y-2 [&>label]:text-[12px] [&>label]:font-medium [&>label]:text-muted-foreground">
                <label htmlFor="pw-current">Current passphrase or recovery key</label>
                <Input id="pw-current" type="password" value={pw.current} onChange={(e) => setPw({ ...pw, current: e.target.value })} />
                <label htmlFor="pw-next">New passphrase</label>
                <Input id="pw-next" type="password" value={pw.next} onChange={(e) => setPw({ ...pw, next: e.target.value })} />
                <div className="col-start-2">
                  <DicewarePicker value={pw.next} onRoll={(p) => setPw((x) => ({ ...x, next: p, again: p }))} />
                </div>
                <label htmlFor="pw-again">New, again</label>
                <Input id="pw-again" type="password" value={pw.again} onChange={(e) => setPw({ ...pw, again: e.target.value })} />
                <div className="col-start-2">
                  <Button type="submit" size="md" disabled={!pw.current || pw.next.length < 8 || pwBusy}>
                    {pwBusy && <LoaderCircle className="animate-spin" />} Change
                  </Button>
                </div>
              </div>
              <label className="flex items-start gap-2 text-[12.5px]">
                <input type="checkbox" checked={rotate} onChange={(e) => setRotate(e.target.checked)} className="mt-0.5 size-4 accent-[var(--signal)]" />
                <span>
                  Also replace the data key (use this if the old passphrase may be known to someone). Every file is encrypted again, you get a new recovery key, the old one stops working, and access tokens are
                  revoked. It takes about as long as a backup; the vault closes and reopens.
                </span>
              </label>
              {!rotate && (
                <p className="text-[12px] text-faint">
                  A passphrase change alone keeps the same data key: an old copy of this vault (a backup, a synced folder's history) still opens with the old passphrase, and so does its copy of today's files. Tick the box above to stop that.
                </p>
              )}
            </form>
            <Dialog
              open={!!newKey}
              // Esc, × and a click outside ask first: the key is shown only now.
              onOpenChange={(o) => !o && setAskClose(true)}
              title="Your new recovery key"
              description="The data key was replaced. Your old recovery key no longer works: this one is shown only now. Close only after you saved it."
              width={440}
            >
              {newKey && (
                <div className="space-y-3">
                  <RecoveryKeyBox value={newKey} />
                  <p className="text-[12px] text-muted-foreground">Backups made before today still open with the old passphrase and old recovery key: make a new backup and delete the old ones.</p>
                  {askClose ? (
                    <div role="alert" className="flex flex-wrap items-center gap-2 rounded-md bg-amber-soft px-3 py-2 text-[12.5px]">
                      <span className="min-w-0 flex-1">Did you save the new recovery key?</span>
                      <Button size="sm" onClick={() => setAskClose(false)}>
                        Go back
                      </Button>
                      <Button size="sm" variant="primary" onClick={closeNewKey}>
                        Yes, close
                      </Button>
                    </div>
                  ) : (
                    <div className="flex justify-end">
                      <Button variant="primary" onClick={closeNewKey}>
                        I wrote it down
                      </Button>
                    </div>
                  )}
                </div>
              )}
            </Dialog>
          </Card>
        )}

        {app && (
          <Card title="MCP server (delegation)" description="Lets AI agents on this PC use documents you allow with an access token.">
            <Row label="Run the MCP server">
              <Switch checked={app.mcp_enabled} onChange={(v) => void saveApp({ ...app, mcp_enabled: v })} label="MCP server" />
            </Row>
            <Row label="Port" hint="On 127.0.0.1 only.">
              <Input type="number" min={1024} max={65535} value={app.mcp_port} onChange={(e) => setApp({ ...app, mcp_port: Number(e.target.value) })} onBlur={() => void saveApp(app)} className="w-28" />
            </Row>
          </Card>
        )}

        <Card title="Appearance">
          <div className="flex gap-2">
            {(
              [
                ['system', 'System', Monitor],
                ['light', 'Light', Sun],
                ['dark', 'Dark', Moon],
              ] as const
            ).map(([t, label, Icon]) => (
              <button
                key={t}
                onClick={() => {
                  setTheme(t);
                  setThemeState(t);
                }}
                className={cn('flex h-8 items-center gap-2 rounded-md border px-3 text-[13px]', theme === t ? 'border-signal bg-signal-soft text-signal' : 'border-input hover:bg-hover')}
              >
                <Icon className="size-4" /> {label}
              </button>
            ))}
          </div>
        </Card>

        <Card title="Backup and new computer" description="Move your vault to another PC, or keep a copy somewhere safe. The backup stays encrypted.">
          <BackupCard
            vaultName={info.name}
            lastBackup={lastBackup}
            onDone={(m) => {
              toast(m);
              setLastBackup(new Date().toISOString());
            }}
            onError={(m) => toast(m, 'error')}
          />
        </Card>

        <Card title="This vault">
          <Row label="Location" hint={info.dir}>
            <span />
          </Row>
          <Row label="Created">
            <span className="text-[13px] text-muted-foreground">{day(info.created_at)}</span>
          </Row>
          <Row label="Size on disk" hint="Encrypted files, thumbnails and the index.">
            <span className="text-[13px] tabular-nums text-muted-foreground">{bytes(disk)}</span>
          </Row>
          <div className="rounded-md bg-muted px-3 py-2 text-[12px] text-muted-foreground">
            Back up this folder like any other. It is useless without your passphrase or recovery key. Keep the recovery key on paper, away from this PC.
          </div>
        </Card>
      </div>
    </div>
  );
}

/** Count details such as "3 steps" or "1 files" (older entries) read with the right plural. */
function countDetail(detail: string | null | undefined) {
  const m = /^(\d+) (\w*[^\Ws])s$/.exec(detail ?? '');
  return m ? plural(Number(m[1]), m[2]!) : (detail ?? '');
}

export function ActivityPage() {
  const { version } = useApp();
  const [rows, setRows] = useState<AuditEntry[]>([]);
  useEffect(() => void api.audit(500).then(setRows), [version]);
  return (
    <div className="h-full overflow-y-auto">
      <header className="flex h-12 items-center gap-3 border-b border-border px-6">
        <h1 className="font-heading text-[14px] font-bold">Activity</h1>
        <span className="text-[12px] text-faint">Every change, export and agent request, newest first. Stored encrypted.</span>
      </header>
      <div className="px-6 pb-8">
        <div className="sticky top-0 grid h-8 grid-cols-[130px_160px_180px_1fr] items-center border-b border-border bg-background text-[12px] text-muted-foreground">
          <span className="px-2">When</span>
          <span className="px-2">Who</span>
          <span className="px-2">What</span>
          <span className="px-2">Details</span>
        </div>
        {rows.map((r) => (
          <div key={r.id} className="grid h-8 grid-cols-[130px_160px_180px_1fr] items-center border-b border-border/70 text-[12.5px]">
            <span className="px-2 text-muted-foreground" title={r.at}>{relative(r.at)}</span>
            <span className={cn('truncate px-2', r.actor.startsWith('agent:') ? 'text-purple' : r.actor === 'dossier' ? 'text-faint' : '')}>{r.actor}</span>
            <span className="truncate px-2 font-mono text-[11.5px]">{r.action}</span>
            <span className="truncate px-2 text-faint">{countDetail(r.detail)}</span>
          </div>
        ))}
        {rows.length === 0 && <div className="py-6 text-center text-[13px] text-muted-foreground">Nothing yet. Changes, exports and agent requests show up here.</div>}
      </div>
    </div>
  );
}
