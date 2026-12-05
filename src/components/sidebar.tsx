import {
  Activity, CalendarClock, CalendarX2, ChevronRight, ChevronsUpDown, FolderSearch, Home, Inbox, KeyRound, Layers, LoaderCircle, Lock, Package, Pause, Plus, Search,
  Settings, Sparkles, Star, FolderLock,
} from 'lucide-react';
import { DropdownMenu } from 'radix-ui';
import { useState, type ReactNode } from 'react';
import { api, type DocFilter } from '@/lib/api';
import { GROUP_TONE, iconByName } from '@/lib/meta';
import { useApp, type Route } from '@/lib/store';
import { cn, modKey, plural, shortPath } from '@/lib/utils';
import { Kbd, tagTone, toneText } from './ui';

function NavItem({ icon, label, count, active, onClick, trailing, depth = 0 }: { icon: ReactNode; label: ReactNode; count?: number; active?: boolean; onClick(): void; trailing?: ReactNode; depth?: number }) {
  return (
    <button
      onClick={onClick}
      className={cn('group flex h-7 w-full items-center gap-2 rounded-md pr-1.5 text-left text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground', active && 'bg-hover font-medium text-foreground')}
      style={{ paddingLeft: 8 + depth * 14 }}
      aria-current={active ? 'page' : undefined}
    >
      <span className="flex size-4 shrink-0 items-center justify-center [&_svg]:size-4">{icon}</span>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {trailing}
      {count !== undefined && count > 0 && <span className="text-[11.5px] tabular-nums text-faint">{count}</span>}
    </button>
  );
}

function Section({ title, children, initiallyOpen = true }: { title: string; children: ReactNode; initiallyOpen?: boolean }) {
  const [open, setOpen] = useState(initiallyOpen);
  return (
    <div className="mt-4">
      <button onClick={() => setOpen(!open)} className="group flex h-6 w-full items-center gap-1 px-2 text-[11.5px] font-medium text-faint hover:text-muted-foreground">
        {title}
        <ChevronRight className={cn('size-3 opacity-0 transition group-hover:opacity-100', open && 'rotate-90')} />
      </button>
      {open && <div className="mt-0.5 space-y-px">{children}</div>}
    </div>
  );
}

function sameFilter(route: Route, f: DocFilter) {
  if (route.name !== 'docs') return false;
  const a = route.filter;
  return !a.query && a.doc_type === f.doc_type && a.country === f.country && a.tag === f.tag && a.status === f.status && a.starred === f.starred;
}

function WorkspaceSwitcher() {
  const { info, lock } = useApp();
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger className="flex h-12 w-full items-center gap-2 px-3 text-left outline-none hover:bg-hover">
        <span className="flex size-6 shrink-0 items-center justify-center rounded-md bg-signal text-white dark:text-black">
          <FolderLock className="size-3.5" />
        </span>
        <div className="min-w-0 flex-1 leading-tight">
          <div className="truncate font-heading text-[13px] font-bold">{info.name}</div>
          <div className="truncate text-[11px] text-muted-foreground" title={info.dir}>
            {shortPath(info.dir, 2)}
          </div>
        </div>
        <ChevronsUpDown className="size-3.5 shrink-0 text-faint" />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="start" sideOffset={4} className="z-50 w-64 rounded-lg border border-border bg-card p-1 text-[13px] shadow-lg animate-in fade-in">
          <DropdownMenu.Label className="px-2 py-1 text-[11.5px] text-faint">{plural(info.documents, 'document')} · encrypted</DropdownMenu.Label>
          <DropdownMenu.Item onSelect={lock} className="flex h-8 cursor-default items-center gap-2 rounded-md px-2 outline-none data-[highlighted]:bg-hover">
            <Lock className="size-4 text-muted-foreground" /> Lock now
          </DropdownMenu.Item>
          <DropdownMenu.Item onSelect={lock} className="flex h-8 cursor-default items-center gap-2 rounded-md px-2 outline-none data-[highlighted]:bg-hover">
            <Layers className="size-4 text-muted-foreground" /> Switch or create vault…
          </DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

const PHASE: Record<string, string> = {
  sweeping: 'Looking for files',
  reading: 'Reading',
  understanding: 'AI is reading',
  indexing: 'Indexing for search',
  paused: 'Paused',
};

function WorkerStatus() {
  const { progress, go } = useApp();
  if (!progress || progress.phase === 'idle') return null;
  const paused = progress.phase === 'paused';
  return (
    <button onClick={() => go({ name: 'inbox' })} className="mx-2 mb-2 flex items-start gap-2 rounded-md border border-border bg-card p-2 text-left text-[12px] hover:bg-hover">
      {paused ? <Pause className="mt-px size-3.5 shrink-0 text-amber" /> : progress.phase === 'understanding' ? <Sparkles className="mt-px size-3.5 shrink-0 animate-pulse text-purple" /> : <LoaderCircle className="mt-px size-3.5 shrink-0 animate-spin text-signal" />}
      <div className="min-w-0 flex-1">
        <div className="font-medium">{PHASE[progress.phase] ?? progress.phase}</div>
        <div className="truncate text-faint">
          {progress.phase === 'sweeping' ? plural(progress.swept_files, 'file') + ' seen' : progress.current ?? ''}
          {progress.queued > 1 && progress.phase !== 'sweeping' ? ` · ${progress.queued} left` : ''}
        </div>
      </div>
    </button>
  );
}

export function Sidebar({ onSearch }: { onSearch(): void }) {
  const { facets, route, go, type, country, lock } = useApp();
  const docs = (filter: DocFilter, title: string) => go({ name: 'docs', filter, title });
  return (
    <aside className="flex h-full w-[248px] shrink-0 flex-col border-r border-border bg-sidebar" aria-label="Sidebar">
      <WorkspaceSwitcher />
      <div className="px-2">
        <button onClick={onSearch} className="flex h-7 w-full items-center gap-2 rounded-md px-2 text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground">
          <Search className="size-4" />
          <span className="flex-1 text-left">Search</span>
          <Kbd>{modKey}</Kbd>
          <Kbd>K</Kbd>
        </button>
        <NavItem icon={<Home />} label="Home" active={route.name === 'home'} onClick={() => go({ name: 'home' })} />
        <NavItem icon={<Layers />} label="All documents" count={facets.total} active={sameFilter(route, {})} onClick={() => docs({}, 'All documents')} />
        <NavItem
          icon={<Inbox />}
          label="Inbox"
          active={route.name === 'inbox'}
          onClick={() => go({ name: 'inbox' })}
          trailing={facets.inbox > 0 ? <span className="rounded bg-signal-soft px-1 text-[11px] font-medium tabular-nums text-signal">{facets.inbox}</span> : undefined}
        />
        <NavItem icon={<Package />} label="Packs" active={route.name === 'packs'} onClick={() => go({ name: 'packs' })} />
        <NavItem icon={<FolderSearch />} label="Sources" active={route.name === 'sources'} onClick={() => go({ name: 'sources' })} />
        <NavItem icon={<KeyRound />} label="Delegation" active={route.name === 'delegation'} onClick={() => go({ name: 'delegation' })} />
        <NavItem icon={<Activity />} label="Activity" active={route.name === 'activity'} onClick={() => go({ name: 'activity' })} />
        <NavItem icon={<Settings />} label="Settings" active={route.name === 'settings'} onClick={() => go({ name: 'settings' })} />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-4">
        <Section title="Status">
          <NavItem icon={<CalendarClock className="text-amber" />} label="Expiring soon" count={facets.expiring} active={sameFilter(route, { status: 'expiring' })} onClick={() => docs({ status: 'expiring' }, 'Expiring soon')} />
          <NavItem icon={<CalendarX2 className="text-red" />} label="Expired" count={facets.expired} active={sameFilter(route, { status: 'expired' })} onClick={() => docs({ status: 'expired' }, 'Expired')} />
          <NavItem icon={<Star className="text-amber" />} label="Starred" count={facets.starred} active={sameFilter(route, { starred: true })} onClick={() => docs({ starred: true }, 'Starred')} />
        </Section>
        {facets.types.length > 0 && (
          <Section title="Types">
            {facets.types.map((f) => {
              const t = type(f.key);
              const Icon = iconByName(t?.icon);
              return (
                <NavItem
                  key={f.key}
                  icon={<Icon className={toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray']} />}
                  label={t?.label ?? f.key}
                  count={f.count}
                  active={sameFilter(route, { doc_type: f.key })}
                  onClick={() => docs({ doc_type: f.key }, t?.label ?? f.key)}
                />
              );
            })}
          </Section>
        )}
        {facets.countries.length > 0 && (
          <Section title="Countries">
            {facets.countries.map((f) => (
              <NavItem
                key={f.key}
                icon={<span className="font-mono text-[10px] font-bold text-muted-foreground">{f.key}</span>}
                label={country(f.key)?.name ?? f.key}
                count={f.count}
                active={sameFilter(route, { country: f.key })}
                onClick={() => docs({ country: f.key }, country(f.key)?.name ?? f.key)}
              />
            ))}
          </Section>
        )}
        {facets.tags.length > 0 && (
          <Section title="Tags">
            {facets.tags.map((f) => (
              <NavItem
                key={f.key}
                icon={<span className={cn('text-[13px] font-semibold', toneText[tagTone(f.key)])}>#</span>}
                label={f.key}
                count={f.count}
                active={sameFilter(route, { tag: f.key })}
                onClick={() => docs({ tag: f.key }, `#${f.key}`)}
              />
            ))}
          </Section>
        )}
      </div>
      <WorkerStatus />
      <div className="flex items-center gap-px border-t border-border p-2">
        <button onClick={() => void pickFiles()} className="flex h-7 flex-1 items-center gap-2 rounded-md px-2 text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground">
          <Plus className="size-4" /> Add files
        </button>
        <button onClick={lock} title="Lock the vault" className="flex h-7 items-center gap-1.5 rounded-md px-2 text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground">
          <Lock className="size-3.5" /> Lock
        </button>
      </div>
    </aside>
  );
}

/** File picker → add to the vault (the worker reads and files them). */
export async function pickFiles() {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({
    multiple: true,
    title: 'Add documents to the vault',
    filters: [{ name: 'Documents', extensions: ['pdf', 'jpg', 'jpeg', 'png', 'heic', 'heif', 'tif', 'tiff', 'webp', 'bmp', 'docx', 'xlsx', 'odt', 'txt'] }],
  });
  const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
  if (paths.length) await api.addFiles(paths);
  return paths.length;
}
