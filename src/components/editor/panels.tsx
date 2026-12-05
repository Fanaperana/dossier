import { ChevronRight, FileText, Link2, LoaderCircle, NotebookText, Sparkles } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { DocHover, PageHover } from '@/components/hover-preview';
import { Button, Dialog, Textarea } from '@/components/ui';
import { api, type DocSummary, type PageSummary, type Related } from '@/lib/api';
import { useToast } from '@/lib/toast';
import { cn, message } from '@/lib/utils';
import { linkedDocIds, type LinkKind } from './links';

const PRESETS = [
  'Summarize the linked documents',
  'Make a checklist for this trip or application',
  'Draft a letter',
  'Continue writing',
  'List what is missing or expires soon',
];

/** "Ask AI": the local model writes Markdown that goes in at the cursor. */
export function AskAiDialog({ open, onOpenChange, body, selection, onResult }: { open: boolean; onOpenChange(v: boolean): void; body: string; selection: string; onResult(markdown: string): void }) {
  const toast = useToast();
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (open) setText('');
  }, [open]);
  const run = async (instruction: string) => {
    if (!instruction.trim()) return;
    setBusy(true);
    try {
      const task = selection ? `${instruction}\n\nWork on this selected text:\n${selection}` : instruction;
      const md = await api.aiWrite(task, body, linkedDocIds(body));
      if (!md.trim()) throw new Error('The AI gave an empty answer.');
      onResult(md);
      onOpenChange(false);
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };
  const docs = linkedDocIds(body).length;
  return (
    <Dialog
      open={open}
      onOpenChange={(v) => !busy && onOpenChange(v)}
      title="Ask AI to write"
      description={`The local AI reads this page${docs ? ` and the facts of ${docs} linked document${docs === 1 ? '' : 's'}` : ''}. Nothing leaves this PC.${selection ? ' It works on the selected text.' : ''}`}
      width={540}
    >
      <div className="space-y-3">
        <div className="flex flex-wrap gap-1.5">
          {PRESETS.map((p) => (
            <button key={p} disabled={busy} onClick={() => void run(p)} className="rounded-md border border-border bg-card px-2 py-1 text-[12.5px] text-muted-foreground hover:bg-hover hover:text-foreground disabled:opacity-50">
              {p}
            </button>
          ))}
        </div>
        <Textarea
          autoFocus
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void run(text);
          }}
          placeholder="Or say what to write, for example: a packing list for the Japan visa appointment"
          className="min-h-20"
        />
        <div className="flex items-center justify-end gap-2">
          {busy && <span className="mr-auto flex items-center gap-1.5 text-[12.5px] text-muted-foreground"><LoaderCircle className="size-3.5 animate-spin" /> Writing… this can take 10 to 30 s</span>}
          <Button onClick={() => onOpenChange(false)} disabled={busy}>Cancel</Button>
          <Button variant="primary" disabled={busy || !text.trim()} onClick={() => void run(text)}>
            <Sparkles /> Write
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

function Group({ title, count, children }: { title: string; count: number; children: ReactNode }) {
  const [open, setOpen] = useState(true);
  return (
    <div className="mt-4">
      <button onClick={() => setOpen(!open)} className="group flex h-6 w-full items-center gap-1 text-[11.5px] font-medium text-faint hover:text-muted-foreground">
        <ChevronRight className={cn('size-3 transition', open && 'rotate-90')} />
        {title}
        <span className="ml-auto tabular-nums">{count}</span>
      </button>
      {open && <div className="mt-0.5 space-y-px">{count ? children : <div className="px-5 py-1 text-[12px] text-faint">None</div>}</div>}
    </div>
  );
}

function DocRow({ d, why, onOpen }: { d: DocSummary; why?: string; onOpen(kind: LinkKind, id: string): void }) {
  return (
    <DocHover id={d.id} doc={d} side="left">
      <button onClick={() => onOpen('file', d.id)} className="flex w-full items-start gap-2 rounded-md px-2 py-1 text-left text-[12.5px] hover:bg-hover">
        <FileText className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1">
          <span className="block truncate">{d.title}</span>
          {why && <span className="block truncate text-[11px] text-faint">{why}</span>}
        </span>
      </button>
    </DocHover>
  );
}

function PageRow({ p, why, onOpen }: { p: PageSummary; why?: string; onOpen(kind: LinkKind, id: string): void }) {
  return (
    <PageHover id={p.id} side="left">
      <button onClick={() => onOpen('page', p.id)} className="flex w-full items-start gap-2 rounded-md px-2 py-1 text-left text-[12.5px] hover:bg-hover">
        {p.icon ? <span className="w-3.5 shrink-0 text-center text-[12px]">{p.icon}</span> : <NotebookText className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />}
        <span className="min-w-0 flex-1">
          <span className="block truncate">{p.title}</span>
          {why && <span className="block truncate text-[11px] text-faint">{why}</span>}
        </span>
      </button>
    </PageHover>
  );
}

/** Right side panel: backlinks, links on this page and related items. */
export function RelatedPanel({ pageId, reload, onOpen }: { pageId: string; reload: number; onOpen(kind: LinkKind, id: string): void }) {
  const [r, setR] = useState<Related | null>(null);
  useEffect(() => {
    let live = true;
    api.related('page', pageId).then((x) => live && setR(x), () => live && setR(null));
    return () => {
      live = false;
    };
  }, [pageId, reload]);
  if (!r) return <div className="p-4 text-[12.5px] text-faint">Loading…</div>;
  return (
    <div className="px-3 pb-6">
      <Group title="Linked from this page" count={r.links_docs.length + r.links_pages.length}>
        {r.links_docs.map((d) => <DocRow key={d.id} d={d} onOpen={onOpen} />)}
        {r.links_pages.map((p) => <PageRow key={p.id} p={p} onOpen={onOpen} />)}
      </Group>
      <Group title="Backlinks" count={r.backlinks.length}>
        {r.backlinks.map((p) => <PageRow key={p.id} p={p} onOpen={onOpen} />)}
      </Group>
      <Group title="Related" count={r.docs.length + r.pages.length}>
        {r.docs.map(([d, why]) => <DocRow key={d.id} d={d} why={why} onOpen={onOpen} />)}
        {r.pages.map(([p, why]) => <PageRow key={p.id} p={p} why={why} onOpen={onOpen} />)}
      </Group>
      <p className="mt-4 flex items-start gap-1.5 px-2 text-[11.5px] leading-relaxed text-faint">
        <Link2 className="mt-0.5 size-3 shrink-0" /> Related items share a tag or the holder with the documents linked here. Add tags to connect more.
      </p>
    </div>
  );
}
