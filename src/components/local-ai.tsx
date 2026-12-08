/**
 * Settings → Local AI, the first-run "Download local AI" card (Home and Settings) and the
 * sidebar's download item. Model downloads run in the core; progress comes from `downloads.ts`.
 */
import { CircleAlert, CircleCheck, Cpu, Download as DownloadIcon, FileInput, HardDrive, LoaderCircle, Power, RotateCw, Sparkles, Trash2, X } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { api, type AiConfig, type AiStatus, type ModelInfo, type ModelRole, type ModelsView, type SystemInfo } from '@/lib/api';
import { etaText, onDownloadEnd, running, speedText, startDownload, useDownloads, type Download } from '@/lib/downloads';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, message, plural, shortPath } from '@/lib/utils';
import { Button, Field, Input, Pill, Tip } from './ui';

/** Sizes as model pages print them (decimal GB). */
export function gb(n: number) {
  return n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.round(n / 1e6)} MB`;
}

const ROLES: { role: ModelRole; key: 'vision_id' | 'brain_id' | 'embed_id'; label: string; hint: string }[] = [
  { role: 'vision', key: 'vision_id', label: 'Vision & reading', hint: 'Reads photos and scans in any script and files each document.' },
  { role: 'brain', key: 'brain_id', label: 'Brain for Ask and forms', hint: 'Answers questions in Ask Dossier, writes pages and fills forms.' },
  { role: 'embed', key: 'embed_id', label: 'Search embeddings', hint: 'Finds documents by meaning, in any language, not only by their words.' },
];

/** The models the chosen roles need, without repeats. */
function neededIds(ai: AiConfig) {
  return [...new Set([ai.vision_id, ai.brain_id, ai.embed_id])];
}

/** Why a model may not run well on this PC, or null. */
export function fitWarning(m: ModelInfo, sys: SystemInfo | null): string | null {
  if (!sys) return null;
  const ram = sys.ram_total / 1024 ** 3;
  if (sys.ram_total && ram + 0.5 < m.min_ram_gb) return `This PC has ${Math.round(ram)} GB of memory; ${m.name} needs ${m.min_ram_gb} GB. It may fail or make the PC slow.`;
  if (m.min_vram_gb > 0) {
    const vram = Math.max(0, ...sys.gpus.filter((g) => !g.integrated).map((g) => g.vram_total)) / 1024 ** 3;
    if (sys.helper_backend && sys.helper_backend !== 'cpu' && sys.gpus.length === 0) return `No graphics card found: ${m.name} runs on the processor, several times slower.`;
    if (vram > 0 && vram + 0.25 < m.min_vram_gb) return `The graphics card has ${Math.round(vram)} GB; ${m.name} wants ${m.min_vram_gb} GB, so part of it runs on the processor (slower).`;
  }
  return null;
}

/** Everything the Local AI screens read, reloaded after a download ends. */
export function useAiState() {
  const [ai, setAi] = useState<AiConfig | null>(null);
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [models, setModels] = useState<ModelsView | null>(null);
  const [sys, setSys] = useState<SystemInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const reload = useCallback(async () => {
    setChecking(true);
    try {
      const [s, st, m] = await Promise.all([api.settings(), api.aiStatus(), api.aiModels()]);
      setAi(s.ai);
      setStatus(st);
      setModels(m);
    } finally {
      setChecking(false);
    }
  }, []);
  useEffect(() => {
    void reload();
    void api.aiSystem().then(setSys, () => {});
    return onDownloadEnd(() => void reload());
  }, [reload]);
  return { ai, setAi, status, models, sys, checking, reload };
}

/** No AI can run: no built-in models for the chosen roles and no Ollama answering. */
export function aiMissing(ai: AiConfig | null, status: AiStatus | null, models: ModelsView | null) {
  if (!ai || !status || !models || !ai.enabled) return false;
  if (ai.backend === 'ollama') return false; // the user chose Ollama: its own status line says what is wrong
  const have = (id: string) => models.models.some((m) => m.id === id && m.installed);
  if (have(ai.vision_id) || have(ai.brain_id)) return false;
  return !(status.backend === 'ollama' && status.reachable && !status.error);
}

const DISMISSED = 'dossier.aiSetup.notNow';

/** Pick model files and import them (copied and checked), or link them (`link`: used where they are). */
export async function importModelFiles(link: boolean) {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({ multiple: true, title: link ? 'Use a model file where it is' : 'Import a model file', filters: [{ name: 'Model files', extensions: ['gguf', 'json'] }] });
  const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
  const ids: string[] = [];
  for (const p of paths) ids.push(await api.aiModelImport(p, link));
  return ids;
}

function Bar({ have, total, className }: { have: number; total: number; className?: string }) {
  const pct = total ? Math.min(100, (100 * have) / total) : 0;
  return (
    <div className={cn('h-1.5 overflow-hidden rounded-full bg-gray-soft', className)} role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}>
      <div className="h-full rounded-full bg-signal transition-[width] duration-300" style={{ width: `${pct}%` }} />
    </div>
  );
}

function progressLine(d: { have: number; total: number; speed: number }) {
  return [`${gb(d.have)} of ${gb(d.total)}`, speedText(d.speed), etaText(d.total - d.have, d.speed)].filter(Boolean).join(' · ');
}

/** The first-run card: download the default models, not now, or import a file. */
export function AiSetupCard({ ai, models, onChange, compact }: { ai: AiConfig; models: ModelsView; onChange(): void; compact?: boolean }) {
  const toast = useToast();
  const dls = useDownloads();
  const [, bump] = useState(0);
  const [importing, setImporting] = useState(false);
  const ids = neededIds(ai);
  const list = ids.map((id) => models.models.find((m) => m.id === id)).filter((m): m is ModelInfo => !!m);
  const missing = list.filter((m) => !m.installed);
  const total = missing.reduce((s, m) => s + m.size, 0);
  const active = missing.map((m) => dls[m.id]).filter((d): d is Download => d?.state === 'downloading');
  const failed = missing.map((m) => dls[m.id]).find((d) => d?.state === 'failed');
  if (!compact && localStorage.getItem(DISMISSED) && !active.length) return null;

  const start = async () => {
    localStorage.removeItem(DISMISSED);
    try {
      for (const m of missing) await startDownload(m.id, m.have, m.size);
    } catch (e) {
      toast(message(e), 'error');
    }
  };
  // Progress over the downloads running now (a single model may be downloading from its own row).
  const have = active.reduce((s, d) => s + d.have, 0);
  const goal = active.reduce((s, d) => s + d.total, 0);
  const speed = active.reduce((s, d) => s + d.speed, 0);
  return (
    <div className="rounded-lg border border-signal/30 bg-signal-soft/40 p-3" data-testid="ai-setup">
      <div className="flex items-start gap-3">
        <Sparkles className="mt-0.5 size-4 shrink-0 text-purple" />
        <div className="min-w-0 flex-1">
          <div className="text-[13px] font-medium">Download local AI (about {gb(total)})</div>
          <div className="mt-0.5 text-[12.5px] text-muted-foreground">
            Reads and sorts your documents on this PC; nothing leaves it. {missing.map((m) => m.name).join(', ')}. Until then, Dossier sorts files by keywords.
          </div>
          {active.length > 0 && (
            <div className="mt-2 space-y-1">
              <Bar have={have} total={goal} />
              <div className="text-[12px] tabular-nums text-faint">
                {progressLine({ have, total: goal, speed })}. It keeps going in the background; you can use Dossier meanwhile.
              </div>
            </div>
          )}
          {failed?.error && !active.length && <div className="mt-1 text-[12px] text-red">{failed.error}</div>}
        </div>
      </div>
      <div className="mt-2 flex flex-wrap justify-end gap-2">
        {active.length > 0 ? (
          <Button onClick={() => active.forEach((d) => void api.aiModelCancel(d.id))}>
            <X /> Cancel
          </Button>
        ) : (
          <>
            {!compact && (
              <Button
                variant="ghost"
                onClick={() => {
                  localStorage.setItem(DISMISSED, '1');
                  bump((n) => n + 1);
                }}
              >
                Not now
              </Button>
            )}
            <Button
              disabled={importing}
              onClick={async () => {
                setImporting(true);
                try {
                  const got = await importModelFiles(false);
                  if (got.length) toast(`${plural(got.length, 'model file')} imported and checked.`);
                  onChange();
                } catch (e) {
                  toast(message(e), 'error');
                } finally {
                  setImporting(false);
                }
              }}
            >
              {importing ? <LoaderCircle className="animate-spin" /> : <FileInput />} I have a model file
            </Button>
            <Button variant="primary" onClick={() => void start()}>
              <DownloadIcon /> {missing.some((m) => m.have > 0) ? 'Resume download' : 'Download'}
            </Button>
          </>
        )}
      </div>
    </div>
  );
}

/** Home: the first-run card when no AI can run. */
export function HomeAiSetup() {
  const { ai, status, models, reload } = useAiState();
  if (!ai || !models || !aiMissing(ai, status, models)) return null;
  return (
    <div className="mt-4">
      <AiSetupCard ai={ai} models={models} onChange={() => void reload()} />
    </div>
  );
}

/** Sidebar: running model downloads, summed. */
export function AiDownloadStatus() {
  const { go } = useApp();
  const r = running(useDownloads());
  if (!r.count) return null;
  return (
    <button onClick={() => go({ name: 'settings' })} className="mx-2 mb-2 flex items-start gap-2 rounded-md border border-border bg-card p-2 text-left text-[12px] hover:bg-hover" data-testid="ai-download-status">
      <DownloadIcon className="mt-px size-3.5 shrink-0 text-signal" />
      <div className="min-w-0 flex-1">
        <div className="font-medium">Downloading local AI</div>
        <Bar have={r.have} total={r.total} className="my-1" />
        <div className="truncate tabular-nums text-faint">{progressLine(r)}</div>
      </div>
    </button>
  );
}

function ModelActions({ m, dl, onChange }: { m: ModelInfo; dl: Download | undefined; onChange(): void }) {
  const toast = useToast();
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  if (dl?.state === 'downloading') {
    return (
      <div className="flex w-[260px] items-center gap-2">
        <div className="min-w-0 flex-1">
          <Bar have={dl.have} total={dl.total || m.size} />
          <div className="mt-0.5 truncate text-[11.5px] tabular-nums text-faint">{progressLine({ have: dl.have, total: dl.total || m.size, speed: dl.speed })}</div>
        </div>
        <Button size="sm" onClick={() => void api.aiModelCancel(m.id)}>
          Cancel
        </Button>
      </div>
    );
  }
  if (m.installed) {
    return confirm ? (
      <span className="flex items-center gap-1.5 text-[12px]">
        {m.linked ? 'Forget this file?' : `Delete ${gb(m.size)}?`}
        <Button size="sm" variant="ghost" onClick={() => setConfirm(false)}>
          Keep
        </Button>
        <Button
          size="sm"
          variant="danger"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            try {
              await api.aiModelDelete(m.id);
              toast(`${m.name} ${m.linked ? 'forgotten (the file stays where it is)' : 'deleted'}.`);
              onChange();
            } catch (e) {
              toast(message(e), 'error');
            } finally {
              setBusy(false);
              setConfirm(false);
            }
          }}
        >
          {busy ? <LoaderCircle className="animate-spin" /> : <Trash2 />} {m.linked ? 'Forget' : 'Delete'}
        </Button>
      </span>
    ) : (
      <span className="flex items-center gap-1">
        <Pill tone="green" icon={CircleCheck}>{m.linked ? 'linked' : 'installed'}</Pill>
        <Tip label={m.linked ? 'Forget this model (your file is kept)' : 'Delete this model from this PC'}>
          <Button size="icon-sm" variant="ghost" aria-label={`Delete ${m.name}`} onClick={() => setConfirm(true)}>
            <Trash2 />
          </Button>
        </Tip>
      </span>
    );
  }
  const partial = m.have > 0;
  return (
    <span className="flex items-center gap-1.5">
      {dl?.state === 'failed' && (
        <Tip label={dl.error ?? 'The download failed.'}>
          <CircleAlert className="size-4 text-red" aria-label="Download failed" />
        </Tip>
      )}
      <Pill tone="gray">{partial ? `${Math.floor((100 * m.have) / m.size)}% downloaded` : 'not installed'}</Pill>
      <Button
        size="sm"
        onClick={() =>
          void startDownload(m.id, m.have, m.size).catch((e) => {
            toast(message(e), 'error');
            onChange();
          })
        }
      >
        {partial ? <RotateCw /> : <DownloadIcon />} {partial ? 'Resume' : 'Download'}
      </Button>
    </span>
  );
}

function ModelRow({ m, chosen, onChoose, dl, sys, onChange }: { m: ModelInfo; chosen: boolean; onChoose(): void; dl: Download | undefined; sys: SystemInfo | null; onChange(): void }) {
  const warn = fitWarning(m, sys);
  return (
    <div className={cn('rounded-md border px-2.5 py-2', chosen ? 'border-signal/50 bg-signal-soft/30' : 'border-border')}>
      <div className="flex items-center gap-2.5">
        <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5">
          <input type="radio" checked={chosen} onChange={onChoose} className="size-3.5 shrink-0 accent-[var(--signal)]" aria-label={`Use ${m.name}`} />
          <div className="min-w-0">
            <div className="flex items-center gap-1.5 text-[13px]">
              <span className="truncate font-medium">{m.name}</span>
              {chosen && <span className="text-[11.5px] text-signal">in use</span>}
            </div>
            <div className="truncate text-[11.5px] tabular-nums text-faint" title={m.notes}>
              {gb(m.size)} · RAM {m.min_ram_gb} GB · {m.min_vram_gb ? `VRAM ${m.min_vram_gb} GB` : 'no GPU needed'} · {m.license}
            </div>
          </div>
        </label>
        <ModelActions m={m} dl={dl} onChange={onChange} />
      </div>
      {warn && (
        <div className="mt-1 flex items-start gap-1.5 pl-6 text-[12px] text-amber">
          <CircleAlert className="mt-0.5 size-3.5 shrink-0" /> {warn}
        </div>
      )}
    </div>
  );
}

type Engine = 'builtin' | 'ollama' | 'off';

function engineOf(ai: AiConfig, status: AiStatus | null): Engine {
  if (!ai.enabled) return 'off';
  if (ai.backend) return ai.backend;
  // Automatic: Ollama only when it answers; otherwise the built-in AI (the way to get models).
  return status?.backend === 'ollama' && status.reachable ? 'ollama' : 'builtin';
}

function statusLine(engine: Engine, ai: AiConfig, status: AiStatus | null, models: ModelsView | null, sys: SystemInfo | null): { ok: boolean; text: string } {
  if (engine === 'off') return { ok: true, text: 'Local AI is off. Files are sorted by keywords; Ask Dossier and search by meaning are off.' };
  if (!status) return { ok: true, text: 'Checking…' };
  if (engine === 'ollama') {
    return status.backend === 'ollama' && status.reachable && !status.error
      ? { ok: true, text: `Ollama is running with ${plural(status.models.length, 'model')}.` }
      : { ok: false, text: status.error ?? 'Local AI is not running. Start Ollama, or turn local AI off.' };
  }
  if (!models?.helper) return { ok: false, text: 'The built-in AI program (dossier-ai) is missing. Reinstall Dossier, or use your own Ollama.' };
  const name = (id: string) => models.models.find((m) => m.id === id);
  const missing = ROLES.filter((r) => !name(ai[r.key])?.installed);
  const gpu = sys?.gpus[0];
  const where = sys?.helper_backend === 'cpu' || !gpu ? 'on the processor' : `on ${gpu.name} (${(sys?.helper_backend ?? '').toUpperCase()})`;
  if (missing.length === ROLES.length) return { ok: false, text: 'The built-in AI has no models yet. Download them below; until then files are sorted by keywords.' };
  if (missing.length) return { ok: false, text: `Built-in AI runs ${where}. Not downloaded yet: ${missing.map((r) => r.label.toLowerCase()).join(', ')}.` };
  return { ok: true, text: `Built-in AI is ready and runs ${where}. Nothing leaves this PC.` };
}

/** Settings → Local AI. */
export function LocalAiSettings() {
  const toast = useToast();
  const { ai, setAi, status, models, sys, checking, reload } = useAiState();
  const dls = useDownloads();
  const [link, setLink] = useState(false);
  const [importing, setImporting] = useState(false);
  const engine = ai ? engineOf(ai, status) : 'builtin';
  const line = useMemo(() => (ai ? statusLine(engine, ai, status, models, sys) : null), [ai, engine, status, models, sys]);

  const save = async (next: AiConfig) => {
    setAi(next);
    try {
      await api.setAi(next);
    } catch (e) {
      toast(message(e), 'error');
    }
    void reload();
  };
  if (!ai) return null;

  const ENGINES: [Engine, string, typeof Cpu][] = [
    ['builtin', 'Built-in', Cpu],
    ['ollama', 'Ollama', HardDrive],
    ['off', 'Off', Power],
  ];
  return (
    <div className="space-y-4">
      <div className="flex items-center gap-4">
        <div className="min-w-0 flex-1">
          <div className="text-[13px]">AI engine</div>
          <div className="text-[12px] text-faint">Built-in runs Dossier's own models and needs no other program. Ollama uses models you run yourself.</div>
        </div>
        <div className="flex rounded-md border border-input p-0.5" role="radiogroup" aria-label="AI engine">
          {ENGINES.map(([e, label, Icon]) => (
            <button
              key={e}
              role="radio"
              aria-checked={engine === e}
              onClick={() => void save(e === 'off' ? { ...ai, enabled: false } : { ...ai, enabled: true, backend: e })}
              className={cn('flex h-7 items-center gap-1.5 rounded px-2.5 text-[13px]', engine === e ? 'bg-signal-soft font-medium text-signal' : 'text-muted-foreground hover:bg-hover')}
            >
              <Icon className="size-3.5" /> {label}
            </button>
          ))}
        </div>
      </div>

      {line && (
        <div className="flex items-center gap-2 rounded-md bg-muted px-3 py-2 text-[12.5px]" data-testid="ai-status-line">
          {checking ? <LoaderCircle className="size-4 shrink-0 animate-spin text-faint" /> : line.ok ? <CircleCheck className="size-4 shrink-0 text-green" /> : <CircleAlert className="size-4 shrink-0 text-amber" />}
          <span className="flex-1 text-muted-foreground">{line.text}</span>
          <Button size="sm" variant="ghost" onClick={() => void reload()}>
            Check again
          </Button>
        </div>
      )}

      {engine !== 'off' && models && aiMissing(ai, status, models) && <AiSetupCard ai={ai} models={models} onChange={() => void reload()} compact />}

      {engine === 'builtin' && models && (
        <>
          {ROLES.map((r) => {
            const list = models.models.filter((m) => m.roles.includes(r.role));
            return (
              <section key={r.role} aria-label={r.label}>
                <div className="mb-1.5 flex items-baseline gap-2">
                  <h3 className="text-[13px] font-medium">{r.label}</h3>
                  <span className="text-[12px] text-faint">{r.hint}</span>
                </div>
                <div className="space-y-1.5">
                  {list.map((m) => (
                    <ModelRow key={m.id} m={m} chosen={ai[r.key] === m.id} onChoose={() => void save({ ...ai, [r.key]: m.id })} dl={dls[m.id]} sys={sys} onChange={() => void reload()} />
                  ))}
                </div>
                {r.role === 'embed' && (
                  <div className="mt-1 text-[12px] text-faint">
                    Runs on the processor, so the graphics card stays free for reading (about 0.1 s per search). Changing the search model or engine re-indexes your documents in the background.
                  </div>
                )}
              </section>
            );
          })}
          <div className="flex flex-wrap items-center gap-3 border-t border-border pt-3">
            <Button
              disabled={importing}
              onClick={async () => {
                setImporting(true);
                try {
                  const got = await importModelFiles(link);
                  if (got.length) toast(`${plural(got.length, 'model file')} ${link ? 'linked' : 'imported'} and checked.`);
                  void reload();
                } catch (e) {
                  toast(message(e), 'error');
                } finally {
                  setImporting(false);
                }
              }}
            >
              {importing ? <LoaderCircle className="animate-spin" /> : <FileInput />} Import a model file…
            </Button>
            <label className="flex items-center gap-1.5 text-[12.5px] text-muted-foreground">
              <input type="checkbox" checked={link} onChange={(e) => setLink(e.target.checked)} className="size-3.5 accent-[var(--signal)]" />
              Use it where it is (no copy)
            </label>
            <span className="min-w-0 flex-1 truncate text-right text-[11.5px] text-faint" title={models.dir}>
              Models are kept in {shortPath(models.dir, 3)}
            </span>
          </div>
          <div className="text-[12px] text-faint">
            {sys
              ? `This PC: ${Math.round(sys.ram_total / 1024 ** 3)} GB memory${sys.gpus.length ? `, ${sys.gpus.map((g) => `${g.name} ${Math.round(g.vram_total / 1024 ** 3)} GB`).join(', ')}` : ', no graphics card the AI can use'}.`
              : 'Checking this PC…'}{' '}
            Files are checked by SHA-256 and come from Hugging Face only.
          </div>
        </>
      )}

      {engine === 'ollama' && (
        <>
          <Field label="Ollama address" hint="Only addresses on this PC are accepted.">
            <Input value={ai.url} onChange={(e) => setAi({ ...ai, url: e.target.value })} onBlur={() => void save(ai)} className="font-mono" />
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
                <Input list="ollama-models" value={ai[key]} onChange={(e) => setAi({ ...ai, [key]: e.target.value })} onBlur={() => void save(ai)} className="w-56 font-mono" />
                {status?.backend === 'ollama' && status.reachable && (ok ? <Pill tone="green" icon={CircleCheck}>installed</Pill> : (
                  <span className="flex items-center gap-1.5">
                    <Pill tone="amber" icon={CircleAlert}>missing</Pill>
                    <code className="rounded bg-code px-1 font-mono text-[11px]">ollama pull {ai[key]}</code>
                  </span>
                ))}
              </div>
            </Field>
          ))}
          <datalist id="ollama-models">
            {status?.models.map((m) => <option key={m} value={m} />)}
          </datalist>
        </>
      )}
    </div>
  );
}
