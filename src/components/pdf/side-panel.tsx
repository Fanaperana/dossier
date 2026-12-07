import { Check, Download, History, LoaderCircle, MousePointer2, RotateCcw, Sparkles, SquareMenu, Trash2, TriangleAlert, X } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { Button, Input, Select, Switch, Textarea, Tip } from '@/components/ui';
import { versionUrl, type Version } from '@/lib/api';
import { bytes, cn, relative } from '@/lib/utils';
import type { FieldInfo } from './build';
import { COLORS, FONTS, HIGHLIGHT, fontCss, type Annotation, type FontFamily } from './model';

export type PanelTab = 'form' | 'item' | 'versions';

export interface SidePanelProps {
  docId: string;
  tab: PanelTab;
  setTab(t: PanelTab): void;
  fields: FieldInfo[];
  /** The PDF is still opening (its form fields are not known yet). */
  loading?: boolean;
  values: Record<string, string>;
  onValue(name: string, value: string): void;
  /** Font of filled-in form values. */
  formFont: FontFamily;
  onFormFont(f: FontFamily): void;
  suggestions: Record<string, string> | null;
  /** Counts for the last AI fill: fixed when it ran, plus how many values were applied since. */
  ai: { suggested: number; accepted: number } | null;
  filling: boolean;
  onFill(): void;
  onAccept(names: string[]): void;
  onDismiss(): void;
  flatten: boolean;
  setFlatten(v: boolean): void;
  selected: Annotation | null;
  onChange(a: Annotation): void;
  onDelete(): void;
  versions: Version[] | null;
  onRestore(v: Version): void;
  redactions: number;
}

function Tab({ on, onClick, children }: { on: boolean; onClick(): void; children: ReactNode }) {
  return (
    <button onClick={onClick} className={cn('-mb-px flex h-9 items-center gap-1.5 border-b-2 px-2 text-[12.5px] [&_svg]:size-3.5', on ? 'border-signal font-medium text-foreground' : 'border-transparent text-muted-foreground hover:text-foreground')}>
      {children}
    </button>
  );
}

export function SidePanel(p: SidePanelProps) {
  return (
    <aside className="flex w-[280px] shrink-0 flex-col border-l border-border bg-background">
      <nav className="flex shrink-0 items-center gap-1 border-b border-border px-2">
        <Tab on={p.tab === 'form'} onClick={() => p.setTab('form')}>
          <SquareMenu /> Form {p.fields.length > 0 && <span className="text-faint">{p.fields.length}</span>}
        </Tab>
        <Tab on={p.tab === 'item'} onClick={() => p.setTab('item')}>
          <MousePointer2 /> Selection
        </Tab>
        <Tab on={p.tab === 'versions'} onClick={() => p.setTab('versions')}>
          <History /> Versions
        </Tab>
      </nav>
      {p.redactions > 0 && (
        <div className="flex gap-2 border-b border-border bg-red-soft px-3 py-2 text-[12px] text-red">
          <TriangleAlert className="mt-px size-3.5 shrink-0" />
          <span>
            {p.redactions} redaction{p.redactions === 1 ? '' : 's'}. On save, pages with a redaction become images: the hidden text is removed for good, and the rest of that page can no longer be
            selected as text.
          </span>
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {p.tab === 'form' && <FormTab {...p} />}
        {p.tab === 'item' && <ItemTab {...p} />}
        {p.tab === 'versions' && <VersionsTab {...p} />}
      </div>
    </aside>
  );
}

function FormTab(p: SidePanelProps) {
  const [filter, setFilter] = useState('');
  if (p.loading) return <div className="p-4 text-[12.5px] text-faint">Loading…</div>;
  if (!p.fields.length) return <div className="p-4 text-[12.5px] text-muted-foreground">This PDF has no fillable form fields. Use the text tool to type on it.</div>;
  const shown = p.fields.filter((f) => f.name.toLowerCase().includes(filter.toLowerCase()));
  const sugg = p.suggestions;
  return (
    <div className="space-y-3 p-3">
      <Button variant="primary" className="w-full" disabled={p.filling} onClick={p.onFill}>
        {p.filling ? <LoaderCircle className="animate-spin" /> : <Sparkles />} Fill from my vault
      </Button>
      <div className="flex items-center gap-2">
        <span className="w-20 text-muted-foreground">Field font</span>
        <FontSelect value={p.formFont} onChange={p.onFormFont} label="Font of filled-in values" />
      </div>
      {p.ai && (
        <div className="rounded-md border border-purple/40 bg-purple-soft p-2 text-[12px]">
          <div className="flex items-center gap-1.5 font-medium text-purple">
            <Sparkles className="size-3.5" /> AI suggested {p.ai.suggested} of {p.fields.length} · {p.ai.accepted} accepted
          </div>
          <div className="mt-0.5 text-muted-foreground">{sugg ? 'Check the purple values, then apply them.' : 'No suggestions left to check.'}</div>
          {sugg && (
          <div className="mt-2 flex gap-1.5">
            <Button size="sm" variant="primary" onClick={() => p.onAccept(Object.keys(sugg))}>
              <Check /> Apply all
            </Button>
            <Button size="sm" onClick={p.onDismiss}>
              <X /> Discard
            </Button>
          </div>
          )}
        </div>
      )}
      <Input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter fields" className="h-7" />
      <div className="space-y-2">
        {shown.map((f) => {
          const s = sugg?.[f.name];
          const v = p.values[f.name] ?? '';
          return (
            <div key={f.name} className={cn('space-y-1 rounded-md p-1.5', s !== undefined && 'bg-purple-soft')}>
              <div className="flex items-center gap-1 text-[11.5px] text-muted-foreground">
                <span className="min-w-0 flex-1 truncate" title={f.name}>
                  {f.name}
                </span>
                {s !== undefined && (
                  <Tip label={`Use “${s}”`}>
                    <button onClick={() => p.onAccept([f.name])} className="rounded px-1 text-purple hover:bg-hover">
                      <Check className="size-3.5" />
                    </button>
                  </Tip>
                )}
              </div>
              {f.kind === 'checkbox' ? (
                <Switch checked={(s ?? v) === 'true'} onChange={(x) => p.onValue(f.name, String(x))} label={f.name} />
              ) : f.kind === 'text' ? (
                <Input value={s ?? v} onChange={(e) => p.onValue(f.name, e.target.value)} className={cn('h-7', s !== undefined && 'border-purple/50 text-purple')} />
              ) : (
                <Select value={s ?? v} onChange={(e) => p.onValue(f.name, e.target.value)} className="h-7">
                  <option value="">—</option>
                  {f.options.map((o) => (
                    <option key={o} value={o}>
                      {o}
                    </option>
                  ))}
                </Select>
              )}
            </div>
          );
        })}
      </div>
      <label className="flex items-center gap-2 border-t border-border pt-3 text-[12.5px]">
        <Switch checked={p.flatten} onChange={p.setFlatten} label="Flatten" />
        <span>
          Flatten on save
          <span className="block text-[11.5px] text-faint">Values become part of the page and can no longer be edited. Always on when pages change.</span>
        </span>
      </label>
    </div>
  );
}

function ItemTab(p: SidePanelProps) {
  const a = p.selected;
  if (!a) return <div className="p-4 text-[12.5px] text-muted-foreground">Select a mark on a page to change it. Double-click a text box to edit its text.</div>;
  const label = { text: 'Text', highlight: 'Highlight', rect: 'Box', ink: 'Drawing', image: 'Image', redact: 'Redaction' }[a.kind];
  return (
    <div className="space-y-3 p-3 text-[12.5px]">
      <div className="flex items-center gap-2">
        <span className="flex-1 font-medium">{label}</span>
        <Button variant="danger" size="sm" onClick={p.onDelete}>
          <Trash2 /> Delete
        </Button>
      </div>
      {a.kind === 'text' && (
        <>
          <Textarea value={a.text ?? ''} onChange={(e) => p.onChange({ ...a, text: e.target.value, h: e.target.value.split('\n').length * (a.fontSize ?? 12) * 1.25 + 8 })} rows={3} />
          <div className="flex items-center gap-2">
            <span className="w-20 text-muted-foreground">Font</span>
            <FontSelect value={a.font ?? 'sans'} onChange={(font) => p.onChange({ ...a, font })} label="Font" />
          </div>
          <div className="flex items-center gap-2">
            <span className="w-20 text-muted-foreground">Size</span>
            <Select value={a.fontSize ?? 12} onChange={(e) => p.onChange({ ...a, fontSize: Number(e.target.value), h: (a.text ?? '').split('\n').length * Number(e.target.value) * 1.25 + 8 })} className="h-7 w-24">
              {[8, 9, 10, 11, 12, 14, 16, 18, 24, 32].map((s) => (
                <option key={s} value={s}>
                  {s} pt
                </option>
              ))}
            </Select>
          </div>
          <label className="flex items-center gap-2">
            <span className="w-20 text-muted-foreground">Border</span>
            <Switch checked={!!a.border} onChange={(v) => p.onChange({ ...a, border: v })} label="Border" />
          </label>
        </>
      )}
      {(a.kind === 'text' || a.kind === 'rect' || a.kind === 'ink' || a.kind === 'highlight') && (
        <div className="flex items-center gap-2">
          <span className="w-20 text-muted-foreground">Colour</span>
          <div className="flex gap-1">
            {(a.kind === 'highlight' ? [HIGHLIGHT, '#4ade80', '#60a5fa', '#f472b6'] : COLORS).map((c) => (
              <button key={c} aria-label={c} onClick={() => p.onChange({ ...a, color: c })} className={cn('size-5 rounded-full border border-border', a.color === c && 'ring-2 ring-signal ring-offset-1 ring-offset-background')} style={{ background: c }} />
            ))}
          </div>
        </div>
      )}
      {(a.kind === 'rect' || a.kind === 'ink') && (
        <div className="flex items-center gap-2">
          <span className="w-20 text-muted-foreground">Line</span>
          <Select value={a.strokeWidth ?? 2} onChange={(e) => p.onChange({ ...a, strokeWidth: Number(e.target.value) })} className="h-7 w-24">
            {[1, 1.5, 2, 3, 4, 6].map((s) => (
              <option key={s} value={s}>
                {s} pt
              </option>
            ))}
          </Select>
        </div>
      )}
      {a.kind === 'redact' && <p className="text-muted-foreground">Everything under this box is removed from the saved file. The page is saved as an image.</p>}
      <div className="text-[11.5px] tabular-nums text-faint">
        {Math.round(a.w)} × {Math.round(a.h)} pt at {Math.round(a.x)}, {Math.round(a.y)}
      </div>
    </div>
  );
}

function VersionsTab(p: SidePanelProps) {
  if (p.versions === null) return <div className="p-4 text-[12.5px] text-faint">Loading…</div>;
  if (!p.versions.length) return <div className="p-4 text-[12.5px] text-muted-foreground">No earlier versions. Each save keeps the previous file here.</div>;
  return (
    <div className="p-2">
      {p.versions.map((v) => (
        <div key={v.id} className="group flex items-start gap-2 rounded-md p-2 hover:bg-hover">
          <History className="mt-0.5 size-3.5 shrink-0 text-faint" />
          <div className="min-w-0 flex-1 text-[12.5px]">
            <div className="truncate" title={v.note}>
              {v.note || 'Earlier version'}
            </div>
            <div className="text-[11.5px] text-faint">
              {relative(v.created_at)} · {bytes(v.size)}
            </div>
          </div>
          <Tip label="Download this version">
            <a href={versionUrl(p.docId, v.id)} download={`version-${v.id}.pdf`} className="rounded p-1 text-faint opacity-0 hover:bg-accent hover:text-foreground group-hover:opacity-100">
              <Download className="size-3.5" />
            </a>
          </Tip>
          <Tip label="Restore (the current file becomes a version)">
            <button onClick={() => p.onRestore(v)} className="rounded p-1 text-faint opacity-0 hover:bg-accent hover:text-foreground group-hover:opacity-100">
              <RotateCcw className="size-3.5" />
            </button>
          </Tip>
        </div>
      ))}
    </div>
  );
}

/** Sans, Serif or Mono, each option shown in its own font. Mono looks like a typed paper form. */
export function FontSelect({ value, onChange, label, className }: { value: FontFamily; onChange(f: FontFamily): void; label: string; className?: string }) {
  return (
    <Select value={value} onChange={(e) => onChange(e.target.value as FontFamily)} className={cn('h-7 w-24', className)} aria-label={label} style={{ fontFamily: fontCss(value) }}>
      {FONTS.map((f) => (
        <option key={f.id} value={f.id} style={{ fontFamily: f.css }}>
          {f.label}
        </option>
      ))}
    </Select>
  );
}
