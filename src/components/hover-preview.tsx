import { NotebookText } from 'lucide-react';
import { HoverCard } from 'radix-ui';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { api, fileUrl, type DocDetail, type DocSummary, type Page } from '@/lib/api';
import { GROUP_TONE, STATUS, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { cn, day, daysUntil, relative, untilText } from '@/lib/utils';
import { Pill, TagPill, toneText } from './ui';

const cardClass = 'z-50 w-[320px] overflow-hidden rounded-lg border border-border bg-popover text-[12.5px] shadow-xl animate-in fade-in zoom-in-95';

/** Wrap anything that names a document: hovering shows its picture and key facts. */
/** When the last click on any hover target happened: a click opens something, and the layout that
 *  follows (a side preview sliding in) must not pop a hover card under the still pointer. */
let lastClick = 0;

export function DocHover({ id, doc, children, side = 'right', disabled = false }: { id: string; doc?: DocSummary; children: ReactNode; side?: 'top' | 'right' | 'bottom' | 'left'; disabled?: boolean }) {
  const [open, setOpen] = useState(false);
  const clicked = useRef(false);
  return (
    <HoverCard.Root openDelay={450} closeDelay={80} open={open && !disabled} onOpenChange={(o) => setOpen(o && !disabled && !clicked.current && Date.now() - lastClick > 1200)}>
      {/* A click means "open it": close the card, and keep it closed until the pointer leaves. */}
      <HoverCard.Trigger
        asChild
        onPointerDown={() => {
          clicked.current = true;
          lastClick = Date.now();
          setOpen(false);
        }}
        onPointerLeave={() => (clicked.current = false)}
      >
        {children}
      </HoverCard.Trigger>
      <HoverCard.Portal>
        <HoverCard.Content side={side} align="start" sideOffset={8} collisionPadding={12} className={cardClass}>
          {open && <DocCard id={id} initial={doc} />}
        </HoverCard.Content>
      </HoverCard.Portal>
    </HoverCard.Root>
  );
}

function DocCard({ id, initial }: { id: string; initial?: DocSummary }) {
  const { type, country } = useApp();
  const [d, setD] = useState<DocSummary | DocDetail | undefined>(initial);
  const [summary, setSummary] = useState<string>('');
  useEffect(() => {
    let live = true;
    void api.doc(id).then(
      (x) => {
        if (!live) return;
        setD(x);
        setSummary(x.summary);
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, [id]);
  if (!d) return <div className="p-3 text-faint">Loading…</div>;
  const t = type(d.doc_type);
  const Icon = iconByName(t?.icon);
  const s = STATUS[d.status];
  const n = daysUntil(d.expiry_date);
  return (
    <div>
      <div className="paper-bg flex h-36 items-center justify-center overflow-hidden border-b border-border">
        {d.has_thumb ? <img src={fileUrl(d.id, 'thumb')} alt="" className="h-full w-full object-cover object-top" /> : <Icon className={cn('size-8', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} strokeWidth={1.5} />}
      </div>
      <div className="space-y-1.5 p-3">
        <div className="font-medium leading-snug">{d.title}</div>
        <div className="flex flex-wrap items-center gap-1">
          <Pill tone={GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'}>{t?.label ?? d.doc_type}</Pill>
          {d.country && <Pill>{country(d.country)?.name ?? d.country}</Pill>}
          {d.expiry_date && (
            <Pill tone={s.tone} icon={s.icon}>
              {n !== null ? untilText(n) : s.label}
            </Pill>
          )}
        </div>
        <div className="grid grid-cols-[64px_1fr] gap-x-2 gap-y-0.5 text-muted-foreground">
          {d.holder && (
            <>
              <span className="text-faint">Holder</span>
              <span className="truncate">{d.holder}</span>
            </>
          )}
          {d.doc_number && (
            <>
              <span className="text-faint">Number</span>
              <span className="truncate font-mono text-[11.5px]">{d.doc_number}</span>
            </>
          )}
          {d.expiry_date && (
            <>
              <span className="text-faint">Expires</span>
              <span>{day(d.expiry_date)}</span>
            </>
          )}
        </div>
        {summary && <p className="line-clamp-2 text-muted-foreground">{summary}</p>}
        {d.tags.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {d.tags.slice(0, 5).map((x) => (
              <TagPill key={x} tag={x} />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

/** Hover card for a page: title, tags and the start of its text. */
export function PageHover({ id, children, side = 'right' }: { id: string; children: ReactNode; side?: 'top' | 'right' | 'bottom' | 'left' }) {
  const [open, setOpen] = useState(false);
  const clicked = useRef(false);
  const [p, setP] = useState<Page | null>(null);
  useEffect(() => {
    if (open && !p) void api.page(id).then(setP, () => {});
  }, [open, id, p]);
  return (
    <HoverCard.Root openDelay={450} closeDelay={80} open={open} onOpenChange={setOpen}>
      {/* A click means "open it": close the card, and keep it closed until the pointer leaves. */}
      <HoverCard.Trigger
        asChild
        onPointerDown={() => {
          clicked.current = true;
          setOpen(false);
        }}
        onPointerLeave={() => (clicked.current = false)}
      >
        {children}
      </HoverCard.Trigger>
      <HoverCard.Portal>
        <HoverCard.Content side={side} align="start" sideOffset={8} collisionPadding={12} className={cardClass}>
          {!p ? (
            <div className="p-3 text-faint">Loading…</div>
          ) : (
            <div className="space-y-1.5 p-3">
              <div className="flex items-center gap-2 font-medium">
                {p.icon ? <span>{p.icon}</span> : <NotebookText className="size-4 text-muted-foreground" />}
                {p.title}
              </div>
              <p className="line-clamp-5 whitespace-pre-line text-muted-foreground">{p.body.replace(/\[\[(file|page):[^|\]]+\|?([^\]]*)\]\]/g, '$2').replace(/[#*`>]/g, '').trim().slice(0, 400) || 'Empty page'}</p>
              <div className="flex flex-wrap items-center gap-1">
                {p.tags.map((x) => (
                  <TagPill key={x} tag={x} />
                ))}
                <span className="ml-auto text-[11.5px] text-faint">edited {relative(p.updated_at)}</span>
              </div>
            </div>
          )}
        </HoverCard.Content>
      </HoverCard.Portal>
    </HoverCard.Root>
  );
}

