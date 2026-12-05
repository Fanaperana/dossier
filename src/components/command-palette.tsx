import { Command } from 'cmdk';
import { Activity, FolderSearch, Home, Inbox, KeyRound, Layers, Lock, Moon, Package, Plus, RefreshCw, Settings, Sun } from 'lucide-react';
import { Dialog } from 'radix-ui';
import { useEffect, useState, type ReactNode } from 'react';
import { api, type DocSummary } from '@/lib/api';
import { GROUP_TONE, iconByName } from '@/lib/meta';
import { allDocs, useApp } from '@/lib/store';
import { setTheme } from '@/lib/theme';
import { cn } from '@/lib/utils';
import { pickFiles } from './sidebar';
import { toneText } from './ui';

const itemClass = 'flex h-8 cursor-default items-center gap-2 rounded-md px-2 text-[13px] data-[selected=true]:bg-hover [&_svg]:size-4 [&_svg]:shrink-0';
const groupClass = '[&_[cmdk-group-heading]]:px-2 [&_[cmdk-group-heading]]:py-1 [&_[cmdk-group-heading]]:text-[11.5px] [&_[cmdk-group-heading]]:text-faint';

export function CommandPalette({ open, setOpen }: { open: boolean; setOpen(v: boolean): void }) {
  const { go, type, lock } = useApp();
  const [q, setQ] = useState('');
  const [hits, setHits] = useState<DocSummary[]>([]);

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
    const t = setTimeout(() => void api.docs(q.trim() ? { query: q } : {}).then((r) => live && setHits(r.slice(0, 12))), q ? 150 : 0);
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

  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/35" />
        <Dialog.Content aria-describedby={undefined} className="fixed left-1/2 top-[14%] z-50 w-[600px] max-w-[calc(100vw-32px)] -translate-x-1/2 overflow-hidden rounded-xl border border-border bg-popover shadow-xl">
          <Dialog.Title className="sr-only">Search</Dialog.Title>
          <Command loop shouldFilter={false}>
            <Command.Input value={q} onValueChange={setQ} autoFocus placeholder="Find a document, or type a command…" className="h-11 w-full border-b border-border bg-transparent px-3 text-[14px] outline-none placeholder:text-faint" />
            <Command.List className="max-h-[420px] overflow-auto p-1">
              <Command.Empty className="py-6 text-center text-[13px] text-muted-foreground">No results.</Command.Empty>
              {hits.length > 0 && (
                <Command.Group heading={q ? 'Documents' : 'Recent documents'} className={groupClass}>
                  {hits.map((d) => {
                    const t = type(d.doc_type);
                    const Icon = iconByName(t?.icon);
                    return item(
                      `doc-${d.id}`,
                      <Icon className={cn(toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} />,
                      <>
                        <span className="min-w-0 flex-1 truncate">{d.title}</span>
                        <span className="text-[11.5px] text-faint">{t?.label}</span>
                        {d.country && <span className="font-mono text-[10px] font-bold text-faint">{d.country}</span>}
                      </>,
                      () => go({ name: 'docs', filter: {}, title: 'All documents', peek: d.id }),
                    );
                  })}
                  {q.trim() && item('all-results', <Layers />, <span className="text-muted-foreground">See all results for “{q}”</span>, () => go({ name: 'docs', filter: { query: q }, title: 'Search' }))}
                </Command.Group>
              )}
              {(
                [
                  ['go home', <Home />, 'Home', () => go({ name: 'home' })],
                  ['go all documents', <Layers />, 'All documents', () => go(allDocs)],
                  ['go inbox review', <Inbox />, 'Inbox', () => go({ name: 'inbox' })],
                  ['go packs checklist visa', <Package />, 'Packs', () => go({ name: 'packs' })],
                  ['go sources folders', <FolderSearch />, 'Sources', () => go({ name: 'sources' })],
                  ['go delegation token mcp', <KeyRound />, 'Delegation', () => go({ name: 'delegation' })],
                  ['go activity audit', <Activity />, 'Activity', () => go({ name: 'activity' })],
                  ['go settings', <Settings />, 'Settings', () => go({ name: 'settings' })],
                  ['add files upload', <Plus />, 'Add files…', () => void pickFiles()],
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
