import { ArrowRight, FileArchive, CalendarClock, CalendarX2, Check, FolderSearch, Inbox, Layers, Package, Search, Sparkles, Upload } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { createBackup } from '@/components/backup';
import { DocHover } from '@/components/hover-preview';
import { HomeAiSetup } from '@/components/local-ai';
import { pickFiles } from '@/components/sidebar';
import { Button, Pill, SectionLabel, toneText } from '@/components/ui';
import { api, fileUrl, type DocSummary, type PackCheck } from '@/lib/api';
import { GROUP_TONE, STATUS, iconByName } from '@/lib/meta';
import { allDocs, useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, daysUntil, message, plural, untilText } from '@/lib/utils';

function Stat({ icon: Icon, label, value, tone, onClick }: { icon: typeof Layers; label: string; value: number; tone: string; onClick(): void }) {
  return (
    <button onClick={onClick} className="flex flex-1 items-center gap-3 rounded-lg border border-border bg-card px-4 py-3 text-left hover:bg-hover">
      <Icon className={cn('size-5', tone)} />
      <div>
        <div className="font-heading text-[20px] font-bold tabular-nums leading-none">{value}</div>
        <div className="mt-1 text-[12px] text-muted-foreground">{label}</div>
      </div>
    </button>
  );
}

function Step({ n, done, title, children, action }: { n: number; done: boolean; title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex items-start gap-3 rounded-lg border border-border bg-card p-3">
      <span className={cn('flex size-6 shrink-0 items-center justify-center rounded-full text-[12px] font-bold', done ? 'bg-green-soft text-green' : 'bg-signal-soft text-signal')}>{done ? <Check className="size-3.5" /> : n}</span>
      <div className="min-w-0 flex-1">
        <div className="text-[13px] font-medium">{title}</div>
        <div className="mt-0.5 text-[12.5px] text-muted-foreground">{children}</div>
      </div>
      {action}
    </div>
  );
}

export function HomePage() {
  const { info, facets, go, version, type, progress } = useApp();
  const toast = useToast();
  const [recent, setRecent] = useState<DocSummary[]>([]);
  const [attention, setAttention] = useState<DocSummary[]>([]);
  const [packs, setPacks] = useState<PackCheck[]>([]);
  const [sources, setSources] = useState(0);
  const [q, setQ] = useState('');

  useEffect(() => {
    void api.docs({}).then((all) => {
      setRecent(all.slice(0, 8));
      setAttention(all.filter((d) => d.status === 'expired' || d.status === 'expiring').sort((a, b) => (a.expiry_date ?? '').localeCompare(b.expiry_date ?? '')).slice(0, 8));
    });
    void api.sources().then((s) => setSources(s.length));
    void api.packs().then((ps) => Promise.all(ps.map((p) => api.packCheck(p.id))).then(setPacks));
  }, [version]);

  const empty = facets.total === 0;
  const [lastBackup, setLastBackup] = useState<string | null | undefined>(undefined);
  useEffect(() => void api.settings().then((x) => setLastBackup(x.last_backup), () => {}), []);
  const needsBackup = !empty && lastBackup !== undefined && (!lastBackup || Date.now() - new Date(lastBackup).getTime() > 30 * 86_400_000);
  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-[980px] px-8 py-8">
        <div className="flex items-end gap-3">
          <div className="flex-1">
            <div className="text-[12px] text-faint">{info.name} vault · encrypted on this PC</div>
            <h1 className="mt-1 font-heading text-[22px] font-bold">Find any document in seconds</h1>
          </div>
        </div>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            go({ name: 'docs', filter: { query: q }, title: 'Search' });
          }}
          className="relative mt-4"
        >
          <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint" />
          <input
            autoFocus
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder='Try "passport", "proof of address", "W-2 2025" or a document number'
            className="h-11 w-full rounded-lg border border-input bg-card pl-9 pr-3 text-[14px] shadow-xs outline-none placeholder:text-faint focus:border-ring focus:ring-2 focus:ring-ring/25"
          />
        </form>

        <HomeAiSetup />
        {needsBackup && (
          <div className="mt-4 flex items-center gap-3 rounded-lg border border-amber/40 bg-amber-soft px-3 py-2 text-[13px]">
            <FileArchive className="size-4 shrink-0 text-amber" />
            <span className="flex-1">{lastBackup ? 'Your last backup is more than a month old.' : 'You have no backup yet.'} One encrypted file moves everything to a new PC.</span>
            <Button
              size="sm"
              onClick={async () => {
                try {
                  const m = await createBackup(info.name);
                  if (m) {
                    toast(m);
                    setLastBackup(new Date().toISOString());
                  }
                } catch (e) {
                  toast(message(e), 'error');
                }
              }}
            >
              Create backup…
            </Button>
          </div>
        )}
        {empty ? (
          <div className="mt-8 space-y-2">
            <SectionLabel>Get started</SectionLabel>
            <Step n={1} done={sources > 0} title="Choose where to look" action={<Button size="md" variant={sources ? 'default' : 'primary'} onClick={() => go({ name: 'sources' })}><FolderSearch /> Sources</Button>}>
              Pick folders or whole drives. Dossier looks for photos, scans, PDFs and Office files, and skips system, app and code folders.
            </Step>
            <Step n={2} done={facets.inbox > 0 || (progress?.done ?? 0) > 0} title="Let the local AI read them">
              OCR reads the text. The local AI on this PC names each file, finds the country, the holder and the dates. Nothing leaves this PC.
            </Step>
            <Step n={3} done={false} title="Review the Inbox" action={<Button size="md" onClick={() => go({ name: 'inbox' })}><Inbox /> Inbox</Button>}>
              Add what you want to keep. Each file is copied into the vault, encrypted. Your originals are not moved or changed.
            </Step>
            <div className="pt-2 text-[12.5px] text-muted-foreground">
              Or{' '}
              <button className="text-signal underline-offset-2 hover:underline" onClick={() => void pickFiles().then((n) => n && toast(`${plural(n, 'file')} added.`))}>
                <Upload className="mr-1 inline size-3.5" />
                add files by hand
              </button>
              .
            </div>
          </div>
        ) : (
          <>
            <div className="mt-6 flex gap-3">
              <Stat icon={Layers} label="Documents" value={facets.total} tone="text-blue" onClick={() => go(allDocs)} />
              <Stat icon={Inbox} label="Waiting in the Inbox" value={facets.inbox} tone="text-signal" onClick={() => go({ name: 'inbox' })} />
              <Stat icon={CalendarClock} label="Expire within 90 days" value={facets.expiring} tone="text-amber" onClick={() => go({ name: 'docs', filter: { status: 'expiring' }, title: 'Expiring soon' })} />
              <Stat icon={CalendarX2} label="Expired" value={facets.expired} tone="text-red" onClick={() => go({ name: 'docs', filter: { status: 'expired' }, title: 'Expired' })} />
            </div>

            <div className="mt-8 grid grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)] gap-6">
              <div>
                <SectionLabel>Needs attention</SectionLabel>
                {attention.length === 0 ? (
                  <div className="flex items-center gap-2 rounded-lg border border-dashed border-border p-4 text-[13px] text-muted-foreground">
                    <Check className="size-4 text-green" /> Nothing expires in the next 90 days.
                  </div>
                ) : (
                  <div className="overflow-hidden rounded-lg border border-border">
                    {attention.map((d) => {
                      const s = STATUS[d.status];
                      const n = daysUntil(d.expiry_date) ?? 0;
                      return (
                        <button key={d.id} onClick={() => go({ name: 'docs', filter: {}, title: 'All documents', peek: d.id })} className="flex h-9 w-full items-center gap-2 border-b border-border/70 px-3 text-left text-[13px] last:border-0 hover:bg-hover">
                          <s.icon className={cn('size-4 shrink-0', toneText[s.tone])} />
                          <span className="min-w-0 flex-1 truncate">{d.title}</span>
                          <span className="shrink-0 text-[12px] text-faint">{day(d.expiry_date)}</span>
                          <Pill tone={s.tone}>{untilText(n)}</Pill>
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
              <div>
                <SectionLabel right={<button onClick={() => go({ name: 'packs' })} className="flex items-center gap-1 hover:text-foreground">All packs <ArrowRight className="size-3" /></button>}>Packs</SectionLabel>
                <div className="overflow-hidden rounded-lg border border-border">
                  {packs.slice(0, 6).map((p) => (
                    <button key={p.pack.id} onClick={() => go({ name: 'packs', id: p.pack.id })} className="flex h-9 w-full items-center gap-2 border-b border-border/70 px-3 text-left text-[13px] last:border-0 hover:bg-hover">
                      <Package className={cn('size-4 shrink-0', p.ready ? 'text-green' : 'text-faint')} />
                      <span className="min-w-0 flex-1 truncate">{p.pack.name}</span>
                      <span className="flex gap-0.5">
                        {p.items.filter((i) => !i.item.optional).map((i) => (
                          <span key={i.item.id} className={cn('h-1.5 w-3 rounded-full', i.state === 'ok' ? 'bg-green' : i.state === 'missing' ? 'bg-gray-soft' : 'bg-amber')} />
                        ))}
                      </span>
                      <span className="w-9 text-right text-[12px] tabular-nums text-faint">
                        {p.have}/{p.need}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="mt-8">
              <SectionLabel right={<button onClick={() => go(allDocs)} className="flex items-center gap-1 hover:text-foreground">All documents <ArrowRight className="size-3" /></button>}>Recently added</SectionLabel>
              <div className="grid grid-cols-4 gap-3">
                {recent.map((d) => {
                  const t = type(d.doc_type);
                  const Icon = iconByName(t?.icon);
                  return (
                    <DocHover key={d.id} id={d.id} doc={d}>
                    <button onClick={() => go({ name: 'docs', filter: {}, title: 'All documents', peek: d.id })} className="overflow-hidden rounded-lg border border-border bg-card text-left hover:shadow-sm">
                      <div className="paper-bg flex h-28 items-center justify-center overflow-hidden">
                        {d.has_thumb ? <img src={fileUrl(d.id, 'thumb')} alt="" loading="lazy" className="h-full w-full object-cover object-top" /> : <Icon className={cn('size-7', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} strokeWidth={1.5} />}
                      </div>
                      <div className="p-2">
                        <div className="truncate text-[12.5px] font-medium">{d.title}</div>
                        <div className="flex items-center gap-1 text-[11.5px] text-muted-foreground">
                          {d.ai_state === 'pending' && <Sparkles className="size-3 text-purple" />}
                          <span className="truncate">{t?.label}</span>
                          {d.country && <span className="ml-auto font-mono text-[10px] font-bold text-faint">{d.country}</span>}
                        </div>
                      </div>
                    </button>
                    </DocHover>
                  );
                })}
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
