import { save } from '@tauri-apps/plugin-dialog';
import { BookOpen, Check, ChevronRight, CircleAlert, Download, FileDown, FileText, LoaderCircle, MoreHorizontal, NotebookText, PanelRight, Pencil, Plus, Sparkles, Star, Trash2, Vault } from 'lucide-react';
import { DropdownMenu, Popover } from 'radix-ui';
import { useCallback, useEffect, useRef, useState } from 'react';
import { PageCodeEditor, type PageCodeEditorHandle } from '@/components/editor/cm-editor';
import { markdownToDocx, safeFileName } from '@/components/editor/export';
import { linkedDocIds, type LinkKind } from '@/components/editor/links';
import { MarkdocView } from '@/components/editor/markdoc-view';
import { AskAiDialog, RelatedPanel } from '@/components/editor/panels';
import { PageHover } from '@/components/hover-preview';
import { TagInput } from '@/components/tag-input';
import { Button, Dialog, Empty, Prop, TagPill, Tip } from '@/components/ui';
import { api, type Page, type PageSummary } from '@/lib/api';
import { importFiles, linkText, nameFor } from '@/lib/clipboard';
import { useApp, useLeaveGuard } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, message, plural, relative } from '@/lib/utils';
import '@/components/editor/editor.css';

const ICONS = ['📄', '📝', '📌', '✈️', '🏠', '🧾', '💼', '🏦', '🩺', '🎓', '🚗', '🛂', '🪪', '📦', '🗂️', '📅', '✅', '⭐', '❗', '💡', '🔒', '🇺🇸', '🇹🇭', '🌏', '👪', '🐶', '🏥', '⚖️', '🧳', '💳'];

type SaveState = 'saved' | 'dirty' | 'saving' | 'error';

function IconPicker({ icon, onPick }: { icon: string; onPick(icon: string): void }) {
  const [open, setOpen] = useState(false);
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button className={cn('flex size-14 items-center justify-center rounded-lg text-[38px] leading-none hover:bg-hover', !icon && 'size-8 text-[13px] text-faint opacity-70')} aria-label="Change the icon">
          {icon || (
            <span className="flex items-center gap-1 whitespace-nowrap">
              <Plus className="size-3.5" /> Icon
            </span>
          )}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="start" sideOffset={4} className="z-50 w-[272px] rounded-lg border border-border bg-popover p-2 shadow-lg animate-in fade-in">
          <div className="grid grid-cols-8 gap-0.5">
            {ICONS.map((e) => (
              <button
                key={e}
                onClick={() => {
                  onPick(e);
                  setOpen(false);
                }}
                className="flex size-8 items-center justify-center rounded text-[18px] hover:bg-hover"
              >
                {e}
              </button>
            ))}
          </div>
          {icon && (
            <button
              onClick={() => {
                onPick('');
                setOpen(false);
              }}
              className="mt-1 w-full rounded px-2 py-1 text-left text-[12.5px] text-muted-foreground hover:bg-hover"
            >
              Remove icon
            </button>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

const menuItem = 'flex h-8 cursor-default items-center gap-2 rounded-md px-2 outline-none data-[highlighted]:bg-hover [&_svg]:size-4 [&_svg]:text-muted-foreground';

/** A Notion-like page: icon, title, tags, then the live-preview editor or the read view. */
export function PageEditor({ id }: { id: string }) {
  const { go, refresh, type } = useApp();
  const toast = useToast();
  const [page, setPage] = useState<Page | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [state, setState] = useState<SaveState>('saved');
  const [mode, setMode] = useState<'edit' | 'read'>('edit');
  const [side, setSide] = useState(() => localStorage.getItem('dossier-page-side') !== 'closed');
  const [askOpen, setAskOpen] = useState(false);
  const [askSel, setAskSel] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [relatedTick, setRelatedTick] = useState(0);
  const editor = useRef<PageCodeEditorHandle>(null);
  const current = useRef<Page | null>(null);
  const timer = useRef<number | null>(null);
  const saving = useRef<Promise<void> | null>(null);
  // Only a changed page is saved: opening a link or the read view must not bump "Edited".
  const dirty = useRef(false);

  useEffect(() => {
    let live = true;
    api.page(id).then(
      (p) => {
        if (!live) return;
        current.current = p;
        setPage(p);
      },
      (e) => live && setError(message(e)),
    );
    return () => {
      live = false;
    };
  }, [id]);
  useEffect(() => localStorage.setItem('dossier-page-side', side ? 'open' : 'closed'), [side]);

  const saveNow = useCallback(async () => {
    if (timer.current) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
    const p = current.current;
    if (!p || !dirty.current) return;
    dirty.current = false;
    await saving.current;
    setState('saving');
    const run = (async () => {
      try {
        await api.apply({ op: 'save_page', page: { id: p.id, title: p.title.trim() || 'Untitled', icon: p.icon, body: p.body, tags: p.tags, starred: p.starred } });
        if (current.current === p) setState('saved');
        else setState('dirty');
        setRelatedTick((n) => n + 1);
        refresh();
      } catch (e) {
        dirty.current = true;
        setState('error');
        toast(message(e), 'error');
      }
    })();
    saving.current = run;
    await run;
  }, [refresh, toast]);

  const update = useCallback(
    (patch: Partial<Page>) => {
      const p = current.current;
      if (!p) return;
      const next = { ...p, ...patch };
      current.current = next;
      dirty.current = true;
      setPage(next);
      setState('dirty');
      if (timer.current) window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void saveNow(), 700);
    },
    [saveNow],
  );

  // Leaving with edits that are not saved yet (a failed save, or typing in the last 700 ms before
  // Lock or closing the window): save first, and ask only if that fails.
  useLeaveGuard(
    () => dirty.current || timer.current !== null,
    async () => {
      await saveNow();
      return !dirty.current;
    },
    true,
  );

  // Save what is pending when the page closes.
  useEffect(
    () => () => {
      if (timer.current) void saveNow();
    },
    [saveNow],
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
        e.preventDefault();
        void saveNow();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [saveNow]);

  const open = useCallback(
    async (kind: LinkKind, target: string) => {
      await saveNow();
      if (kind === 'file') go({ name: 'docs', filter: {}, title: 'All documents', peek: target });
      else go({ name: 'page', id: target });
    },
    [go, saveNow],
  );

  const onPasteFiles = useCallback(
    async (files: File[]) => {
      try {
        const ids = await importFiles(files);
        toast(`${plural(ids.length, 'file')} added to the vault. The AI reads ${ids.length === 1 ? 'it' : 'them'} in the background.`);
        return ids.map((docId, i) => linkText('file', docId, nameFor(files[i]!).replace(/\.[^.]+$/, ''))).join(' ');
      } catch (e) {
        toast(message(e), 'error');
        return '';
      }
    },
    [toast],
  );

  const exportFile = async (format: 'md' | 'docx') => {
    const p = current.current;
    if (!p) return;
    const path = await save({ defaultPath: `${safeFileName(p.title)}.${format}`, title: 'Export the page', filters: [{ name: format === 'md' ? 'Markdown' : 'Word', extensions: [format] }] });
    if (!path) return;
    try {
      const bytes = format === 'md' ? new TextEncoder().encode(`# ${p.title}\n\n${p.body}`) : await markdownToDocx(p.title, p.body);
      await api.writeExport(path, bytes);
      toast(`Exported to ${path}`);
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  const saveToVault = async () => {
    const p = current.current;
    if (!p) return;
    try {
      const bytes = await markdownToDocx(p.title, p.body);
      const docId = await api.importBytes(`${safeFileName(p.title)}.docx`, bytes, { title: p.title, tags: p.tags });
      update({ body: `${p.body.replace(/\s+$/, '')}\n\nSaved as Word: ${linkText('file', docId, p.title)}\n` });
      editor.current?.setValue(current.current?.body ?? '');
      toast('Saved to the vault as a Word document (encrypted).');
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  if (error) return <Empty icon={CircleAlert} title="This page could not be opened">{error}</Empty>;
  if (!page) {
    return (
      <div className="flex h-full items-center justify-center gap-2 text-[13px] text-muted-foreground">
        <LoaderCircle className="size-4 animate-spin" /> Decrypting…
      </div>
    );
  }

  const status = { saved: 'Saved', dirty: 'Editing…', saving: 'Saving…', error: 'Not saved' }[state];
  const links = linkedDocIds(page.body).length;

  return (
    <div className="flex h-full min-w-0">
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-12 shrink-0 items-center gap-2 overflow-hidden border-b border-border px-4">
          <button onClick={() => void saveNow().then(() => go({ name: 'pages' }))} className="shrink-0 rounded px-1.5 py-0.5 text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground">
            Pages
          </button>
          <ChevronRight className="size-3.5 shrink-0 text-faint" />
          <span className="min-w-0 truncate text-[13px] font-medium">
            {page.icon && <span className="mr-1">{page.icon}</span>}
            {page.title || 'Untitled'}
          </span>
          <span className={cn('ml-2 flex shrink-0 items-center gap-1 text-[12px]', state === 'error' ? 'text-red' : 'text-faint')}>
            {state === 'saving' ? <LoaderCircle className="size-3 animate-spin" /> : state === 'saved' ? <Check className="size-3" /> : null}
            {status}
          </span>
          <div className="ml-auto flex shrink-0 items-center gap-1">
            <div className="flex rounded-md border border-input p-0.5">
              <Tip label="Edit">
                <button aria-label="Edit" onClick={() => setMode('edit')} className={cn('rounded p-1', mode === 'edit' ? 'bg-hover text-foreground' : 'text-faint')}>
                  <Pencil className="size-3.5" />
                </button>
              </Tip>
              <Tip label="Read view">
                <button
                  aria-label="Read view"
                  onClick={() => {
                    void saveNow();
                    setMode('read');
                  }}
                  className={cn('rounded p-1', mode === 'read' ? 'bg-hover text-foreground' : 'text-faint')}
                >
                  <BookOpen className="size-3.5" />
                </button>
              </Tip>
            </div>
            <DropdownMenu.Root>
              <DropdownMenu.Trigger asChild>
                <Button size="md" disabled={mode !== 'edit'}>
                  <Plus /> Link
                </Button>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content align="end" sideOffset={4} className="z-50 w-52 rounded-lg border border-border bg-popover p-1 text-[13px] shadow-lg">
                  <DropdownMenu.Item className={menuItem} onSelect={() => setTimeout(() => editor.current?.startLink('file'), 0)}>
                    <FileText /> Link a document
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={menuItem} onSelect={() => setTimeout(() => editor.current?.startLink('page'), 0)}>
                    <NotebookText /> Link a page
                  </DropdownMenu.Item>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
            <Button
              size="md"
              disabled={mode !== 'edit'}
              onClick={() => {
                setAskSel(editor.current?.selection() ?? '');
                setAskOpen(true);
              }}
            >
              <Sparkles className="text-purple" /> Ask AI
            </Button>
            <Tip label={side ? 'Hide links and related' : 'Show links and related'}>
              <Button variant="ghost" size="icon" aria-label="Side panel" onClick={() => setSide(!side)} className={cn(side && 'bg-hover text-foreground')}>
                <PanelRight />
              </Button>
            </Tip>
            <DropdownMenu.Root>
              <DropdownMenu.Trigger asChild>
                <Button variant="ghost" size="icon" aria-label="More">
                  <MoreHorizontal />
                </Button>
              </DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content align="end" sideOffset={4} className="z-50 w-60 rounded-lg border border-border bg-popover p-1 text-[13px] shadow-lg">
                  <DropdownMenu.Item className={menuItem} onSelect={() => update({ starred: !page.starred })}>
                    <Star className={cn(page.starred && 'fill-amber text-amber')} /> {page.starred ? 'Unstar' : 'Star'}
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className="my-1 h-px bg-border" />
                  <DropdownMenu.Item className={menuItem} onSelect={() => void exportFile('md')}>
                    <FileDown /> Export as Markdown…
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={menuItem} onSelect={() => void exportFile('docx')}>
                    <Download /> Export as Word…
                  </DropdownMenu.Item>
                  <DropdownMenu.Item className={menuItem} onSelect={() => void saveToVault()}>
                    <Vault /> Save to the vault as Word
                  </DropdownMenu.Item>
                  <DropdownMenu.Separator className="my-1 h-px bg-border" />
                  <DropdownMenu.Item className={cn(menuItem, 'text-red [&_svg]:text-red')} onSelect={() => setConfirmDelete(true)}>
                    <Trash2 /> Delete page
                  </DropdownMenu.Item>
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
          </div>
        </header>

        <div className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-[760px] px-10 pb-10 pt-10">
            <IconPicker icon={page.icon} onPick={(icon) => update({ icon })} />
            <textarea
              key={page.id}
              value={page.title}
              rows={1}
              placeholder="Untitled"
              onChange={(e) => update({ title: e.target.value.replace(/\n/g, ' ') })}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  editor.current?.focus();
                }
              }}
              className="mt-2 w-full resize-none overflow-hidden bg-transparent font-heading text-[30px] font-bold leading-tight outline-none placeholder:text-faint [field-sizing:content]"
              aria-label="Title"
            />
            <div className="mt-3 space-y-px border-b border-border pb-3">
              <Prop icon={Star} label="Tags">
                <TagInput value={page.tags} onChange={(tags) => update({ tags })} placeholder="Add tags to connect this page" />
              </Prop>
              <Prop icon={Pencil} label="Edited">
                <span className="px-1.5 text-muted-foreground">
                  {relative(page.updated_at)} · created {day(page.created_at)}
                  {links > 0 && ` · ${plural(links, 'linked document')}`}
                </span>
              </Prop>
            </div>
            <div className="mt-4">
              {mode === 'edit' ? (
                <PageCodeEditor
                  ref={editor}
                  value={page.body}
                  onChange={(body) => update({ body })}
                  onSave={() => void saveNow()}
                  onOpenLink={(k, i) => void open(k, i)}
                  onAskAi={() => {
                    setAskSel(editor.current?.selection() ?? '');
                    setAskOpen(true);
                  }}
                  onPasteFiles={onPasteFiles}
                  typeLabel={(t) => type(t)?.label ?? t}
                  placeholder="Write, type / for blocks, [[ to link a document or page, or paste a file…"
                />
              ) : (
                <MarkdocView source={page.body} onOpen={(k, i) => void open(k, i)} />
              )}
            </div>
          </div>
        </div>
      </div>

      {side && (
        <aside className="w-[280px] shrink-0 overflow-y-auto border-l border-border bg-sidebar">
          <div className="flex h-12 items-center border-b border-border px-4 text-[12.5px] font-medium text-muted-foreground">Links and related</div>
          <RelatedPanel pageId={page.id} reload={relatedTick} onOpen={(k, i) => void open(k, i)} />
        </aside>
      )}

      <AskAiDialog
        open={askOpen}
        onOpenChange={setAskOpen}
        body={page.body}
        selection={askSel}
        onResult={(md) => {
          if (mode !== 'edit') setMode('edit');
          setTimeout(() => editor.current?.insert(`${askSel ? '' : '\n'}${md}\n`), 0);
        }}
      />
      <Dialog open={confirmDelete} onOpenChange={setConfirmDelete} title="Delete this page?" description="The page and its text are removed from the vault. Linked documents stay.">
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirmDelete(false)}>Keep</Button>
          <Button
            variant="primary"
            className="bg-red"
            onClick={async () => {
              if (timer.current) window.clearTimeout(timer.current);
              timer.current = null;
              current.current = null;
              try {
                await api.apply({ op: 'delete_page', id: page.id });
                refresh();
                go({ name: 'pages' });
              } catch (e) {
                toast(message(e), 'error');
              }
            }}
          >
            <Trash2 /> Delete
          </Button>
        </div>
      </Dialog>
    </div>
  );
}

/** All pages, newest first, optionally only those with a tag. */
export function PagesList({ tag }: { tag?: string }) {
  const { go, version, refresh } = useApp();
  const toast = useToast();
  const [pages, setPages] = useState<PageSummary[] | null>(null);
  useEffect(() => {
    let live = true;
    api.pages(tag).then((p) => live && setPages(p), () => live && setPages([]));
    return () => {
      live = false;
    };
  }, [tag, version]);

  const pageTags = [...new Set((pages ?? []).flatMap((p) => p.tags))].sort();
  const create = async () => {
    try {
      const out = await api.apply({ op: 'save_page', page: { id: '', title: 'Untitled', icon: '', body: '', tags: tag ? [tag] : [], starred: false } });
      refresh();
      go({ name: 'page', id: String(out.id) });
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  return (
    <div className="flex h-full min-w-0 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-border px-6">
        <h1 className="font-heading text-[14px] font-bold">{tag ? `Pages tagged #${tag}` : 'Pages'}</h1>
        {pages && <span className="text-[12px] tabular-nums text-faint">{pages.length}</span>}
        {tag && (
          <button onClick={() => go({ name: 'pages' })} className="text-[12px] text-faint underline-offset-2 hover:underline">
            All pages
          </button>
        )}
        <Button size="md" variant="primary" className="ml-auto" onClick={() => void create()}>
          <Plus /> New page
        </Button>
      </header>
      {!tag && pageTags.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5 border-b border-border px-6 py-2 text-[12px] text-muted-foreground">
          Tags:
          {pageTags.map((t) => (
            <TagPill key={t} tag={t} onClick={() => go({ name: 'pages', tag: t })} />
          ))}
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
        {pages === null ? (
          <div className="flex items-center gap-2 text-[13px] text-muted-foreground">
            <LoaderCircle className="size-4 animate-spin" /> Loading…
          </div>
        ) : pages.length === 0 ? (
          <Empty icon={NotebookText} title={tag ? 'No page has this tag yet' : 'No pages yet'}>
            Pages are encrypted notes. Link documents with [[, tag them, and let the local AI draft letters and checklists.
          </Empty>
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-3">
            {pages.map((p) => (
              <PageHover key={p.id} id={p.id} side="bottom">
                <button onClick={() => go({ name: 'page', id: p.id })} className="flex h-40 flex-col rounded-lg border border-border bg-card p-3 text-left hover:border-input hover:shadow-sm">
                  <div className="flex items-center gap-2">
                    <span className="text-[20px] leading-none">{p.icon || '📄'}</span>
                    <span className="min-w-0 flex-1 truncate text-[13.5px] font-medium">{p.title}</span>
                    {p.starred && <Star className="size-3.5 shrink-0 fill-amber text-amber" />}
                  </div>
                  <p className="mt-2 line-clamp-3 text-[12.5px] leading-relaxed text-muted-foreground">{p.excerpt || <span className="text-faint">Empty page</span>}</p>
                  <div className="mt-auto flex items-center gap-1 overflow-hidden pt-2">
                    {p.tags.slice(0, 3).map((t) => (
                      <TagPill key={t} tag={t} />
                    ))}
                    <span className="ml-auto shrink-0 text-[11.5px] text-faint">{relative(p.updated_at)}</span>
                  </div>
                </button>
              </PageHover>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
