import { ArrowDownToLine, ChevronRight, ClipboardCopy, Download, LoaderCircle, RefreshCw, RotateCw, Scale, Search, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { Button, Dialog, Input, Pill } from '@/components/ui';
import { api, type AboutInfo } from '@/lib/api';
import { useToast } from '@/lib/toast';
import { checkForUpdates, dismissUpdate, downloadUpdate, restartToUpdate, useUpdates, type UpdateState } from '@/lib/updates';
import { bytes, cn, message, relative } from '@/lib/utils';

function progress(s: UpdateState) {
  if (!s.total) return s.got ? bytes(s.got) : '';
  return `${Math.min(100, Math.round((s.got / s.total) * 100))}% of ${bytes(s.total)}`;
}

/** The buttons for the update found by the last check: download, then restart to install. */
function UpdateActions({ s }: { s: UpdateState }) {
  if (s.phase === 'available')
    return (
      <Button size="sm" variant="primary" onClick={() => void downloadUpdate()}>
        <Download /> Download {s.version}
      </Button>
    );
  if (s.phase === 'downloading')
    return (
      <Button size="sm" disabled>
        <LoaderCircle className="animate-spin" /> Downloading… {progress(s)}
      </Button>
    );
  if (s.phase === 'ready' || s.phase === 'installing')
    return (
      <Button size="sm" variant="primary" disabled={s.phase === 'installing'} onClick={() => void restartToUpdate()}>
        {s.phase === 'installing' ? <LoaderCircle className="animate-spin" /> : <RotateCw />} Restart to update
      </Button>
    );
  return null;
}

/** A thin bar at the top of the window when a newer version was found (never installs by itself). */
export function UpdateBanner() {
  const s = useUpdates();
  if (s.dismissed || !['available', 'downloading', 'ready', 'installing'].includes(s.phase)) return null;
  return (
    <div role="status" className="flex items-center gap-3 border-b border-border bg-signal-soft px-4 py-1.5 text-[12.5px]">
      <ArrowDownToLine className="size-4 shrink-0 text-signal" />
      <span className="min-w-0 flex-1 truncate">
        {s.phase === 'ready' || s.phase === 'installing'
          ? `Dossier ${s.version} is downloaded and checked. Restart to update: the vault locks, the new version starts.`
          : `Dossier ${s.version} is available.`}
        {s.error && <span className="ml-2 text-red">{s.error}</span>}
      </span>
      <UpdateActions s={s} />
      {s.phase === 'available' && (
        <Button size="icon-sm" variant="ghost" aria-label="Later" onClick={dismissUpdate}>
          <X />
        </Button>
      )}
    </div>
  );
}

interface LicenceEntry {
  kind: string;
  name: string;
  version: string;
  license: string;
  url: string;
  note: string;
  texts: string[];
}
interface LicenceFile {
  generated: string;
  counts: { rust: number; rust_ai: number; npm: number; total: number };
  notes: string[];
  entries: LicenceEntry[];
  texts: Record<string, string>;
}

const KIND_LABEL: Record<string, string> = { app: 'Dossier', rust: 'Rust crate', 'rust (AI helper)': 'Rust crate, AI helper', npm: 'npm package', font: 'Font', library: 'Library', data: 'Data', model: 'AI model' };

function LicencesDialog({ open, onOpenChange }: { open: boolean; onOpenChange(v: boolean): void }) {
  const [data, setData] = useState<LicenceFile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [q, setQ] = useState('');
  const [openRow, setOpenRow] = useState<number | null>(0);
  useEffect(() => {
    if (!open || data) return;
    fetch('/licenses.json')
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`HTTP ${r.status}`))))
      .then(setData)
      .catch(() => setError('The licence list is not in this build. Run node scripts/licenses.mjs and build again.'));
  }, [open, data]);
  const rows = useMemo(() => {
    const all = data?.entries.map((e, i) => ({ e, i })) ?? [];
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return all;
    return all.filter(({ e }) => {
      const hay = `${e.name} ${e.version} ${e.license} ${KIND_LABEL[e.kind] ?? e.kind} ${e.note}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  }, [data, q]);
  const shown = rows.slice(0, 400);
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title="Open-source licences" description="Dossier is MIT licensed and is built on the work below. Click a line for its licence text." width={720}>
      {error && <div className="rounded-md bg-amber-soft px-3 py-2 text-[12.5px]">{error}</div>}
      {!data && !error && <LoaderCircle className="size-4 animate-spin text-faint" />}
      {data && (
        <div className="space-y-2">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint" />
            <Input aria-label="Search licences" placeholder="Search by name or licence (MIT, Apache, OFL…)" value={q} onChange={(e) => setQ(e.target.value)} className="pl-8" autoFocus />
          </div>
          <div className="text-[12px] text-faint">
            {rows.length} of {data.counts.total} · {data.counts.rust} Rust crates in the app, {data.counts.rust_ai} in the AI helper, {data.counts.npm} npm packages, plus fonts, libraries, data and models · generated {data.generated}
            {rows.length > shown.length && ` · showing the first ${shown.length}, search to narrow`}
          </div>
          {data.notes.map((n) => (
            <div key={n} className="text-[12px] text-muted-foreground">{n}</div>
          ))}
          <div className="divide-y divide-border rounded-md border border-border" data-testid="licence-list">
            {shown.map(({ e, i }) => (
              <div key={i}>
                <button className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-[12.5px] hover:bg-hover" onClick={() => setOpenRow(openRow === i ? null : i)} aria-expanded={openRow === i}>
                  <ChevronRight className={cn('size-3.5 shrink-0 text-faint transition-transform', openRow === i && 'rotate-90')} />
                  <span className="min-w-0 flex-1 truncate">
                    <span className="font-medium">{e.name}</span> <span className="text-faint">{e.version}</span>
                  </span>
                  <span className="shrink-0 text-[11.5px] text-muted-foreground">{KIND_LABEL[e.kind] ?? e.kind}</span>
                  <Pill tone="blue" className="max-w-[200px] shrink-0 truncate">{e.license}</Pill>
                </button>
                {openRow === i && (
                  <div className="space-y-2 bg-muted/40 px-3 py-2 text-[12px]">
                    {e.note && <div>{e.note}</div>}
                    {e.url && <div className="break-all font-mono text-[11px] text-muted-foreground">{e.url}</div>}
                    {e.texts.length === 0 && <div className="text-faint">No licence file ships with it; the licence is {e.license}.</div>}
                    {e.texts.map((t) => (
                      <pre key={t} className="max-h-64 overflow-auto whitespace-pre-wrap rounded bg-code p-2 font-mono text-[11px]">{data.texts[t]}</pre>
                    ))}
                  </div>
                )}
              </div>
            ))}
            {rows.length === 0 && <div className="px-3 py-4 text-center text-[12.5px] text-muted-foreground">Nothing matches.</div>}
          </div>
        </div>
      )}
    </Dialog>
  );
}

/** Settings → About: version, updates, diagnostics, licences. */
export function AboutCard() {
  const toast = useToast();
  const s = useUpdates();
  const [about, setAbout] = useState<AboutInfo | null>(null);
  const [licences, setLicences] = useState(false);
  const [copying, setCopying] = useState(false);
  useEffect(() => void api.about().then(setAbout), []);
  if (!about) return null;
  const checking = s.phase === 'checking';
  return (
    <div className="space-y-3">
      <div className="flex items-center gap-4">
        <div className="min-w-0 flex-1">
          <div className="text-[13px]">
            Dossier <span className="font-mono tabular-nums">{about.version}</span>
            {about.debug && <span className="ml-2 text-[12px] text-faint">(development build)</span>}
          </div>
          <div className="text-[12px] text-faint">{about.os}</div>
        </div>
      </div>
      <div className="flex items-center gap-4 border-t border-border pt-3">
        <div className="min-w-0 flex-1">
          <div className="text-[13px]">Updates</div>
          <div className="text-[12px] text-faint" data-testid="update-status">
            {!about.updates
              ? 'This build cannot update itself. New versions are on the Releases page of the repository.'
              : s.phase === 'checking'
                ? 'Checking…'
                : s.phase === 'none'
                  ? `Dossier is up to date (checked ${relative(s.checkedAt!)}).`
                  : s.phase === 'error'
                    ? `Could not check: ${s.error}`
                    : s.phase === 'available' || s.phase === 'downloading' || s.phase === 'ready' || s.phase === 'installing'
                      ? `Version ${s.version} is available.`
                      : `Checked once a day when Dossier starts${s.checkedAt ? `, last ${relative(s.checkedAt)}` : ''}. Updates come only from the project's GitHub Releases and are installed only when you choose, after their signature is checked.`}
          </div>
          {s.error && s.phase !== 'error' && <div className="text-[12px] text-red">{s.error}</div>}
        </div>
        <UpdateActions s={s} />
        {about.updates && !['downloading', 'ready', 'installing'].includes(s.phase) && (
          <Button size="sm" disabled={checking} onClick={() => void checkForUpdates()}>
            {checking ? <LoaderCircle className="animate-spin" /> : <RefreshCw />} Check for updates
          </Button>
        )}
      </div>
      <div className="flex items-center gap-4 border-t border-border pt-3">
        <div className="min-w-0 flex-1">
          <div className="text-[13px]">Diagnostics</div>
          <div className="text-[12px] text-faint">Copies versions, your PC's processor, memory and graphics card, the AI setup, counts in this vault (numbers only) and recent error messages with paths, names and numbers removed. Nothing is sent: paste it where you choose.</div>
        </div>
        <Button
          size="sm"
          disabled={copying}
          onClick={async () => {
            setCopying(true);
            try {
              await navigator.clipboard.writeText(await api.diagnostics());
              toast('Diagnostics copied. Nothing was sent anywhere; read it before you share it.');
            } catch (e) {
              toast(message(e), 'error');
            } finally {
              setCopying(false);
            }
          }}
        >
          {copying ? <LoaderCircle className="animate-spin" /> : <ClipboardCopy />} Copy diagnostics
        </Button>
      </div>
      <div className="flex items-center gap-4 border-t border-border pt-3">
        <div className="min-w-0 flex-1">
          <div className="text-[13px]">Open-source licences</div>
          <div className="text-[12px] text-faint">Dossier is MIT licensed. The libraries, fonts, data and AI models it uses, with their licences.</div>
        </div>
        <Button size="sm" onClick={() => setLicences(true)}>
          <Scale /> Open-source licences
        </Button>
      </div>
      <LicencesDialog open={licences} onOpenChange={setLicences} />
    </div>
  );
}
