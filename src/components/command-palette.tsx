import { Command } from 'cmdk';
import { Activity, ClipboardPaste, FilePlus2, FolderSearch, Home, Inbox, KeyRound, Layers, Lock, Moon, NotebookText, Package, Plus, RefreshCw, Settings, Sparkles, Sun } from 'lucide-react';
import { Dialog } from 'radix-ui';
import { useEffect, useState, type ReactNode } from 'react';
import { api, type DocSummary, type PageSummary } from '@/lib/api';
import { GROUP_TONE, iconByName } from '@/lib/meta';
import { allDocs, useApp } from '@/lib/store';
import { setTheme } from '@/lib/theme';
import { useToast } from '@/lib/toast';
import { cn, looksLikeQuestion, modKey } from '@/lib/utils';
import { docDetails } from './editor/link-details';
import { PASTE_EVENT, readClipboard } from './paste-catcher';
import { pickFiles } from './sidebar';
import { toneText } from './ui';

const itemClass = 'flex h-8 cursor-default items-center gap-2 rounded-md px-2 text-[13px] data-[selected=true]:bg-hover [&_svg]:size-4 [&_svg]:shrink-0';
const groupClass = '[&_[cmdk-group-heading]]:px-2 [&_[cmdk-group-heading]]:py-1 [&_[cmdk-group-heading]]:text-[11.5px] [&_[cmdk-group-heading]]:text-faint';

export function CommandPalette({ open, setOpen }: { open: boolean; setOpen(v: boolean): void }) {
  const { go, type, lock } = useApp();
  const toast = useToast();
  const [q, setQ] = useState('');
  const [hits, setHits] = useState<DocSummary[]>([]);
  const [pageHits, setPageHits] = useState<PageSummary[]>([]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setOpen(!open);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, setOpen]);

  useEffect(() => {
    if (!open) return setQ('');
    let live = true;
    const t = setTimeout(
      () =>
        void api.searchAll(q, 10).then((r) => {
          if (!live) return;
          setHits(r.docs);
          setPageHits(r.pages.slice(0, 6));
        }),
      q ? 150 : 0,
    );
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [q, open]);

  const run = (action: () => void) => () => {
    setOpen(false);
    action();
  };
  const item = (value: string, icon: ReactNode, label: ReactNode, action: () => void) => (
    <Command.Item key={value} value={value} onSelect={run(action)} className={itemClass}>
      {icon}
      {label}
    </Command.Item>
  );

  // Enter runs the first item. A search opens the top document; Ask comes first only for a question.
  const showAsk = q.trim().length > 2;
  const askFirst = showAsk && looksLikeQuestion(q);
  const askGroup = showAsk && (
    <Command.Group heading="Ask" className={groupClass}>
      {item('ask-ai', <Sparkles className="text-purple" />, <span>Ask Dossier: <span className="text-muted-foreground">{q}</span></span>, () => go({ name: 'ask', question: q }))}
    </Command.Group>
  );
  // Results arrive after a short delay: select the top item again when they do, so Enter opens it.
  const [selected, setSelected] = useState('');
  // Type, plus whatever tells apart documents with the same title ("…5432"), as in the [[ picker.
  const details = docDetails(hits, (id) => type(id)?.label ?? id);
  const top = askFirst ? 'ask-ai' : hits[0] ? `doc-${hits[0].id}` : pageHits[0] ? `page-${pageHits[0].id}` : showAsk ? 'ask-ai' : '';
  useEffect(() => {
    if (top) setSelected(top);
  }, [top]);

  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/35" />
        <Dialog.Content aria-describedby={undefined} className="fixed left-1/2 top-[14%] z-50 w-[600px] max-w-[calc(100vw-32px)] -translate-x-1/2 overflow-hidden rounded-xl border border-border bg-popover shadow-xl">
          <Dialog.Title className="sr-only">Search</Dialog.Title>
          <Command loop shouldFilter={false} value={selected} onValueChange={setSelected}>
            <Command.Input value={q} onValueChange={setQ} autoFocus placeholder="Find a document, or type a command…" className="h-11 w-full border-b border-border bg-transparent px-3 text-[14px] outline-none placeholder:text-faint" />
            <Command.List className="max-h-[420px] overflow-auto p-1">
              <Command.Empty className="py-6 text-center text-[13px] text-muted-foreground">No results.</Command.Empty>
              {askFirst && askGroup}
              {hits.length > 0 && (
                <Command.Group heading={q ? 'Documents' : 'Recent documents'} className={groupClass}>
                  {hits.map((d, i) => {
                    const t = type(d.doc_type);
                    const Icon = iconByName(t?.icon);
                    return item(
                      `doc-${d.id}`,
                      <Icon className={cn(toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} />,
                      <>
                        <span className="min-w-0 flex-1 truncate">{d.title}</span>
                        <span className="max-w-[55%] shrink-0 truncate text-[11.5px] text-faint">{details[i]}</span>
                        {d.country && <span className="font-mono text-[10px] font-bold text-faint">{d.country}</span>}
                      </>,
                      () => go({ name: 'docs', filter: {}, title: 'All documents', peek: d.id }),
                    );
                  })}
                  {q.trim() && item('all-results', <Layers />, <span className="text-muted-foreground">See all results for “{q}”</span>, () => go({ name: 'docs', filter: { query: q }, title: 'Search' }))}
                </Command.Group>
              )}
              {pageHits.length > 0 && (
                <Command.Group heading="Pages" className={groupClass}>
                  {pageHits.map((p) =>
                    item(`page-${p.id}`, p.icon ? <span className="w-4 text-center">{p.icon}</span> : <NotebookText className="text-faint" />, <span className="min-w-0 flex-1 truncate">{p.title}</span>, () => go({ name: 'page', id: p.id })),
                  )}
                </Command.Group>
              )}
              {!askFirst && askGroup}
              {(
                [
                  ['go home', <Home />, 'Home', () => go({ name: 'home' })],
                  ['ask dossier ai question', <Sparkles />, 'Ask Dossier', () => go({ name: 'ask' })],
                  ['go pages notes', <NotebookText />, 'Pages', () => go({ name: 'pages' })],
                  [
                    'new page note write',
                    <FilePlus2 />,
                    'New page',
                    () => void api.apply({ op: 'save_page', page: { id: '', title: 'Untitled', icon: '', body: '', tags: [], starred: false } }).then((o) => go({ name: 'page', id: String(o.id) })),
                  ],
                  ['go all documents', <Layers />, 'All documents', () => go(allDocs)],
                  ['go inbox review', <Inbox />, 'Inbox', () => go({ name: 'inbox' })],
                  ['go packs checklist visa', <Package />, 'Packs', () => go({ name: 'packs' })],
                  ['go sources folders', <FolderSearch />, 'Sources', () => go({ name: 'sources' })],
                  ['go delegation token mcp', <KeyRound />, 'Delegation', () => go({ name: 'delegation' })],
                  ['go activity audit', <Activity />, 'Activity', () => go({ name: 'activity' })],
                  ['go settings', <Settings />, 'Settings', () => go({ name: 'settings' })],
                  ['add files upload', <Plus />, 'Add files…', () => void pickFiles()],
                  [
                    'paste from clipboard',
                    <ClipboardPaste />,
                    'Paste from clipboard…',
                    () =>
                      void readClipboard().then((clip) =>
                        clip ? window.dispatchEvent(new CustomEvent(PASTE_EVENT, { detail: clip })) : toast(`The clipboard is empty or could not be read. Press ${modKey} V in the window instead.`, 'error'),
                      ),
                  ],
                  ['sweep now scan', <RefreshCw />, 'Sweep sources now', () => void api.sweep()],
                  ['light theme', <Sun />, 'Light theme', () => setTheme('light')],
                  ['dark theme', <Moon />, 'Dark theme', () => setTheme('dark')],
                  ['lock vault', <Lock />, 'Lock the vault', lock],
                ] as const
              )
                .filter(([v]) => !q.trim() || v.includes(q.trim().toLowerCase()))
                .map(([v, icon, label, action]) => (
                  <Command.Group key={v} className={groupClass}>
                    {item(v, icon, label, action)}
                  </Command.Group>
                ))}
            </Command.List>
          </Command>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
