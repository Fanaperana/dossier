import { ChevronRight, Copy, Globe, GripVertical, Layers, Minus, Plus, ShieldCheck, Trash2 } from 'lucide-react';
import { useState, type PointerEvent as ReactPointerEvent } from 'react';
import { ITEM_STATE, PROVES, itemSummary } from '@/components/pack-bits';
import { ChipInput, ComboPicker, DaysRule, Segmented, TypePicker } from '@/components/pack-fields';
import { TagInput } from '@/components/tag-input';
import { Input, Pill, Switch, Tip } from '@/components/ui';
import type { ItemCheck, PackItem } from '@/lib/api';
import { useApp } from '@/lib/store';
import { cn } from '@/lib/utils';

const VALID_PRESETS = [
  { days: null, label: 'No rule' },
  { days: 0, label: 'Not expired' },
  { days: 30, label: '1 month' },
  { days: 90, label: '3 months' },
  { days: 180, label: '6 months' },
  { days: 365, label: '1 year' },
];

const ISSUED_PRESETS = [
  { days: null, label: 'No rule' },
  { days: 30, label: '30 days' },
  { days: 90, label: '3 months' },
  { days: 180, label: '6 months' },
  { days: 365, label: '1 year' },
];

/** One row of the editor's form: label on the left, the control on the right. */
function Row({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-[136px_1fr] items-start gap-2 py-1">
      <div className="pt-1 text-[12px] text-muted-foreground" title={hint}>
        {label}
      </div>
      <div className="min-w-0">{children}</div>
    </div>
  );
}

export interface ItemCardProps {
  item: PackItem;
  index: number;
  total: number;
  open: boolean;
  check?: ItemCheck;
  dragging: boolean;
  dropBefore: boolean;
  dropAfter: boolean;
  onToggle(): void;
  onChange(patch: Partial<PackItem>): void;
  onMove(to: number): void;
  onDuplicate(): void;
  onDelete(): void;
  onDragStart(e: ReactPointerEvent): void;
}

/** An item of a pack in the editor: collapsed, a one-line summary; open, every rule. */
export function ItemCard({ item: it, index, total, open, check, dragging, dropBefore, dropAfter, onToggle, onChange, onMove, onDuplicate, onDelete, onDragStart }: ItemCardProps) {
  const { type, meta, country } = useApp();
  const [more, setMore] = useState(it.tags_any.length > 0 || it.words_any.length > 0 || !!it.country);
  const mode: 'types' | 'proves' = it.types.length || it.proves == null ? 'types' : 'proves';
  const summary = itemSummary(it, (t) => type(t)?.label ?? t, (c) => country(c)?.name ?? c);
  const s = check ? ITEM_STATE[check.state] : undefined;
  const label = it.label.trim() || 'Untitled item';

  return (
    <div
      data-item-index={index}
      // Alt+Up / Alt+Down move the item, from anywhere inside it.
      onKeyDown={(e) => {
        if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
        e.preventDefault();
        const to = e.key === 'ArrowUp' ? index - 1 : index + 1;
        if (to >= 0 && to < total) onMove(to);
      }}
      className={cn(
        'group/item relative rounded-lg border bg-card transition-shadow',
        open ? 'border-input shadow-sm' : 'border-border hover:border-input',
        dragging && 'opacity-50',
        dropBefore && 'before:absolute before:-top-[5px] before:inset-x-0 before:h-0.5 before:rounded-full before:bg-signal',
        dropAfter && 'after:absolute after:-bottom-[5px] after:inset-x-0 after:h-0.5 after:rounded-full after:bg-signal',
      )}
    >
      <div className="flex items-center gap-1 px-1.5 py-1.5">
        <Tip label="Drag to move (Alt+↑/↓)">
          <button aria-label={`Move ${label}`} onPointerDown={onDragStart} className="flex h-7 w-5 shrink-0 cursor-grab touch-none items-center justify-center rounded text-faint opacity-60 hover:bg-hover hover:text-foreground group-hover/item:opacity-100 active:cursor-grabbing">
            <GripVertical className="size-4" />
          </button>
        </Tip>
        <button aria-expanded={open} aria-label={open ? 'Collapse' : 'Expand'} onClick={onToggle} className="flex size-6 shrink-0 items-center justify-center rounded text-faint hover:bg-hover hover:text-foreground">
          <ChevronRight className={cn('size-4 transition-transform', open && 'rotate-90')} />
        </button>
        {open ? (
          <Input value={it.label} onChange={(e) => onChange({ label: e.target.value })} placeholder="What the form asks for, e.g. Passport" aria-label="Item name" className="h-7 flex-1 border-transparent bg-transparent px-1.5 text-[13.5px] font-medium shadow-none hover:bg-hover focus-visible:bg-card" autoFocus={!it.label} />
        ) : (
          <button onClick={onToggle} className="min-w-0 flex-1 px-1.5 text-left">
            <div className={cn('truncate text-[13px] font-medium', !it.label.trim() && 'text-faint')}>{label}</div>
            <div className="truncate text-[11.5px] text-faint">{summary}</div>
          </button>
        )}
        {s && check && (it.optional && check.state === 'missing' ? (
          <Pill title={check.problem ?? undefined}>Optional</Pill>
        ) : (
          <Pill tone={s.tone} icon={s.icon} title={check.problem ?? undefined}>{check.state === 'partial' ? `${check.good}/${it.count}` : s.label}</Pill>
        ))}
        <div className="flex shrink-0 items-center opacity-0 transition-opacity focus-within:opacity-100 group-hover/item:opacity-100">
          <Tip label="Duplicate">
            <button aria-label="Duplicate item" onClick={onDuplicate} className="flex size-6 items-center justify-center rounded text-faint hover:bg-hover hover:text-foreground">
              <Copy className="size-3.5" />
            </button>
          </Tip>
          <Tip label="Delete">
            <button aria-label="Delete item" onClick={onDelete} className="flex size-6 items-center justify-center rounded text-faint hover:bg-red-soft hover:text-red">
              <Trash2 className="size-3.5" />
            </button>
          </Tip>
        </div>
      </div>

      {open && (
        <div className="border-t border-border/70 px-3 pb-3 pt-2">
          <Row label="Accepts">
            <div className="space-y-1.5">
              <Segmented
                label="What counts"
                value={mode}
                options={[
                  { id: 'types', label: 'These types', icon: Layers },
                  { id: 'proves', label: 'Anything that proves…', icon: ShieldCheck },
                ]}
                onChange={(m) => onChange(m === 'types' ? { proves: null } : { types: [], proves: it.proves ?? 'identity' })}
              />
              {mode === 'types' ? (
                <TypePicker value={it.types} onChange={(types) => onChange({ types })} />
              ) : (
                <Segmented label="Proves" value={it.proves ?? 'identity'} options={PROVES} onChange={(proves) => onChange({ proves })} />
              )}
            </div>
          </Row>
          <Row label="How many" hint="The best ones are picked, e.g. the 3 latest statements">
            <div className="flex items-center gap-1.5">
              <div className="inline-flex items-center rounded-md border border-input bg-card">
                <button aria-label="One fewer" disabled={it.count <= 1} onClick={() => onChange({ count: Math.max(1, it.count - 1) })} className="flex size-6 items-center justify-center text-faint hover:text-foreground disabled:opacity-40">
                  <Minus className="size-3.5" />
                </button>
                <span className="w-6 text-center text-[12.5px] tabular-nums">{it.count}</span>
                <button aria-label="One more" disabled={it.count >= 20} onClick={() => onChange({ count: Math.min(20, it.count + 1) })} className="flex size-6 items-center justify-center text-faint hover:text-foreground disabled:opacity-40">
                  <Plus className="size-3.5" />
                </button>
              </div>
              <span className="text-[12px] text-faint">{it.count === 1 ? 'document' : 'documents, the best ones'}</span>
            </div>
          </Row>
          <Row label="Must stay valid for" hint="From today. Not expired: valid today is enough.">
            <DaysRule label="Must stay valid for at least" value={it.min_valid_days} onChange={(v) => onChange({ min_valid_days: v })} presets={VALID_PRESETS} />
          </Row>
          <Row label="Issued within the last" hint="A document without an issue date does not count.">
            <DaysRule label="Issued within the last" value={it.max_age_days} onChange={(v) => onChange({ max_age_days: v })} presets={ISSUED_PRESETS} />
          </Row>
          <Row label="Optional">
            <label className="flex h-7 items-center gap-2 text-[12px] text-faint">
              <Switch checked={it.optional} onChange={(v) => onChange({ optional: v })} label="Optional" />
              {it.optional ? 'The pack can be ready without it' : 'Required for the pack to be ready'}
            </label>
          </Row>
          <Row label="Note">
            <Input value={it.note} onChange={(e) => onChange({ note: e.target.value })} placeholder="Shown under the item, e.g. Bring the original" className="h-7" />
          </Row>
          <button onClick={() => setMore(!more)} aria-expanded={more} className="mt-1 flex h-6 items-center gap-1 rounded px-1 text-[12px] text-muted-foreground hover:bg-hover hover:text-foreground">
            <ChevronRight className={cn('size-3.5 transition-transform', more && 'rotate-90')} /> More rules
            {!more && (it.tags_any.length > 0 || it.words_any.length > 0 || it.country) && <span className="ml-1 size-1.5 rounded-full bg-signal" />}
          </button>
          {more && (
            <div className="mt-1 rounded-md bg-hover/50 px-2 py-1">
              <Row label="Tagged with" hint="One of these tags must be on the document">
                <TagInput value={it.tags_any} onChange={(tags_any) => onChange({ tags_any })} placeholder="Any tag…" />
              </Row>
              <Row label="Mentions a word" hint="Whole words; one must be in the title, tags, summary or text">
                <ChipInput value={it.words_any} onChange={(words_any) => onChange({ words_any })} placeholder="travel, schengen…" />
              </Row>
              <Row label="From country">
                <ComboPicker
                  icon={Globe}
                  value={it.country}
                  options={meta.countries.map((c) => ({ id: c.code, label: c.name, hint: c.code }))}
                  onChange={(country) => onChange({ country })}
                  placeholder="Any country"
                  empty="Any country"
                />
              </Row>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
