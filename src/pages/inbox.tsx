import { Ban, CalendarClock, Check, CircleAlert, Copy, FileQuestion, FolderOpen, Globe, Hash, Inbox, LoaderCircle, Pause, Play, Plus, Sparkles, UserRound } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { DataTable, PeekPanel, type Column } from '@/components/data-table';
import { DocPreview } from '@/components/doc-preview';
import { PdfPasswordButton, needsPassword } from '@/components/pdf-password';
import { Button, Kbd, Pill, Prop, TagPill, Tip, toneText } from '@/components/ui';
import { api, candUrl, type Candidate, type CandidateState, type InboxCounts } from '@/lib/api';
import { GROUP_TONE, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { bytes, cn, day, folderName, message, plural, relative, shortPath } from '@/lib/utils';

/** "Add sure ones" adds files at or above this; the Sure column is green from the same point. */
const SURE = 0.85;

const TABS: { state: CandidateState; label: string; hint: string }[] = [
  { state: 'pending', label: 'To review', hint: 'Files that look like documents. Add them to the vault or ignore them.' },
  { state: 'not_doc', label: 'Skipped', hint: 'Photos and screenshots that are not documents. Add one by hand if the AI was wrong.' },
  { state: 'duplicate', label: 'Duplicates', hint: 'Exact copies of a file that is already in the vault or in the Inbox.' },
  { state: 'ignored', label: 'Ignored', hint: 'Files you said no to. They are not shown again unless they change.' },
  { state: 'imported', label: 'Added', hint: 'Files already copied into the vault.' },
  { state: 'error', label: 'Errors', hint: 'Files that could not be read (locked, damaged or password protected).' },
];

export function InboxPage() {
  const { inboxVersion, refresh, type, country, progress, go } = useApp();
  const toast = useToast();
  const [tab, setTab] = useState<CandidateState>('pending');
  const [rows, setRows] = useState<Candidate[] | null>(null);
  const [counts, setCounts] = useState<InboxCounts | null>(null);
  const [peek, setPeek] = useState<string | undefined>();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    void api.inbox(tab).then((r) => live && setRows(r));
    void api.inboxCounts().then((c) => live && setCounts(c));
    return () => {
      live = false;
    };
  }, [tab, inboxVersion]);
  useEffect(() => {
    setSelected(new Set());
    setPeek(undefined);
  }, [tab]);

  const act = async (ids: string[], action: 'import' | 'ignore' | 'restore') => {
    if (!ids.length) return;
    setBusy(true);
    // Move the preview to the next row before the list reloads.
    if (peek && ids.includes(peek) && rows) {
      const i = rows.findIndex((r) => r.id === peek);
      const next = rows.slice(i + 1).find((r) => !ids.includes(r.id)) ?? rows.slice(0, i).reverse().find((r) => !ids.includes(r.id));
      setPeek(next?.id);
    }
    setRows((r) => r?.filter((x) => !ids.includes(x.id)) ?? r);
    try {
      const out = await api.inboxBulk(ids, action);
      const verb = action === 'import' ? 'Added to the vault' : action === 'ignore' ? 'Ignored' : 'Moved back to review';
      if (out.ok) toast(`${verb}: ${plural(out.ok, 'file')}.`);
      if (out.errors.length) toast(out.errors.join('\n'), 'error');
      setSelected(new Set());
      refresh();
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };

  // A adds, I ignores the previewed file: one key per decision.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      // No busy check: quick presses must all count (the list updates at once; a repeat is harmless).
      if (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || e.ctrlKey || e.metaKey || !peek || e.repeat) return;
      if (e.key === 'a' && tab !== 'imported') void act([peek], 'import');
      if (e.key === 'i' && tab === 'pending') void act([peek], 'ignore');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const columns: Column<Candidate>[] = useMemo(
    () => [
      {
        id: 'file',
        label: 'Document',
        icon: <FileQuestion />,
        width: 'minmax(240px, 2.2fr)',
        sortable: false,
        render: (c) => {
          const t = type(c.guess?.doc_type ?? 'other');
          const Icon = iconByName(t?.icon);
          return (
            <>
              {c.has_thumb ? (
                <img src={candUrl(c.id, 'thumb')} alt="" loading="lazy" className="size-6 shrink-0 rounded border border-border object-cover" />
              ) : (
                <Icon className={cn('size-4 shrink-0', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} />
              )}
              <span className="min-w-0 truncate font-medium">{c.guess?.title || c.file_name}</span>
            </>
          );
        },
      },
      {
        id: 'type',
        label: 'Looks like',
        icon: <Sparkles />,
        width: 'minmax(130px, 1fr)',
        sortable: false,
        render: (c) => {
          const t = type(c.guess?.doc_type ?? 'other');
          return c.guess ? <Pill tone={GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'}>{t?.label ?? c.guess.doc_type}</Pill> : <span className="text-faint">—</span>;
        },
      },
      {
        id: 'country',
        label: 'Country',
        icon: <Globe />,
        width: '80px',
        sortable: false,
        render: (c) => (c.guess?.country ? <span className="rounded border border-border px-1 font-mono text-[11px] font-bold text-muted-foreground">{c.guess.country}</span> : <span className="text-faint">—</span>),
      },
      { id: 'expiry', label: 'Expires', icon: <CalendarClock />, width: '104px', sortable: false, render: (c) => <span className="text-muted-foreground">{day(c.guess?.expiry_date) || '—'}</span> },
      {
        id: 'sure',
        label: 'Sure',
        icon: <Check />,
        width: '64px',
        sortable: false,
        render: (c) =>
          c.guess ? (
            <Tip label={c.guess.source === 'ai' ? 'How sure the local AI is' : 'From keywords only (AI was off or failed)'}>
              <span className={cn('tabular-nums', c.guess.confidence >= SURE ? 'text-green' : c.guess.confidence >= 0.5 ? 'text-amber' : 'text-red')}>{Math.round(c.guess.confidence * 100)}%</span>
            </Tip>
          ) : (
            <span className="text-faint">—</span>
          ),
      },
      {
        id: 'where',
        label: 'Found in',
        icon: <FolderOpen />,
        width: 'minmax(140px, 1.3fr)',
        wide: true,
        sortable: false,
        render: (c) => (
          <Tip label={c.path}>
            <span className="truncate text-muted-foreground">{shortPath(c.path.slice(0, c.path.length - c.file_name.length - 1), 2)}</span>
          </Tip>
        ),
      },
      ...(tab === 'not_doc' || tab === 'error' || tab === 'duplicate'
        ? [
            {
              id: 'why',
              label: 'Why',
              icon: <CircleAlert />,
              width: 'minmax(140px, 1.2fr)',
              sortable: false,
              render: (c: Candidate) =>
                c.state === 'error' && needsPassword(c.reason) ? (
                  <span className="flex min-w-0 items-center gap-2" onClick={(e) => e.stopPropagation()}>
                    <PdfPasswordButton kind="inbox" id={c.id} onDone={refresh} />
                  </span>
                ) : (
                  <span className="truncate text-faint">{c.reason}</span>
                ),
            } satisfies Column<Candidate>,
          ]
        : []),
    ],
    [type, tab, refresh],
  );

  const current = rows?.find((r) => r.id === peek);
  const sure = rows?.filter((r) => (r.guess?.confidence ?? 0) >= SURE) ?? [];
  const tabInfo = TABS.find((t) => t.state === tab)!;
  const working = progress && progress.phase !== 'idle' && progress.phase !== 'paused';

  return (
    <div className="flex h-full min-w-0">
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-12 shrink-0 items-center gap-3 overflow-hidden border-b border-border px-6">
          <h1 className="shrink-0 font-heading text-[14px] font-bold">Inbox</h1>
          {counts && counts.queued > 0 && (
            <Pill tone="signal" icon={LoaderCircle} spin={!!working}>
              {plural(counts.queued, 'file')} to read
            </Pill>
          )}
          <div className="ml-auto flex items-center gap-2">
            {selected.size > 0 ? (
              <>
                <span className="text-[12px] text-muted-foreground">{selected.size} selected</span>
                {tab !== 'imported' && (
                  <Button size="md" variant="primary" disabled={busy} onClick={() => void act([...selected], 'import')}>
                    <Plus /> Add to vault
                  </Button>
                )}
                {tab === 'pending' && (
                  <Button size="md" disabled={busy} onClick={() => void act([...selected], 'ignore')}>
                    <Ban /> Ignore
                  </Button>
                )}
                {tab === 'ignored' && (
                  <Button size="md" disabled={busy} onClick={() => void act([...selected], 'restore')}>
                    Move back to review
                  </Button>
                )}
              </>
            ) : (
              <>
                {progress?.phase === 'paused' ? (
                  <Button size="md" onClick={() => void api.pause(false)}>
                    <Play /> Resume reading
                  </Button>
                ) : (
                  working && (
                    <Button size="md" onClick={() => void api.pause(true)}>
                      <Pause /> Pause
                    </Button>
                  )
                )}
                {!peek && (
                  <Button size="md" onClick={() => go({ name: 'sources' })}>
                    <FolderOpen /> Sources
                  </Button>
                )}
                {tab === 'pending' && sure.length > 0 && (
                  <Tip label={`Add every file the AI is at least ${SURE * 100}% sure about`}>
                    <Button size="md" variant="primary" disabled={busy} onClick={() => void act(sure.map((r) => r.id), 'import')}>
                      <Check /> Add sure ones ({sure.length})
                    </Button>
                  </Tip>
                )}
              </>
            )}
          </div>
        </header>
        <nav className="flex shrink-0 items-center gap-1 overflow-x-auto overflow-y-hidden border-b border-border px-6">
          {TABS.map((t) => (
            <button
              key={t.state}
              onClick={() => setTab(t.state)}
              className={cn('-mb-px flex h-9 shrink-0 items-center gap-1.5 whitespace-nowrap border-b-2 px-2 text-[13px]', tab === t.state ? 'border-signal font-medium text-foreground' : 'border-transparent text-muted-foreground hover:text-foreground')}
            >
              {t.label}
              {counts && counts[t.state] > 0 && <span className="text-[11.5px] tabular-nums text-faint">{counts[t.state]}</span>}
            </button>
          ))}
        </nav>
        <div className="truncate px-6 pt-2 text-[12px] text-faint" title={tabInfo.hint}>{tabInfo.hint}</div>
        <DataTable
          label="Inbox"
          rows={rows ?? []}
          columns={columns}
          peek={peek}
          onPeek={setPeek}
          selected={selected}
          onSelect={setSelected}
          emptyIcon={Inbox}
          emptyTitle={rows === null ? 'Loading…' : tab === 'pending' ? (counts?.queued ? 'Reading files…' : 'Nothing to review') : 'Nothing here'}
          emptyText={tab === 'pending' && !counts?.queued ? 'Add a folder under Sources, or add files by hand.' : undefined}
          footer={
            <>
              <span className="flex items-center gap-1">
                <Kbd>A</Kbd> add
              </span>
              {tab === 'pending' && (
                <span className="flex items-center gap-1">
                  <Kbd>I</Kbd> ignore
                </span>
              )}
            </>
          }
        />
      </div>
      {current && (
        <PeekPanel
          label={current.file_name}
          onClose={() => setPeek(undefined)}
          toolbar={
            tab !== 'imported' && (
              <>
                {current.state === 'error' && needsPassword(current.reason) && <PdfPasswordButton kind="inbox" id={current.id} onDone={refresh} />}
                {tab === 'pending' && (
                  <Button size="sm" disabled={busy} onClick={() => void act([current.id], 'ignore')}>
                    <Ban /> Ignore <Kbd>I</Kbd>
                  </Button>
                )}
                <Button size="sm" variant="primary" disabled={busy} onClick={() => void act([current.id], 'import')}>
                  <Plus /> Add to vault <Kbd className="border-white/30 bg-transparent text-current">A</Kbd>
                </Button>
              </>
            )
          }
        >
          <CandidateView c={current} countryName={country(current.guess?.country)?.name} />
        </PeekPanel>
      )}
    </div>
  );
}

function CandidateView({ c, countryName }: { c: Candidate; countryName?: string }) {
  const { type } = useApp();
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    setText(null);
    void api.inboxGet(c.id).then((r) => setText(r.text));
  }, [c.id]);
  const g = c.guess;
  const t = type(g?.doc_type ?? 'other');
  const Icon = iconByName(t?.icon);
  return (
    <div className="pb-8">
      <div className="space-y-px px-6 pt-4">
        <div className="font-heading text-[16px] font-bold">{g?.title || c.file_name}</div>
        {g?.summary && <p className="pb-2 text-[13px] text-muted-foreground">{g.summary}</p>}
        <Prop icon={Icon} label="Type">
          {t?.label ?? '—'}
          {g && (
            <span className="ml-1 text-[11.5px] text-faint">
              {g.source === 'ai' ? `AI, ${Math.round(g.confidence * 100)}% sure` : 'keywords only'}
            </span>
          )}
        </Prop>
        <Prop icon={Globe} label="Country">{countryName ?? g?.country ?? '—'}</Prop>
        <Prop icon={UserRound} label="Holder">{g?.holder ?? '—'}</Prop>
        <Prop icon={Hash} label="Number"><span className="font-mono text-[12.5px]">{g?.doc_number ?? '—'}</span></Prop>
        <Prop icon={CalendarClock} label="Dates">
          {g?.issue_date ? `issued ${day(g.issue_date)}` : ''}
          {g?.issue_date && g?.expiry_date ? ' · ' : ''}
          {g?.expiry_date ? `expires ${day(g.expiry_date)}` : !g?.issue_date ? '—' : ''}
        </Prop>
        {g && g.tags.length > 0 && (
          <Prop icon={Hash} label="Tags">
            {g.tags.map((x) => (
              <TagPill key={x} tag={x} />
            ))}
          </Prop>
        )}
        <Prop icon={FolderOpen} label="File">
          <span className="truncate text-muted-foreground" title={c.path}>
            {folderName(c.path)} · {bytes(c.size)} · found {relative(c.found_at)}
          </span>
        </Prop>
        {c.reason && (
          <Prop icon={c.state === 'duplicate' ? Copy : CircleAlert} label="Note">
            <span className="text-muted-foreground">{c.reason}</span>
          </Prop>
        )}
        <div className="pt-1 text-[11.5px] text-faint">You can correct every value after you add it.</div>
      </div>
      <div className="mt-3 border-t border-border">
        <DocPreview id={c.id} ext={c.ext} text={text ?? ''} src={candUrl(c.id, 'file')} viewSrc={candUrl(c.id, 'thumb')} />
      </div>
    </div>
  );
}
