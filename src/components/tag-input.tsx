import { useRef, useState } from 'react';
import { useApp } from '@/lib/store';
import { cn } from '@/lib/utils';
import { TagPill } from './ui';

/** Same rule as `dossier_pure::tags::normalize`: leading `#` and spaces in any mix are dropped
 *  ("# #tax" is "tax", "# #" is no tag), words are joined by `-`, lower case. */
export function normalizeTag(t: string) {
  return t.replace(/^[\s#]+/u, '').toLowerCase().split(/\s+/u).filter(Boolean).join('-');
}

/** Tag chips with an inline input. Enter or comma adds what was typed, or the suggestion picked
 *  with the arrow keys; Backspace on empty removes the last. */
export function TagInput({ value, onChange, placeholder = 'Add a tag…', autoFocus }: { value: string[]; onChange(tags: string[]): void; placeholder?: string; autoFocus?: boolean }) {
  const { facets } = useApp();
  const [text, setText] = useState('');
  // -1: no suggestion picked, so Enter adds exactly what was typed.
  const [active, setActive] = useState(-1);
  const input = useRef<HTMLInputElement>(null);
  const q = normalizeTag(text);
  const suggestions = q ? facets.tags.map((t) => t.key).filter((t) => t.includes(q) && !value.includes(t)).slice(0, 6) : [];

  const add = (raw: string) => {
    const t = normalizeTag(raw);
    if (t && !value.includes(t)) onChange([...value, t]);
    setText('');
    setActive(-1);
  };

  return (
    <div className="relative flex min-h-7 w-full flex-wrap items-center gap-1 rounded-md px-1 py-0.5 hover:bg-hover focus-within:bg-hover" onClick={() => input.current?.focus()}>
      {value.map((t) => (
        <TagPill key={t} tag={t} onRemove={() => onChange(value.filter((x) => x !== t))} />
      ))}
      <input
        ref={input}
        value={text}
        autoFocus={autoFocus}
        onChange={(e) => {
          setText(e.target.value);
          setActive(-1);
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ',') {
            e.preventDefault();
            add(active >= 0 && suggestions[active] ? suggestions[active]! : text);
          } else if (e.key === 'Backspace' && !text && value.length) {
            onChange(value.slice(0, -1));
          } else if (e.key === 'ArrowDown') {
            e.preventDefault();
            setActive((a) => Math.min(suggestions.length - 1, a + 1));
          } else if (e.key === 'ArrowUp') {
            e.preventDefault();
            setActive((a) => Math.max(-1, a - 1));
          } else if (e.key === 'Escape') {
            setText('');
            setActive(-1);
          }
        }}
        onBlur={() => text.trim() && add(text)}
        placeholder={value.length ? '' : placeholder}
        className="h-6 min-w-20 flex-1 bg-transparent text-[13px] outline-none placeholder:text-faint"
      />
      {suggestions.length > 0 && (
        <div className="absolute left-0 top-full z-30 mt-1 w-56 rounded-md border border-border bg-popover p-1 shadow-lg">
          {suggestions.map((s, i) => (
            <button
              key={s}
              onMouseDown={(e) => {
                e.preventDefault();
                add(s);
              }}
              className={cn('flex h-7 w-full items-center rounded px-1.5 text-left', i === active && 'bg-hover')}
            >
              <TagPill tag={s} />
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
