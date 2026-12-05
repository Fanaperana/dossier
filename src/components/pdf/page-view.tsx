import { useEffect, useRef, useState, type PointerEvent as RPointerEvent } from 'react';
import { cn } from '@/lib/utils';
import type { FieldMark } from './fields';
import { HIGHLIGHT, annotBounds, displaySize, fontCss, rotVec, scaleInk, toPage, todayText, uid, uprightFor, type Annotation, type Asset, type FontFamily, type PageItem, type Tool } from './model';

export interface PageViewProps {
  item: PageItem;
  index: number;
  zoom: number;
  annots: Annotation[];
  /** Changed form values on this page, drawn where the saved file draws them. */
  marks: FieldMark[];
  tool: Tool;
  color: string;
  fontSize: number;
  /** Font for new text boxes. */
  font: FontFamily;
  /** Font of filled-in form values. */
  formFont: FontFamily;
  selected: string | null;
  editing: string | null;
  assets: Map<string, Asset>;
  assetUrls: Map<string, string>;
  /** The image the signature or image tool places. */
  stampAsset: string | null;
  render(item: PageItem, canvas: HTMLCanvasElement, scale: number): Promise<void>;
  onSelect(id: string | null): void;
  onEdit(id: string | null): void;
  /** Before a drag or an edit: save an undo step. */
  onBegin(): void;
  /** During a drag or typing: change without an undo step. */
  onLive(a: Annotation): void;
  onAdd(a: Annotation): void;
  onNeedStamp(): void;
  onToolDone(): void;
}

type Drag =
  | { kind: 'create'; start: [number, number]; id: string }
  | { kind: 'ink'; id: string }
  | { kind: 'move'; start: [number, number]; orig: Annotation }
  | { kind: 'resize'; start: [number, number]; orig: Annotation };

const BOX_TOOLS: Tool[] = ['highlight', 'rect', 'redact'];

export function PageView(p: PageViewProps) {
  const { item, zoom } = p;
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const [visible, setVisible] = useState(false);
  const [rendering, setRendering] = useState(true);
  const disp = displaySize(item);

  // Render only pages near the viewport; re-render when zoom or the page changes.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && setVisible(true), { rootMargin: '600px' });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  useEffect(() => {
    if (!visible || !canvas.current) return;
    let live = true;
    setRendering(true);
    void p.render(item, canvas.current, zoom * devicePixelRatio).finally(() => live && setRendering(false));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visible, zoom, item.key, item.src]);

  const pagePoint = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = box.current!.getBoundingClientRect();
    const [x, y] = toPage(item, (e.clientX - r.left) / zoom, (e.clientY - r.top) / zoom);
    return [Math.max(0, Math.min(item.width, x)), Math.max(0, Math.min(item.height, y))];
  };

  const base = (kind: Annotation['kind'], x: number, y: number): Annotation => ({ id: uid(), pageKey: item.key, kind, x, y, w: 0, h: 0, rot: 0, color: p.color });

  const onDown = (e: RPointerEvent) => {
    if (e.button !== 0) return;
    const pt = pagePoint(e);
    const t = p.tool;
    if (t === 'select') {
      p.onSelect(null);
      p.onEdit(null);
      return;
    }
    (e.target as HTMLElement).setPointerCapture?.(e.pointerId);
    if (BOX_TOOLS.includes(t)) {
      const a = { ...base(t as Annotation['kind'], pt[0], pt[1]), color: t === 'highlight' ? HIGHLIGHT : t === 'redact' ? '#000000' : p.color, strokeWidth: 1.5 };
      p.onAdd(a);
      drag.current = { kind: 'create', start: pt, id: a.id };
    } else if (t === 'ink') {
      const a = { ...base('ink', pt[0], pt[1]), points: [pt], strokeWidth: 2 };
      p.onAdd(a);
      drag.current = { kind: 'ink', id: a.id };
    } else if (t === 'text' || t === 'date') {
      const size = p.fontSize;
      const text = t === 'date' ? todayText() : '';
      const a: Annotation = { ...base('text', pt[0], pt[1]), rot: uprightFor(item), text, fontSize: size, font: p.font, w: t === 'date' ? text.length * size * 0.6 + 10 : 180, h: size * 1.25 + 8, border: t === 'date', color: t === 'date' ? '#b91c1c' : p.color };
      p.onAdd(a);
      p.onSelect(a.id);
      if (t === 'text') p.onEdit(a.id);
      p.onToolDone();
    } else if (t === 'signature' || t === 'image') {
      const asset = p.stampAsset ? p.assets.get(p.stampAsset) : undefined;
      if (!asset || !p.stampAsset) return p.onNeedStamp();
      const w = Math.min(t === 'signature' ? 160 : 220, item.width * 0.6);
      const h = (w * asset.h) / asset.w;
      const a: Annotation = { ...base('image', pt[0], pt[1]), rot: uprightFor(item), assetId: p.stampAsset, w, h };
      p.onAdd(a);
      p.onSelect(a.id);
      p.onToolDone();
    }
  };

  const onMove = (e: RPointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const pt = pagePoint(e);
    const find = (id: string) => p.annots.find((a) => a.id === id);
    if (d.kind === 'create') {
      const a = find(d.id);
      if (!a) return;
      p.onLive({ ...a, x: Math.min(d.start[0], pt[0]), y: Math.min(d.start[1], pt[1]), w: Math.abs(pt[0] - d.start[0]), h: Math.abs(pt[1] - d.start[1]) });
    } else if (d.kind === 'ink') {
      const a = find(d.id);
      if (!a) return;
      const points = [...(a.points ?? []), pt];
      const xs = points.map((q) => q[0]);
      const ys = points.map((q) => q[1]);
      p.onLive({ ...a, points, x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) });
    } else if (d.kind === 'move') {
      const dx = pt[0] - d.start[0];
      const dy = pt[1] - d.start[1];
      const o = d.orig;
      p.onLive({ ...o, x: o.x + dx, y: o.y + dy, points: o.points?.map(([x, y]) => [x + dx, y + dy] as [number, number]) });
    } else if (d.kind === 'resize') {
      const [lx, ly] = rotVec([pt[0] - d.start[0], pt[1] - d.start[1]], -d.orig.rot);
      const o = d.orig;
      if (o.kind === 'ink') {
        p.onLive(scaleInk(o, Math.max(4, o.w + lx), Math.max(4, o.h + ly)));
        return;
      }
      const w = Math.max(8, o.w + lx);
      // Images keep their aspect ratio.
      const h = o.kind === 'image' ? (w * o.h) / o.w : Math.max(8, o.h + ly);
      p.onLive({ ...o, w, h });
    }
  };

  const onUp = () => {
    const d = drag.current;
    drag.current = null;
    if (d?.kind === 'create') {
      const a = p.annots.find((x) => x.id === d.id);
      // A click without a drag makes a sensible default box.
      if (a && a.w < 3 && a.h < 3) p.onLive({ ...a, w: 120, h: a.kind === 'highlight' ? 14 : 40 });
      if (a) p.onSelect(a.id);
    }
  };

  const startOn = (e: RPointerEvent, a: Annotation, kind: 'move' | 'resize') => {
    if (p.tool !== 'select' || e.button !== 0 || p.editing === a.id) return;
    e.stopPropagation();
    (e.target as HTMLElement).setPointerCapture?.(e.pointerId);
    p.onSelect(a.id);
    p.onBegin();
    drag.current = { kind, start: pagePoint(e), orig: a };
  };

  const z = zoom;
  return (
    <div className="flex flex-col items-center gap-1.5">
      <div
        ref={box}
        data-page={item.key}
        style={{ width: disp.w * z, height: disp.h * z }}
        className={cn('relative shrink-0 bg-white shadow-[0_0_0_1px_var(--border),0_2px_10px_oklch(0_0_0/10%)]', p.tool !== 'select' && 'cursor-crosshair')}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
      >
        <div className="absolute left-1/2 top-1/2 origin-center" style={{ width: item.width * z, height: item.height * z, transform: `translate(-50%, -50%) rotate(${item.rotation}deg)` }}>
          <canvas ref={canvas} style={{ width: item.width * z, height: item.height * z }} className="block select-none" />
          {rendering && visible && <div className="absolute inset-0 animate-pulse bg-muted/40" />}
          {p.marks.map((m) => (
            <FieldValue key={m.key} m={m} z={z} font={p.formFont} />
          ))}
          <svg className="pointer-events-none absolute inset-0" width={item.width * z} height={item.height * z} viewBox={`0 0 ${item.width} ${item.height}`}>
            {p.annots
              .filter((a) => a.kind === 'ink')
              .map((a) => (
                <polyline key={a.id} points={(a.points ?? []).map(([x, y]) => `${x},${y}`).join(' ')} fill="none" stroke={a.color} strokeWidth={a.strokeWidth ?? 2} strokeLinecap="round" strokeLinejoin="round" />
              ))}
          </svg>
          {p.annots.map((a) => (
            <AnnotView key={a.id} a={a} z={z} p={p} startOn={startOn} />
          ))}
        </div>
      </div>
      <div className="text-[11px] tabular-nums text-faint">{p.index + 1}</div>
    </div>
  );
}

function AnnotView({ a, z, p, startOn }: { a: Annotation; z: number; p: PageViewProps; startOn(e: RPointerEvent, a: Annotation, k: 'move' | 'resize'): void }) {
  const sel = p.selected === a.id;
  const editing = p.editing === a.id;
  const interactive = p.tool === 'select';
  if (a.kind === 'ink') {
    const b = annotBounds(a);
    return (
      <div
        onPointerDown={(e) => startOn(e, a, 'move')}
        style={{ left: (b.x - 3) * z, top: (b.y - 3) * z, width: (b.w + 6) * z, height: (b.h + 6) * z }}
        className={cn('absolute', interactive ? 'cursor-move' : 'pointer-events-none', sel && 'outline outline-2 outline-offset-1 outline-signal')}
      >
        {sel && interactive && <span onPointerDown={(e) => startOn(e, a, 'resize')} className="absolute -bottom-1.5 -right-1.5 size-3 cursor-nwse-resize rounded-sm border border-white bg-signal" />}
      </div>
    );
  }
  const style: React.CSSProperties = {
    left: a.x * z,
    top: a.y * z,
    width: a.w * z,
    height: a.h * z,
    transform: a.rot ? `rotate(${a.rot}deg)` : undefined,
    transformOrigin: 'top left',
  };
  let inner: React.ReactNode = null;
  let cls = '';
  if (a.kind === 'highlight') style.background = `color-mix(in srgb, ${a.color} 38%, transparent)`;
  else if (a.kind === 'rect') style.border = `${Math.max(1, (a.strokeWidth ?? 1.5) * z)}px solid ${a.color}`;
  else if (a.kind === 'redact') {
    style.background = '#000';
    cls = 'ring-1 ring-red/70';
  } else if (a.kind === 'image' && a.assetId) {
    inner = <img src={p.assetUrls.get(a.assetId)} alt="" draggable={false} className="h-full w-full select-none" />;
  } else if (a.kind === 'text') {
    const fs = (a.fontSize ?? 12) * z;
    Object.assign(style, { color: a.color, fontSize: fs, lineHeight: 1.25, padding: 3 * z, fontFamily: fontCss(a.font), whiteSpace: 'pre', border: a.border ? `${1.5 * z}px solid ${a.color}` : undefined });
    inner = editing ? (
      <textarea
        autoFocus
        value={a.text ?? ''}
        onPointerDown={(e) => e.stopPropagation()}
        onChange={(e) => {
          const text = e.target.value;
          const lines = text.split('\n');
          const size = a.fontSize ?? 12;
          const longest = Math.max(...lines.map((l) => l.length), 4);
          p.onLive({ ...a, text, h: lines.length * size * 1.25 + 8, w: Math.max(a.w, longest * size * 0.58 + 10) });
        }}
        onBlur={() => p.onEdit(null)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === 'Escape') p.onEdit(null);
        }}
        className="h-full w-full resize-none overflow-hidden bg-transparent outline-none"
        style={{ font: 'inherit', color: 'inherit', lineHeight: 'inherit' }}
      />
    ) : (
      <span className="pointer-events-none">{a.text || <span className="opacity-40">Text</span>}</span>
    );
  }
  return (
    <div
      onPointerDown={(e) => startOn(e, a, 'move')}
      onDoubleClick={(e) => {
        if (a.kind !== 'text') return;
        e.stopPropagation();
        p.onBegin();
        p.onEdit(a.id);
      }}
      style={style}
      className={cn('absolute', cls, interactive ? 'cursor-move' : 'pointer-events-none', sel && 'outline outline-2 outline-offset-1 outline-signal')}
    >
      {inner}
      {sel && interactive && !editing && (
        <span onPointerDown={(e) => startOn(e, a, 'resize')} className="absolute -bottom-1.5 -right-1.5 size-3 cursor-nwse-resize rounded-sm border border-white bg-signal" />
      )}
    </div>
  );
}

/** A form value as the saved file shows it: the chosen base font, the field's size, pdf-lib's placement. */
function FieldValue({ m, z, font }: { m: FieldMark; z: number; font: FontFamily }) {
  const inner = m.pad - 1;
  return (
    <div className="pointer-events-none absolute overflow-hidden" style={{ left: m.x * z, top: m.y * z, width: m.w * z, height: m.h * z }}>
      {m.cover && <div className="absolute" style={{ inset: inner * z, background: m.cover }} />}
      {m.text && (
        <div
          className="absolute text-black"
          style={{
            left: m.pad * z,
            right: m.pad * z,
            fontFamily: fontCss(font),
            fontSize: m.size * z,
            textAlign: m.align,
            whiteSpace: m.multiline ? 'pre-wrap' : 'pre',
            ...(m.multiline
              ? { top: m.pad * z, lineHeight: 1.11 }
              : // One line, its baseline `drop` below the box centre: with line-height 1 the Arial baseline is about 0.35 em below the line's centre.
                { top: (m.h / 2 + m.drop - 0.85 * m.size) * z, lineHeight: 1 }),
          }}
        >
          {m.text}
        </div>
      )}
    </div>
  );
}
