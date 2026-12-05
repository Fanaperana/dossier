import { ClipboardPaste, FilePlus2, FileText, Files, Link2, LoaderCircle, NotebookText, Sparkles, FolderLock } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { api, type ClipIdea, type PageSummary } from '@/lib/api';
import { clipboardFiles, importFiles, nameFor, parseLinks } from '@/lib/clipboard';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { bytes, cn, message, plural } from '@/lib/utils';
import { TagInput } from './tag-input';
import { Button, Dialog, Field, Input, Pill } from './ui';

type Clip = { kind: 'files'; files: File[] } | { kind: 'text'; text: string };

function editable(t: EventTarget | null) {
  const el = t as HTMLElement | null;
  return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable || !!el.closest('.cm-editor'));
}

/** Read the system clipboard on demand (palette command "Paste from clipboard"). */
export async function readClipboard(): Promise<Clip | null> {
  try {
    const items = await navigator.clipboard.read();
    const files: File[] = [];
    for (const it of items) {
      const type = it.types.find((t) => t.startsWith('image/') || t === 'application/pdf');
      if (type) files.push(new File([await it.getType(type)], '', { type }));
    }
    if (files.length) return { kind: 'files', files };
  } catch {
    // Some content cannot be read this way; fall back to text.
  }
  const text = await navigator.clipboard.readText().catch(() => '');
  return text.trim() ? { kind: 'text', text } : null;
}

export const PASTE_EVENT = 'dossier:paste';

/** Paste anything anywhere in Dossier (outside a text field): files, screenshots, text, links. */
export function PasteCatcher() {
  const [clip, setClip] = useState<Clip | null>(null);
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      if (editable(e.target) || document.querySelector('[role="dialog"]')) return;
      const files = clipboardFiles(e.clipboardData);
      const text = e.clipboardData?.getData('text/plain') ?? '';
      if (files.length) setClip({ kind: 'files', files });
      else if (text.trim()) setClip({ kind: 'text', text });
      else return;
      e.preventDefault();
    };
    const onManual = (e: Event) => setClip((e as CustomEvent<Clip>).detail);
    document.addEventListener('paste', onPaste);
    window.addEventListener(PASTE_EVENT, onManual);
    return () => {
      document.removeEventListener('paste', onPaste);
      window.removeEventListener(PASTE_EVENT, onManual);
    };
  }, []);
  if (!clip) return null;
  return clip.kind === 'files' ? <FilesDialog files={clip.files} onClose={() => setClip(null)} /> : <TextDialog text={clip.text} onClose={() => setClip(null)} />;
}

function FilesDialog({ files, onClose }: { files: File[]; onClose(): void }) {
  const { go, refresh } = useApp();
  const toast = useToast();
  const [title, setTitle] = useState('');
  const [tags, setTags] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  useEffect(() => {
    const img = files.find((f) => f.type.startsWith('image/'));
    if (!img) return;
    const url = URL.createObjectURL(img);
    setPreview(url);
    return () => URL.revokeObjectURL(url);
  }, [files]);
  const add = async () => {
    setBusy(true);
    try {
      const ids = await importFiles(files, { title: title.trim() || undefined, tags });
      refresh();
      toast(`${plural(ids.length, 'file')} added. The AI fills in the facts in a moment.`);
      onClose();
      if (ids.length === 1) go({ name: 'docs', filter: {}, title: 'All documents', peek: ids[0] });
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()} title="Add from the clipboard" description="The file is copied into the vault, encrypted. The local AI reads it and fills in the facts." width={520}>
      <div className="space-y-3">
        {preview ? (
          <div className="paper-bg flex max-h-56 justify-center overflow-hidden rounded-md border border-border">
            <img src={preview} alt="Pasted" className="max-h-56 object-contain" />
          </div>
        ) : null}
        <div className="space-y-1 rounded-md border border-border p-2 text-[12.5px]">
          {files.map((f, i) => (
            <div key={i} className="flex items-center gap-2">
              <Files className="size-3.5 text-faint" />
              <span className="min-w-0 flex-1 truncate">{nameFor(f)}</span>
              <span className="text-faint">{bytes(f.size)}</span>
            </div>
          ))}
        </div>
        {files.length === 1 && (
          <>
            <Field label="Title (optional, the AI names it otherwise)">
              <Input value={title} onChange={(e) => setTitle(e.target.value)} autoFocus />
            </Field>
            <Field label="Tags">
              <div className="rounded-md border border-input bg-card px-1">
                <TagInput value={tags} onChange={setTags} />
              </div>
            </Field>
          </>
        )}
        <div className="flex justify-end gap-2 border-t border-border pt-3">
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={busy} onClick={() => void add()}>
            {busy ? <LoaderCircle className="animate-spin" /> : <FolderLock />} Add to vault
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

type Action = 'page' | 'append' | 'document';

function TextDialog({ text, onClose }: { text: string; onClose(): void }) {
  const { go, refresh } = useApp();
  const toast = useToast();
  const links = parseLinks(text);
  const [idea, setIdea] = useState<ClipIdea | null>(null);
  const [action, setAction] = useState<Action>('page');
  const [title, setTitle] = useState(text.trim().split('\n')[0]!.slice(0, 70));
  const [tags, setTags] = useState<string[]>([]);
  const [pageQuery, setPageQuery] = useState('');
  const [pages, setPages] = useState<PageSummary[]>([]);
  const [target, setTarget] = useState<PageSummary | null>(null);
  const [busy, setBusy] = useState(false);
  // What the user already changed; a late AI suggestion must not overwrite it.
  const touched = useRef({ action: false, title: false, tags: false });

  useEffect(() => {
    if (links.length) return;
    let live = true;
    void api.clipIdea(text).then((i) => {
      if (!live) return;
      setIdea(i);
      if (!touched.current.title) setTitle(i.title);
      if (!touched.current.tags) setTags(i.tags);
      if (!touched.current.action) setAction(i.kind === 'snippet' ? 'append' : i.kind === 'document' ? 'document' : 'page');
    });
    return () => {
      live = false;
    };
  }, [text, links.length]);
  useEffect(() => {
    void api.searchAll(pageQuery, 8).then((r) => setPages(r.pages));
  }, [pageQuery]);

  if (links.length === 1 && links[0]) {
    const l = links[0];
    return (
      <Dialog open onOpenChange={(o) => !o && onClose()} title="Dossier link" width={420}>
        <div className="flex items-center gap-2 text-[13px]">
          <Link2 className="size-4 text-faint" />
          <span className="flex-1 truncate">{l.title || l.id}</span>
          <Button
            variant="primary"
            onClick={() => {
              onClose();
              go(l.kind === 'page' ? { name: 'page', id: l.id } : { name: 'docs', filter: {}, title: 'All documents', peek: l.id });
            }}
          >
            Open
          </Button>
        </div>
      </Dialog>
    );
  }

  const run = async () => {
    setBusy(true);
    try {
      if (action === 'page') {
        const out = await api.apply({ op: 'save_page', page: { id: '', title: title.trim() || 'Pasted note', icon: '📋', body: text, tags, starred: false } });
        refresh();
        onClose();
        go({ name: 'page', id: String(out.id) });
      } else if (action === 'append') {
        if (!target) return;
        const p = await api.page(target.id);
        const body = `${p.body.trimEnd()}\n\n${text.trim()}\n`;
        await api.apply({ op: 'save_page', page: { ...p, body, tags: [...new Set([...p.tags, ...tags])] } });
        refresh();
        toast(`Added to "${p.title}".`);
        onClose();
      } else {
        const id = await api.importBytes(`${(title.trim() || 'Pasted text').replace(/[\\/:*?"<>|]/g, ' ')}.txt`, new TextEncoder().encode(text), { title, tags });
        refresh();
        onClose();
        go({ name: 'docs', filter: {}, title: 'All documents', peek: id });
      }
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };

  const choice = (a: Action, icon: typeof NotebookText, label: string, hint: string) => {
    const Icon = icon;
    return (
      <button
        onClick={() => {
          touched.current.action = true;
          setAction(a);
        }}
        className={cn('flex flex-1 flex-col items-start gap-1 rounded-md border p-2.5 text-left', action === a ? 'border-signal bg-signal-soft' : 'border-border hover:bg-hover')}>
        <span className="flex items-center gap-1.5 text-[13px] font-medium">
          <Icon className="size-4" /> {label}
          {idea && ((idea.kind === 'note' && a === 'page') || (idea.kind === 'snippet' && a === 'append') || (idea.kind === 'document' && a === 'document')) && <Pill tone="purple" icon={Sparkles}>AI pick</Pill>}
        </span>
        <span className="text-[11.5px] text-faint">{hint}</span>
      </button>
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()} title="Paste into Dossier" description={idea?.summary || (idea ? undefined : 'The local AI is looking at it…')} width={600}>
      <div className="space-y-3">
        <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded-md border border-border bg-muted p-2 font-sans text-[12.5px] text-muted-foreground">{text.slice(0, 3000)}</pre>
        <div className="flex gap-2">
          {choice('page', FilePlus2, 'New page', 'Keep it as a note you can edit and link.')}
          {choice('append', NotebookText, 'Add to a page', 'Put it at the end of a page.')}
          {choice('document', FileText, 'Vault document', 'File it as a text document; the AI reads it.')}
        </div>
        {action === 'append' ? (
          <Field label="Page">
            <Input value={pageQuery} onChange={(e) => setPageQuery(e.target.value)} placeholder="Search pages…" />
            <div className="mt-1 max-h-36 overflow-auto rounded-md border border-border">
              {pages.map((p) => (
                <button key={p.id} onClick={() => setTarget(p)} className={cn('flex h-8 w-full items-center gap-2 px-2 text-left text-[13px] hover:bg-hover', target?.id === p.id && 'bg-signal-soft')}>
                  {p.icon || <NotebookText className="size-3.5 text-faint" />} {p.title}
                </button>
              ))}
              {!pages.length && <div className="p-2 text-[12px] text-faint">No pages yet. Choose "New page".</div>}
            </div>
          </Field>
        ) : (
          <Field label="Title">
            <Input
              value={title}
              onChange={(e) => {
                touched.current.title = true;
                setTitle(e.target.value);
              }}
            />
          </Field>
        )}
        <Field label="Tags">
          <div className="rounded-md border border-input bg-card px-1">
            <TagInput
              value={tags}
              onChange={(t) => {
                touched.current.tags = true;
                setTags(t);
              }}
            />
          </div>
        </Field>
        <div className="flex items-center justify-end gap-2 border-t border-border pt-3">
          {!idea && !links.length && (
            <span className="mr-auto flex items-center gap-1.5 text-[12px] text-faint">
              <LoaderCircle className="size-3.5 animate-spin" /> AI suggestion…
            </span>
          )}
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={busy || (action === 'append' && !target)} onClick={() => void run()}>
            {busy ? <LoaderCircle className="animate-spin" /> : <ClipboardPaste />} {action === 'page' ? 'Create page' : action === 'append' ? 'Add to page' : 'Add to vault'}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
