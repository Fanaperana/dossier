import { save } from '@tauri-apps/plugin-dialog';
import { NotebookText, CalendarClock, Clock, FileArchive, FileStack, FileText, Globe, Hash, LayoutGrid, Plus, Rows3, Search, Tag, UserRound, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { DataTable, PeekPanel, useListKeys, type Column, type Group } from '@/components/data-table';
import { DocPanel } from '@/components/doc-panel';
import { DocHover, PageHover } from '@/components/hover-preview';
import { copyLink } from '@/lib/clipboard';
import { pickFiles } from '@/components/sidebar';
import { Button, Empty, Highlight, Pill, Select, TagPill, Tip, toneText } from '@/components/ui';
import { api, fileUrl, type DocFilter, type DocSummary, type PageSummary } from '@/lib/api';
import { GROUP_TONE, STATUS, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, daysUntil, message, plural, relative, untilText } from '@/lib/utils';

type SortKey = 'relevance' | 'title' | 'type' | 'country' | 'holder' | 'expiry' | 'added';
type GroupKey = 'none' | 'type' | 'country' | 'status';

function useDocs(filter: DocFilter, query: string) {
  const { version } = useApp();
  const [rows, setRows] = useState<DocSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    const t = setTimeout(
      () =>
        api.docs({ ...filter, query: query.trim() || undefined }).then(
          (r) => live && (setRows(r), setError(null)),
          (e) => live && setError(message(e)),
        ),
      query ? 200 : 0,
    );
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [JSON.stringify(filter), query, version]);
  return { rows, error };
}

export function ExpiryCell({ d }: { d: DocSummary }) {
  if (!d.expiry_date) return <span className="text-faint">—</span>;
  const s = STATUS[d.status];
  const n = daysUntil(d.expiry_date) ?? 0;
  return (
    <Tip label={`${s.label}: ${day(d.expiry_date)}`}>
      <span className="flex min-w-0 items-center gap-1.5">
        <s.icon className={cn('size-3.5 shrink-0', toneText[s.tone])} />
        <span className={cn('truncate tabular-nums', d.status === 'expired' && 'text-red', d.status === 'expiring' && 'text-amber')}>{untilText(n)}</span>
      </span>
    </Tip>
  );
}

export function DocumentsPage({ filter, title, initialPeek }: { filter: DocFilter; title: string; initialPeek?: string }) {
  const { type, country, go } = useApp();
  const toast = useToast();
  const [query, setQuery] = useState(filter.query ?? '');
  const [sort, setSort] = useState<SortKey>('added');
  const [dir, setDir] = useState<'asc' | 'desc'>('desc');
  const [groupBy, setGroupBy] = useState<GroupKey>('none');
  const [view, setView] = useState<'table' | 'cards'>(() => (localStorage.getItem('dossier-view') as 'table' | 'cards') || 'table');
  const [peek, setPeek] = useState<string | undefined>(initialPeek);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const searchRef = useRef<HTMLInputElement>(null);
  const { query: _ignored, ...baseFilter } = filter;
  const { rows, error } = useDocs(baseFilter, query);
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);

  useEffect(() => {
    setSelected(new Set());
    setPeek(initialPeek);
    setQuery(filter.query ?? '');
  }, [JSON.stringify(filter), initialPeek]);
  useEffect(() => localStorage.setItem('dossier-view', view), [view]);

  // Ctrl+C on the previewed document copies a link to it (paste it into a page).
  useEffect(() => {
    const onCopy = (e: ClipboardEvent) => {
      const t = e.target as HTMLElement;
      if (!peek || t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable || window.getSelection()?.toString()) return;
      const d = rows?.find((r) => r.id === peek);
      if (!d) return;
      e.preventDefault();
      void copyLink('file', d).then(() => toast(`Copied a link to "${d.title}".`));
    };
    document.addEventListener('copy', onCopy);
    return () => document.removeEventListener('copy', onCopy);
  }, [peek, rows, toast]);

  // With a tag filter, pages with the same tag are shown above the table.
  const [tagPages, setTagPages] = useState<PageSummary[]>([]);
  useEffect(() => {
    if (filter.tag) void api.pages(filter.tag).then(setTagPages);
    else setTagPages([]);
  }, [filter.tag]);

  const effectiveSort: SortKey = query.trim() && sort === 'added' ? 'relevance' : sort;
  const sorted = useMemo(() => {
    const list = [...(rows ?? [])];
    if (effectiveSort === 'relevance') return list;
    const key = (d: DocSummary): string => {
      switch (effectiveSort) {
        case 'title':
          return d.title.toLowerCase();
        case 'type':
          return type(d.doc_type)?.label ?? d.doc_type;
        case 'country':
          return d.country ?? '~';
        case 'holder':
          return (d.holder ?? '~').toLowerCase();
        case 'expiry':
          return d.expiry_date ?? '9999';
        default:
          return d.added_at;
      }
    };
    list.sort((a, b) => key(a).localeCompare(key(b)));
    return dir === 'desc' ? list.reverse() : list;
  }, [rows, effectiveSort, dir, type]);

  const groups = useMemo<Group<DocSummary>[] | undefined>(() => {
    if (groupBy === 'none') return undefined;
    const m = new Map<string, DocSummary[]>();
    for (const d of sorted) {
      const k = groupBy === 'type' ? d.doc_type : groupBy === 'country' ? d.country ?? '' : d.status;
      m.set(k, [...(m.get(k) ?? []), d]);
    }
    return [...m.entries()].map(([k, rows]) => ({
      key: k,
      rows,
      label: groupBy === 'type' ? type(k)?.label ?? k : groupBy === 'country' ? (k ? `${country(k)?.name ?? k}` : 'No country') : STATUS[k as keyof typeof STATUS]?.label ?? k,
    }));
  }, [sorted, groupBy, type, country]);

  const onSort = (id: string) => {
    const k = id as SortKey;
    if (k === sort) setDir(dir === 'asc' ? 'desc' : 'asc');
    else {
      setSort(k);
      setDir(k === 'added' ? 'desc' : 'asc');
    }
  };

  const exportSelected = async (format: 'pdf' | 'zip') => {
    const ids = sorted.filter((d) => selected.has(d.id)).map((d) => d.id);
    const path = await save({ defaultPath: `Documents.${format}`, title: 'Export decrypted copies', filters: [{ name: format.toUpperCase(), extensions: [format] }] });
    if (!path) return;
    try {
      const r = await api.docsExport(ids, path, format);
      toast(`Exported ${plural(r.files, 'file')}${r.pages ? `, ${r.pages} pages` : ''} in ${(r.millis / 1000).toFixed(1)} s.${r.skipped.length ? `\nSkipped: ${r.skipped.join('; ')}` : ''}`);
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  const columns: Column<DocSummary>[] = [
    {
      id: 'title',
      label: 'Name',
      icon: <FileText />,
      width: 'minmax(220px, 2.2fr)',
      render: (d) => {
        const t = type(d.doc_type);
        const Icon = iconByName(t?.icon);
        return (
          <>
            <Icon className={cn('size-4 shrink-0', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} />
            <DocHover id={d.id} doc={d}>
              <span className="min-w-0 truncate">
                <Highlight text={d.title} terms={terms} className="font-medium" />
              </span>
            </DocHover>
            {d.ai_state === 'pending' && <span className="size-1.5 shrink-0 animate-pulse rounded-full bg-purple" title="The AI has not read it yet" />}
          </>
        );
      },
    },
    { id: 'type', label: 'Type', icon: <FileStack />, width: 'minmax(120px, 1fr)', render: (d) => <Pill tone={GROUP_TONE[type(d.doc_type)?.group ?? 'Other'] ?? 'gray'}>{type(d.doc_type)?.label ?? d.doc_type}</Pill> },
    {
      id: 'country',
      label: 'Country',
      icon: <Globe />,
      width: '88px',
      render: (d) =>
        d.country ? (
          <Tip label={country(d.country)?.name ?? d.country}>
            <span className="rounded border border-border px-1 font-mono text-[11px] font-bold text-muted-foreground">{d.country}</span>
          </Tip>
        ) : (
          <span className="text-faint">—</span>
        ),
    },
    { id: 'holder', label: 'Holder', icon: <UserRound />, width: 'minmax(110px, 1fr)', render: (d) => <Highlight text={d.holder ?? ''} terms={terms} className="truncate text-muted-foreground" /> },
    { id: 'number', label: 'Number', icon: <Hash />, width: 'minmax(100px, 0.9fr)', wide: true, sortable: false, render: (d) => <span className="truncate font-mono text-[12px] text-muted-foreground">{d.doc_number ?? ''}</span> },
    { id: 'expiry', label: 'Expires', icon: <CalendarClock />, width: '110px', render: (d) => <ExpiryCell d={d} /> },
    {
      id: 'tags',
      label: 'Tags',
      icon: <Tag />,
      width: 'minmax(140px, 1.2fr)',
      wide: true,
      sortable: false,
      render: (d) => d.tags.slice(0, 4).map((t) => <TagPill key={t} tag={t} onClick={() => go({ name: 'docs', filter: { tag: t }, title: `#${t}` })} />),
    },
    { id: 'added', label: 'Added', icon: <Clock />, width: '96px', wide: true, minWindow: 1360, render: (d) => <span className="truncate text-muted-foreground">{relative(d.added_at)}</span> },
  ];

  const filterChips = Object.entries(baseFilter).filter(([, v]) => v !== undefined && v !== '');

  return (
    <div className="flex h-full min-w-0">
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-12 shrink-0 items-center gap-3 overflow-hidden border-b border-border px-6">
          <h1 className="shrink-0 truncate font-heading text-[14px] font-bold">{title}</h1>
          {rows && <span className="text-[12px] tabular-nums text-faint">{rows.length}</span>}
          <div className="relative ml-2 min-w-40 max-w-md flex-1">
            <Search className="pointer-events-none absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-faint" />
            <input
              ref={searchRef}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder='Search words, a name, a number, or "proof of address"'
              className="h-8 w-full rounded-md border border-input bg-card pl-7 pr-7 text-[13px] shadow-xs outline-none placeholder:text-faint focus:border-ring focus:ring-2 focus:ring-ring/25"
            />
            {query && (
              <button aria-label="Clear" onClick={() => setQuery('')} className="absolute right-1.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-faint hover:bg-hover">
                <X className="size-3.5" />
              </button>
            )}
          </div>
          <div className="ml-auto flex items-center gap-2">
            {selected.size > 0 ? (
              <>
                <span className="text-[12px] text-muted-foreground">{selected.size} selected</span>
                <Button size="md" onClick={() => void exportSelected('pdf')}>
                  <FileText /> One PDF
                </Button>
                <Button size="md" onClick={() => void exportSelected('zip')}>
                  <FileArchive /> Zip
                </Button>
              </>
            ) : (
              <>
                {!peek && <Select value={groupBy} onChange={(e) => setGroupBy(e.target.value as GroupKey)} className="h-8 w-32" aria-label="Group by">
                  <option value="none">No groups</option>
                  <option value="type">By type</option>
                  <option value="country">By country</option>
                  <option value="status">By status</option>
                </Select>}
                <div className="flex rounded-md border border-input p-0.5">
                  <Tip label="Table">
                    <button aria-label="Table" onClick={() => setView('table')} className={cn('rounded p-1', view === 'table' ? 'bg-hover text-foreground' : 'text-faint')}>
                      <Rows3 className="size-4" />
                    </button>
                  </Tip>
                  <Tip label="Cards">
                    <button aria-label="Cards" onClick={() => setView('cards')} className={cn('rounded p-1', view === 'cards' ? 'bg-hover text-foreground' : 'text-faint')}>
                      <LayoutGrid className="size-4" />
                    </button>
                  </Tip>
                </div>
                {!peek && <Button size="md" variant="primary" onClick={() => void pickFiles().then((n) => n && toast(`${plural(n, 'file')} added. The worker reads them now.`))}>
                  <Plus /> Add files
                </Button>}
              </>
            )}
          </div>
        </header>
        {filterChips.length > 0 && (
          <div className="flex items-center gap-2 px-6 pt-2 text-[12px] text-muted-foreground">
            Filter:
            {filterChips.map(([k, v]) => (
              <Pill key={k} tone="signal">
                {k === 'doc_type' ? type(String(v))?.label : k === 'country' ? country(String(v))?.name : k === 'tag' ? `#${v}` : k === 'status' ? STATUS[v as keyof typeof STATUS].label : 'Starred'}
              </Pill>
            ))}
            <button onClick={() => go({ name: 'docs', filter: {}, title: 'All documents' })} className="text-faint underline-offset-2 hover:underline">
              Clear
            </button>
          </div>
        )}
        {tagPages.length > 0 && (
          <div className="flex flex-wrap items-center gap-1.5 px-6 pt-2 text-[12px] text-muted-foreground">
            Pages:
            {tagPages.map((p) => (
              <PageHover key={p.id} id={p.id} side="bottom">
                <button onClick={() => go({ name: 'page', id: p.id })} className="flex h-6 items-center gap-1 rounded-md border border-border bg-card px-2 text-[12px] text-foreground hover:bg-hover">
                  {p.icon ? <span>{p.icon}</span> : <NotebookText className="size-3.5 text-faint" />}
                  {p.title}
                </button>
              </PageHover>
            ))}
          </div>
        )}
        {error && <div className="px-6 py-3 text-[13px] text-red">{error}</div>}
        {view === 'table' || !rows ? (
          <DataTable
            label={title}
            rows={rows ? sorted : []}
            groups={groups}
            columns={columns}
            sort={effectiveSort}
            dir={dir}
            onSort={onSort}
            peek={peek}
            onPeek={setPeek}
            selected={selected}
            onSelect={setSelected}
            emptyIcon={FileText}
            emptyTitle={rows === null ? 'Loading…' : query ? 'Nothing matches' : 'No documents here yet'}
            emptyText={rows === null ? undefined : query ? 'Try other words, a number, or a type such as "passport".' : 'Add files, or add a folder under Sources to sweep it.'}
            searchRef={searchRef}
          />
        ) : (
          <CardGrid rows={sorted} peek={peek} onPeek={setPeek} selected={selected} onSelect={setSelected} searchRef={searchRef} />
        )}
      </div>
      {peek && (
        <PeekPanel label="Document" onClose={() => setPeek(undefined)}>
          <DocPanel key={peek} id={peek} onDeleted={() => setPeek(undefined)} />
        </PeekPanel>
      )}
    </div>
  );
}

/** The cards view: the same keys as the table (J/K move the preview, X selects, Enter opens). */
function CardGrid({
  rows,
  peek,
  onPeek,
  selected,
  onSelect,
  searchRef,
}: {
  rows: DocSummary[];
  peek?: string;
  onPeek(id: string | undefined): void;
  selected: Set<string>;
  onSelect(next: Set<string>): void;
  searchRef: RefObject<HTMLInputElement | null>;
}) {
  const { type } = useApp();
  const gridRef = useRef<HTMLDivElement>(null);
  useListKeys({ ordered: rows, peek, onPeek, selected, onSelect, searchRef });
  useEffect(() => {
    if (peek) gridRef.current?.querySelector(`[data-id="${CSS.escape(peek)}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [peek]);
  const toggle = (id: string) => {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    onSelect(next);
  };
  if (!rows.length) return <Empty icon={FileText} title="No documents here yet" />;
  return (
    <div ref={gridRef} className="grid min-h-0 flex-1 auto-rows-min grid-cols-[repeat(auto-fill,minmax(168px,1fr))] gap-3 overflow-auto px-6 py-4">
      {rows.map((d) => {
        const t = type(d.doc_type);
        const Icon = iconByName(t?.icon);
        const s = STATUS[d.status];
        const on = selected.has(d.id);
        return (
          <DocHover key={d.id} id={d.id} doc={d}>
          <div
            data-id={d.id}
            role="button"
            tabIndex={0}
            aria-pressed={peek === d.id}
            onClick={() => onPeek(d.id)}
            onKeyDown={(e) => e.key === 'Enter' && e.target === e.currentTarget && (e.preventDefault(), onPeek(d.id))}
            className={cn('group relative flex cursor-default flex-col overflow-hidden rounded-lg border border-border bg-card text-left outline-none hover:border-input hover:shadow-sm focus-visible:ring-2 focus-visible:ring-ring/40', peek === d.id && 'ring-2 ring-signal/60', on && 'border-signal')}
          >
            <input
              type="checkbox"
              aria-label="Select"
              checked={on}
              onClick={(e) => e.stopPropagation()}
              onChange={() => toggle(d.id)}
              className={cn('absolute left-2 top-2 z-10 size-3.5 accent-[var(--signal)]', !on && 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100')}
            />
            <div className="paper-bg flex h-32 items-center justify-center overflow-hidden">
              {d.has_thumb ? <img src={fileUrl(d.id, 'thumb')} alt="" loading="lazy" className="h-full w-full object-cover object-top" /> : <Icon className={cn('size-8', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} strokeWidth={1.5} />}
            </div>
            <div className="space-y-1 p-2">
              <div className="truncate text-[12.5px] font-medium">{d.title}</div>
              <div className="flex items-center gap-1">
                <span className="truncate text-[11.5px] text-muted-foreground">{t?.label}</span>
                {d.country && <span className="font-mono text-[10px] font-bold text-faint">{d.country}</span>}
                {d.expiry_date && <s.icon className={cn('ml-auto size-3.5 shrink-0', toneText[s.tone])} />}
              </div>
            </div>
          </div>
          </DocHover>
        );
      })}
    </div>
  );
}

