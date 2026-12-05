import { Check, Eraser, FileText, Image as ImageIcon, LoaderCircle, Search } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Button, Dialog, Input } from '@/components/ui';
import { api, fileUrl, type DocSummary } from '@/lib/api';
import { cn } from '@/lib/utils';

const IMAGE_EXTS = ['jpg', 'jpeg', 'png', 'heic', 'heif', 'tif', 'tiff', 'webp', 'bmp', 'gif'];

/** Draw a signature with the mouse or a pen. Returns PNG bytes with a transparent background. */
export function SignaturePad({ open, onClose, onDone }: { open: boolean; onClose(): void; onDone(png: Uint8Array, w: number, h: number): void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const last = useRef<[number, number] | null>(null);
  const [empty, setEmpty] = useState(true);

  const pos = (e: React.PointerEvent): [number, number] => {
    const r = canvas.current!.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * canvas.current!.width, ((e.clientY - r.top) / r.height) * canvas.current!.height];
  };
  const clear = () => {
    const c = canvas.current;
    c?.getContext('2d')?.clearRect(0, 0, c.width, c.height);
    setEmpty(true);
  };
  const done = async () => {
    const c = canvas.current!;
    // Crop to the ink so the signature has no empty margin.
    const ctx = c.getContext('2d')!;
    const data = ctx.getImageData(0, 0, c.width, c.height).data;
    let [x0, y0, x1, y1] = [c.width, c.height, 0, 0];
    for (let y = 0; y < c.height; y++)
      for (let x = 0; x < c.width; x++)
        if (data[(y * c.width + x) * 4 + 3]! > 10) {
          x0 = Math.min(x0, x);
          y0 = Math.min(y0, y);
          x1 = Math.max(x1, x);
          y1 = Math.max(y1, y);
        }
    if (x1 <= x0) return;
    const out = document.createElement('canvas');
    out.width = x1 - x0 + 12;
    out.height = y1 - y0 + 12;
    out.getContext('2d')!.drawImage(c, x0 - 6, y0 - 6, out.width, out.height, 0, 0, out.width, out.height);
    const blob = await new Promise<Blob | null>((ok) => out.toBlob(ok, 'image/png'));
    if (blob) onDone(new Uint8Array(await blob.arrayBuffer()), out.width, out.height);
    clear();
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()} title="Draw your signature" description="It stays in this session only. Click on a page to place it." width={560}>
      <canvas
        ref={canvas}
        width={1000}
        height={360}
        className="h-[180px] w-full cursor-crosshair touch-none rounded-md border border-dashed border-input bg-white"
        onPointerDown={(e) => {
          (e.target as HTMLElement).setPointerCapture(e.pointerId);
          last.current = pos(e);
        }}
        onPointerMove={(e) => {
          if (!last.current) return;
          const ctx = canvas.current!.getContext('2d')!;
          const p = pos(e);
          ctx.strokeStyle = '#0b1f4d';
          ctx.lineWidth = 2 + (e.pressure > 0 && e.pressure !== 0.5 ? e.pressure * 3 : 2);
          ctx.lineCap = 'round';
          ctx.beginPath();
          ctx.moveTo(...last.current);
          ctx.lineTo(...p);
          ctx.stroke();
          last.current = p;
          setEmpty(false);
        }}
        onPointerUp={() => (last.current = null)}
      />
      <div className="mt-3 flex justify-end gap-2">
        <Button onClick={clear}>
          <Eraser /> Clear
        </Button>
        <Button variant="primary" disabled={empty} onClick={() => void done()}>
          <Check /> Use signature
        </Button>
      </div>
    </Dialog>
  );
}

/** Pick documents from the vault. `kind` limits to PDFs, images or both. */
export function DocPicker({
  open,
  title,
  description,
  kind,
  multiple,
  initial,
  onClose,
  onPick,
}: {
  open: boolean;
  title: string;
  description?: string;
  kind: 'pdf' | 'image' | 'pdf-or-image' | 'any';
  multiple?: boolean;
  initial?: string[];
  onClose(): void;
  onPick(docs: DocSummary[]): void;
}) {
  const [q, setQ] = useState('');
  const [rows, setRows] = useState<DocSummary[] | null>(null);
  const [picked, setPicked] = useState<Map<string, DocSummary>>(new Map());

  useEffect(() => {
    if (!open) return;
    setPicked(new Map());
    setQ('');
  }, [open]);
  useEffect(() => {
    if (!open || !initial?.length) return;
    void api.docs({}).then((all) => setPicked(new Map(all.filter((d) => initial.includes(d.id)).map((d) => [d.id, d]))));
  }, [open, initial]);
  useEffect(() => {
    if (!open) return;
    let live = true;
    const t = setTimeout(() => void api.searchAll(q, 60).then((r) => live && setRows(r.docs)), q ? 200 : 0);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [q, open]);

  const ok = (d: DocSummary) =>
    kind === 'any' || (kind === 'pdf' ? d.ext === 'pdf' : kind === 'image' ? IMAGE_EXTS.includes(d.ext) : d.ext === 'pdf' || IMAGE_EXTS.includes(d.ext));
  const list = (rows ?? []).filter(ok);

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()} title={title} description={description} width={620}>
      <div className="relative">
        <Search className="pointer-events-none absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-faint" />
        <Input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search the vault" className="pl-7" />
      </div>
      <div className="mt-2 max-h-[46vh] overflow-y-auto rounded-md border border-border">
        {rows === null && (
          <div className="flex items-center justify-center gap-2 p-6 text-[13px] text-faint">
            <LoaderCircle className="size-4 animate-spin" /> Loading…
          </div>
        )}
        {rows !== null && !list.length && <div className="p-6 text-center text-[13px] text-faint">No matching documents.</div>}
        {list.map((d) => {
          const on = picked.has(d.id);
          return (
            <button
              key={d.id}
              onClick={() => {
                if (!multiple) return onPick([d]);
                const next = new Map(picked);
                if (on) next.delete(d.id);
                else next.set(d.id, d);
                setPicked(next);
              }}
              className={cn('flex h-11 w-full items-center gap-2.5 border-b border-border/70 px-2 text-left text-[13px] last:border-0 hover:bg-hover', on && 'bg-signal-soft')}
            >
              {d.has_thumb ? (
                <img src={fileUrl(d.id, 'thumb')} alt="" className="size-8 shrink-0 rounded border border-border object-cover" />
              ) : d.ext === 'pdf' ? (
                <FileText className="size-4 shrink-0 text-muted-foreground" />
              ) : (
                <ImageIcon className="size-4 shrink-0 text-muted-foreground" />
              )}
              <span className="min-w-0 flex-1 truncate">{d.title}</span>
              <span className="text-[11.5px] uppercase text-faint">{d.ext}</span>
              {multiple && <span className={cn('flex size-4 items-center justify-center rounded border', on ? 'border-signal bg-signal text-white' : 'border-input')}>{on && <Check className="size-3" />}</span>}
            </button>
          );
        })}
      </div>
      {multiple && (
        <div className="mt-3 flex items-center justify-end gap-2">
          <span className="mr-auto text-[12px] text-faint">{picked.size} chosen</span>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!picked.size} onClick={() => onPick([...picked.values()])}>
            Use {picked.size || ''}
          </Button>
        </div>
      )}
    </Dialog>
  );
}

/**
 * Save with redactions. A plain save keeps the old file as a version, and that version still
 * holds what the redaction hides: say so and let the user choose where the redacted file goes.
 */
export function RedactSaveDialog({ open, onClose, onNew, onPurge }: { open: boolean; onClose(): void; onNew(): void; onPurge(): void }) {
  return (
    <Dialog
      open={open}
      onOpenChange={(v) => !v && onClose()}
      title="This document has redactions"
      description="A normal save keeps the file you opened, without the redactions, under Versions, where it can be restored or opened. Choose how to save:"
      width={460}
    >
      <div className="space-y-2">
        <button onClick={onNew} className="w-full rounded-lg border border-border p-3 text-left hover:bg-hover">
          <div className="text-[13px] font-medium">Save as new document (original untouched)</div>
          <div className="text-[12px] text-muted-foreground">The redacted copy becomes a new document. This one stays as it is, unredacted.</div>
        </button>
        <button onClick={onPurge} className="w-full rounded-lg border border-red/40 p-3 text-left hover:bg-red-soft">
          <div className="text-[13px] font-medium text-red">Save and delete older versions</div>
          <div className="text-[12px] text-muted-foreground">
            The redacted file replaces this one and every earlier version is deleted, so the hidden text is gone from the vault. Backups made before still hold it.
          </div>
        </button>
      </div>
      <div className="mt-3 flex justify-end">
        <Button onClick={onClose}>Cancel</Button>
      </div>
    </Dialog>
  );
}
