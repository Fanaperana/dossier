import { Copy, FilePlus2, FileOutput, Files, RotateCcw, RotateCw, Scissors, SquarePlus, Trash2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Button, Tip } from '@/components/ui';
import { cn, modKey } from '@/lib/utils';
import { displaySize, type PageItem } from './model';

const THUMB_W = 112;

export interface RailProps {
  pages: PageItem[];
  selected: Set<string>;
  current: string | null;
  setSelected(s: Set<string>): void;
  onJump(key: string): void;
  onMove(from: number, to: number): void;
  onRotate(delta: 90 | -90): void;
  onDuplicate(): void;
  onDelete(): void;
  onBlank(): void;
  onInsert(): void;
  onExtract(): void;
  onSplit(): void;
  render(item: PageItem, canvas: HTMLCanvasElement, scale: number): Promise<void>;
}

function Thumb({ item, render }: { item: PageItem; render: RailProps['render'] }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(false);
  const d = displaySize(item);
  const scale = THUMB_W / Math.max(d.w, d.h);
  useEffect(() => {
    const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && setSeen(true), { rootMargin: '300px' });
    if (host.current) io.observe(host.current);
    return () => io.disconnect();
  }, []);
  useEffect(() => {
    if (seen && canvas.current) void render(item, canvas.current, scale * devicePixelRatio);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seen, item.key, item.src]);
  return (
    <div ref={host} className="relative mx-auto bg-white" style={{ width: d.w * scale, height: d.h * scale }}>
      <canvas
        ref={canvas}
        className="absolute left-1/2 top-1/2"
        style={{ width: item.width * scale, height: item.height * scale, transform: `translate(-50%, -50%) rotate(${item.rotation}deg)` }}
      />
    </div>
  );
}

export function ThumbRail(p: RailProps) {
  const [dragFrom, setDragFrom] = useState<number | null>(null);
  const [dropAt, setDropAt] = useState<number | null>(null);
  const anchor = useRef<string | null>(null);
  const sel = p.selected.size;

  const click = (e: React.MouseEvent, key: string, i: number) => {
    if (e.shiftKey && anchor.current) {
      const a = p.pages.findIndex((x) => x.key === anchor.current);
      const [lo, hi] = [Math.min(a, i), Math.max(a, i)];
      p.setSelected(new Set(p.pages.slice(lo, hi + 1).map((x) => x.key)));
    } else if (e.ctrlKey || e.metaKey) {
      const next = new Set(p.selected);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      p.setSelected(next);
      anchor.current = key;
    } else {
      p.setSelected(new Set([key]));
      anchor.current = key;
      p.onJump(key);
    }
  };

  const tool = (label: string, Icon: typeof Copy, onClick: () => void, disabled = false) => (
    <Tip label={label} side="bottom">
      <Button variant="ghost" size="icon-sm" aria-label={label} disabled={disabled} onClick={onClick}>
        <Icon />
      </Button>
    </Tip>
  );

  return (
    <aside className="flex w-[160px] shrink-0 flex-col border-r border-border bg-sidebar">
      <div className="flex flex-wrap items-center gap-px border-b border-border p-1">
        {tool('Rotate left', RotateCcw, () => p.onRotate(-90), !sel)}
        {tool('Rotate right', RotateCw, () => p.onRotate(90), !sel)}
        {tool('Duplicate', Copy, p.onDuplicate, !sel)}
        {tool('Delete pages', Trash2, p.onDelete, !sel || sel >= p.pages.length)}
        {tool('Insert a blank page', SquarePlus, p.onBlank)}
        {tool('Insert pages from the vault', FilePlus2, p.onInsert)}
        {tool('Extract selected pages to a new document', FileOutput, p.onExtract, !sel)}
        {tool('Split here: this page and the rest become a new document', Scissors, p.onSplit, sel !== 1 || p.pages[0]?.key === [...p.selected][0])}
      </div>
      <div className="min-h-0 flex-1 space-y-1 overflow-y-auto p-2" onDragOver={(e) => e.preventDefault()}>
        {p.pages.map((item, i) => (
          <div key={item.key}>
            {dropAt === i && dragFrom !== null && <div className="mb-1 h-0.5 rounded bg-signal" />}
            <button
              draggable
              onDragStart={(e) => {
                setDragFrom(i);
                e.dataTransfer.effectAllowed = 'move';
              }}
              onDragOver={(e) => {
                e.preventDefault();
                const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                setDropAt(e.clientY < r.top + r.height / 2 ? i : i + 1);
              }}
              onDragEnd={() => {
                setDragFrom(null);
                setDropAt(null);
              }}
              onDrop={(e) => {
                e.preventDefault();
                if (dragFrom !== null && dropAt !== null) p.onMove(dragFrom, dropAt > dragFrom ? dropAt - 1 : dropAt);
                setDragFrom(null);
                setDropAt(null);
              }}
              onClick={(e) => click(e, item.key, i)}
              className={cn(
                'flex w-full flex-col items-center gap-1 rounded-md p-1.5 outline-none hover:bg-hover',
                p.selected.has(item.key) && 'bg-signal-soft hover:bg-signal-soft',
                p.current === item.key && 'ring-1 ring-signal/50',
                dragFrom === i && 'opacity-40',
              )}
            >
              <div className="shadow-[0_0_0_1px_var(--border)]">
                <Thumb item={item} render={p.render} />
              </div>
              <span className="flex items-center gap-1 text-[11px] tabular-nums text-muted-foreground">
                {i + 1}
                {item.src.kind === 'blank' && <span className="text-faint">blank</span>}
                {item.src.kind === 'image' && <span className="text-faint">image</span>}
                {item.src.kind === 'pdf' && item.src.srcId !== 'main' && <Files className="size-3 text-faint" />}
              </span>
            </button>
          </div>
        ))}
        {dropAt === p.pages.length && dragFrom !== null && <div className="h-0.5 rounded bg-signal" />}
      </div>
      <div className="border-t border-border px-2 py-1.5 text-[11px] text-faint">
        {p.pages.length} pages{sel > 1 ? ` · ${sel} selected` : ''} · Shift/{modKey} to select several, drag to reorder
      </div>
    </aside>
  );
}
