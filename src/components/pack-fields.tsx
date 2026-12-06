import { Command } from 'cmdk';
import { Check, ChevronDown, Plus, X, type LucideIcon } from 'lucide-react';
import { Popover } from 'radix-ui';
import { useState, type ReactNode } from 'react';
import type { Pack } from '@/lib/api';
import { GROUP_TONE, iconByName, type Tone } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { cn } from '@/lib/utils';
import { PACK_EMOJI, PACK_ICONS, PACK_TONES, PackIcon, UNIT_DAYS, solidBg, splitDays, type Unit } from './pack-bits';
import { Pill, toneText } from './ui';

/* Small form parts for the pack editor (src/pages/pack-editor.tsx). */

const itemClass = 'flex h-7 cursor-default items-center gap-2 rounded-md px-2 text-[13px] data-[selected=true]:bg-hover [&_svg]:size-3.5 [&_svg]:shrink-0';
const groupClass = '[&_[cmdk-group-heading]]:flex [&_[cmdk-group-heading]]:items-center [&_[cmdk-group-heading]]:px-2 [&_[cmdk-group-heading]]:pb-0.5 [&_[cmdk-group-heading]]:pt-1.5 [&_[cmdk-group-heading]]:text-[11px] [&_[cmdk-group-heading]]:font-medium [&_[cmdk-group-heading]]:text-faint';
const popClass = 'z-50 rounded-lg border border-border bg-popover shadow-lg animate-in fade-in';
const searchClass = 'h-9 w-full border-b border-border bg-transparent px-2.5 text-[13px] outline-none placeholder:text-faint';

/** A row of choices, one active (Notion-like segmented control). */
export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { id: T; label: string; icon?: LucideIcon }[]; onChange(v: T): void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex flex-wrap gap-0.5 rounded-md bg-hover p-0.5">
      {options.map((o) => (
        <button
          key={o.id}
          role="radio"
          aria-checked={value === o.id}
          onClick={() => onChange(o.id)}
          className={cn('inline-flex h-6 items-center gap-1 rounded px-2 text-[12px] text-muted-foreground hover:text-foreground [&_svg]:size-3.5', value === o.id && 'bg-card font-medium text-foreground shadow-xs')}
        >
          {o.icon && <o.icon />}
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Accepted types: chips in their group colour, and a searchable picker grouped by type group. */
export function TypePicker({ value, onChange }: { value: string[]; onChange(v: string[]): void }) {
  const { meta, type } = useApp();
  const [open, setOpen] = useState(false);
  const groups = [...new Set(meta.doc_types.map((t) => t.group))];
  const toggle = (id: string) => onChange(value.includes(id) ? value.filter((x) => x !== id) : [...value, id]);
  return (
    <div className="flex flex-wrap items-center gap-1">
      {value.map((id) => {
        const t = type(id);
        const Icon = iconByName(t?.icon);
        return (
          <Pill key={id} tone={GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'} icon={Icon} className="pr-0.5">
            {t?.label ?? id}
            <button aria-label={`Remove ${t?.label ?? id}`} onClick={() => toggle(id)} className="ml-0.5 inline-flex rounded-sm p-px opacity-60 hover:bg-current/15 hover:opacity-100">
              <X className="size-3" />
            </button>
          </Pill>
        );
      })}
      <Popover.Root open={open} onOpenChange={setOpen}>
        <Popover.Trigger asChild>
          <button className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[12px] text-faint hover:bg-hover hover:text-foreground">
            <Plus className="size-3.5" /> {value.length ? 'Add type' : 'Choose types'}
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content align="start" sideOffset={4} className={cn(popClass, 'w-[300px]')}>
            <Command loop>
              <Command.Input autoFocus placeholder="Search types…" className={searchClass} />
              <Command.List className="max-h-[320px] overflow-y-auto p-1">
                <Command.Empty className="px-2 py-3 text-center text-[12.5px] text-faint">No type matches</Command.Empty>
                {groups.map((g) => (
                  <Command.Group key={g} heading={<GroupHeading group={g} />} className={groupClass}>
                    {meta.doc_types.filter((t) => t.group === g).map((t) => {
                      const Icon = iconByName(t.icon);
                      const on = value.includes(t.id);
                      return (
                        <Command.Item key={t.id} value={`${t.label} ${t.id} ${g}`} onSelect={() => toggle(t.id)} className={itemClass}>
                          <Icon className={toneText[GROUP_TONE[g] ?? 'gray']} />
                          <span className="min-w-0 flex-1 truncate">{t.label}</span>
                          {on && <Check className="text-signal" />}
                        </Command.Item>
                      );
                    })}
                  </Command.Group>
                ))}
              </Command.List>
            </Command>
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </div>
  );
}

function GroupHeading({ group }: { group: string }) {
  const tone: Tone = GROUP_TONE[group] ?? 'gray';
  return (
    <>
      <span className={cn('mr-1.5 inline-block size-2 rounded-full', solidBg[tone])} />
      {group}
    </>
  );
}

/** One value from a searchable list, or free text when `free` (the holder). */
export function ComboPicker({
  value,
  options,
  onChange,
  placeholder,
  empty,
  free,
  icon: Icon,
}: {
  value: string | null;
  options: { id: string; label: string; hint?: string }[];
  onChange(v: string | null): void;
  placeholder: string;
  empty: string;
  free?: boolean;
  icon?: LucideIcon;
}) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState('');
  const shown = options.find((o) => o.id === value)?.label ?? value;
  const pick = (v: string | null) => {
    onChange(v);
    setOpen(false);
    setQ('');
  };
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button className={cn('inline-flex h-7 max-w-full items-center gap-1.5 rounded-md px-1.5 text-[13px] hover:bg-hover', !value && 'text-faint')}>
          {Icon && <Icon className="size-3.5 shrink-0" />}
          <span className="truncate">{shown || placeholder}</span>
          <ChevronDown className="size-3.5 shrink-0 text-faint" />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="start" sideOffset={4} className={cn(popClass, 'w-[280px]')}>
          <Command loop>
            <Command.Input value={q} onValueChange={setQ} autoFocus placeholder={placeholder} className={searchClass} />
            <Command.List className="max-h-[280px] overflow-y-auto p-1">
              <Command.Empty className="px-2 py-3 text-center text-[12.5px] text-faint">{free && q.trim() ? '' : 'Nothing matches'}</Command.Empty>
              {value && (
                <Command.Item value="__clear" onSelect={() => pick(null)} className={itemClass}>
                  <X className="text-faint" /> <span className="text-muted-foreground">{empty}</span>
                </Command.Item>
              )}
              {free && q.trim() && !options.some((o) => o.label.toLowerCase() === q.trim().toLowerCase()) && (
                <Command.Item value={`__new ${q}`} onSelect={() => pick(q.trim())} className={itemClass}>
                  <Plus className="text-faint" /> Use “{q.trim()}”
                </Command.Item>
              )}
              {options.map((o) => (
                <Command.Item key={o.id} value={`${o.label} ${o.id}`} onSelect={() => pick(o.id)} className={itemClass}>
                  <span className="min-w-0 flex-1 truncate">{o.label}</span>
                  {o.hint && <span className="text-[11.5px] text-faint">{o.hint}</span>}
                  {o.id === value && <Check className="text-signal" />}
                </Command.Item>
              ))}
            </Command.List>
          </Command>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** Free words as chips: Enter or comma adds, Backspace on empty removes the last. */
export function ChipInput({ value, onChange, placeholder }: { value: string[]; onChange(v: string[]): void; placeholder: string }) {
  const [text, setText] = useState('');
  const add = () => {
    const w = text.trim().toLowerCase();
    if (w && !value.includes(w)) onChange([...value, w]);
    setText('');
  };
  return (
    <div className="flex min-h-7 w-full flex-wrap items-center gap-1 rounded-md px-1 py-0.5 hover:bg-hover focus-within:bg-hover">
      {value.map((w) => (
        <Pill key={w} className="pr-0.5">
          {w}
          <button aria-label={`Remove ${w}`} onClick={() => onChange(value.filter((x) => x !== w))} className="ml-0.5 inline-flex rounded-sm p-px opacity-60 hover:bg-current/15 hover:opacity-100">
            <X className="size-3" />
          </button>
        </Pill>
      ))}
      <input
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ',') {
            e.preventDefault();
            add();
          } else if (e.key === 'Backspace' && !text && value.length) onChange(value.slice(0, -1));
        }}
        onBlur={add}
        placeholder={value.length ? '' : placeholder}
        className="h-6 min-w-24 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint"
      />
    </div>
  );
}

/**
 * A days rule in plain words with presets: [No rule] [Not expired] [6 months] … [Custom: 45 days ▾].
 * The model stores days; null is "no rule".
 */
export function DaysRule({ value, onChange, presets, label }: { value: number | null; onChange(v: number | null): void; presets: { days: number | null; label: string }[]; label: string }) {
  const preset = presets.find((p) => p.days === value);
  const [custom, setCustom] = useState(!preset);
  const parts = splitDays(value ?? 30);
  const isCustom = custom || !preset;
  return (
    <div className="flex flex-wrap items-center gap-1" role="group" aria-label={label}>
      {presets.map((p) => (
        <Chip
          key={p.label}
          on={!isCustom && p.days === value}
          onClick={() => {
            setCustom(false);
            onChange(p.days);
          }}
        >
          {p.label}
        </Chip>
      ))}
      <Chip
        on={isCustom}
        onClick={() => {
          setCustom(true);
          if (value == null) onChange(45);
        }}
      >
        Custom
      </Chip>
      {isCustom && (
        <span className="inline-flex items-center gap-1">
          <input
            type="number"
            min={value === 0 ? 0 : 1}
            aria-label={`${label}: number`}
            value={value == null ? '' : parts.n}
            onChange={(e) => onChange(e.target.value === '' ? null : Math.max(0, Math.round(Number(e.target.value))) * UNIT_DAYS[parts.unit])}
            className="h-6 w-14 rounded border border-input bg-card px-1.5 text-[12.5px] outline-none focus-visible:border-ring"
          />
          <select
            aria-label={`${label}: unit`}
            value={parts.unit}
            onChange={(e) => onChange((value == null ? 1 : parts.n) * UNIT_DAYS[e.target.value as Unit])}
            className="h-6 rounded border border-input bg-card px-1 text-[12.5px] outline-none"
          >
            {(Object.keys(UNIT_DAYS) as Unit[]).map((u) => (
              <option key={u} value={u}>
                {u}
              </option>
            ))}
          </select>
        </span>
      )}
    </div>
  );
}

export function Chip({ on, onClick, children }: { on: boolean; onClick(): void; children: ReactNode }) {
  return (
    <button
      aria-pressed={on}
      onClick={onClick}
      className={cn('inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[12px] [&_svg]:size-3.5', on ? 'border-signal/50 bg-signal-soft font-medium text-signal' : 'border-border text-muted-foreground hover:bg-hover hover:text-foreground')}
    >
      {children}
    </button>
  );
}

/** The pack's icon (Lucide set or emoji) and colour. */
export function LookPicker({ pack, onChange }: { pack: Pick<Pack, 'icon' | 'tone'>; onChange(patch: { icon?: string; tone?: string }): void }) {
  const [open, setOpen] = useState(false);
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button aria-label="Change the icon and colour" className="rounded-lg outline-none ring-signal/40 hover:ring-2 focus-visible:ring-2">
          <PackIcon pack={pack} size="lg" className="size-12 [&_svg]:size-6 text-[26px]" />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="start" sideOffset={6} className={cn(popClass, 'w-[296px] p-2')}>
          <div className="px-1 pb-1 text-[11px] font-medium text-faint">Icon</div>
          <div className="grid grid-cols-8 gap-0.5">
            {Object.entries(PACK_ICONS).map(([name, Icon]) => (
              <button key={name} aria-label={name} aria-pressed={pack.icon === name} onClick={() => onChange({ icon: name })} className={cn('flex size-8 items-center justify-center rounded text-muted-foreground hover:bg-hover hover:text-foreground', pack.icon === name && 'bg-hover text-foreground ring-1 ring-signal/50')}>
                <Icon className="size-4" />
              </button>
            ))}
            {PACK_EMOJI.map((e) => (
              <button key={e} aria-pressed={pack.icon === e} onClick={() => onChange({ icon: e })} className={cn('flex size-8 items-center justify-center rounded text-[17px] hover:bg-hover', pack.icon === e && 'bg-hover ring-1 ring-signal/50')}>
                {e}
              </button>
            ))}
          </div>
          <div className="px-1 pb-1 pt-2 text-[11px] font-medium text-faint">Colour</div>
          <div className="flex gap-1 px-1">
            {PACK_TONES.map((t) => (
              <button key={t} aria-label={t} aria-pressed={(pack.tone || 'gray') === t} onClick={() => onChange({ tone: t })} className={cn('size-6 rounded-full ring-offset-2 ring-offset-popover', solidBg[t], (pack.tone || 'gray') === t && 'ring-2 ring-foreground/40')} />
            ))}
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
