import { FileText, NotebookText } from 'lucide-react';
import { useEffect, useState } from 'react';
import { DocHover, PageHover } from '@/components/hover-preview';
import { Pill, TagPill } from '@/components/ui';
import { api, fileUrl, type DocDetail, type Page } from '@/lib/api';
import { GROUP_TONE, STATUS, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { daysUntil, relative, untilText } from '@/lib/utils';
import './editor.css';

export type LinkKind = 'file' | 'page';
export { docDetails, pageDetails } from './link-details';

/** `[[file:<id>|<label>]]` or `[[page:<id>|<label>]]`, anywhere in text. */
export const LINK_RE = /\[\[(file|page):([^|\]\s]+)(?:\|([^\]\n]*))?\]\]/g;

/** Lucide paths as SVG strings, for CodeMirror widgets (plain DOM, no React). */
export const SVG = {
  file: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/></svg>',
  page: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4"/><path d="M2 6h4"/><path d="M2 10h4"/><path d="M2 14h4"/><path d="M2 18h4"/><path d="M21.378 5.626a1 1 0 1 0-3.004-3.004l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z"/></svg>',
};

/** Ids of documents linked from a page body, in order. */
export function linkedDocIds(body: string) {
  const ids: string[] = [];
  for (const m of body.matchAll(LINK_RE)) if (m[1] === 'file' && !ids.includes(m[2]!)) ids.push(m[2]!);
  return ids;
}

/** A chip for a link, used in the read view and the side panel. Hover shows a preview. */
export function LinkChip({ kind, id, label, onOpen }: { kind: LinkKind; id: string; label: string; onOpen(kind: LinkKind, id: string): void }) {
  const chip = (
    <button type="button" className="pg-chip" data-kind={kind} onClick={() => onOpen(kind, id)}>
      {kind === 'file' ? <FileText /> : <NotebookText />}
      <span className="truncate">{label || 'Untitled'}</span>
    </button>
  );
  return kind === 'file' ? <DocHover id={id}>{chip}</DocHover> : <PageHover id={id}>{chip}</PageHover>;
}

/** The card shown when the pointer rests on a chip inside the editor. */
export function FloatingLinkCard({ kind, id, rect, onEnter, onLeave }: { kind: LinkKind; id: string; rect: DOMRect; onEnter(): void; onLeave(): void }) {
  const { type } = useApp();
  const [doc, setDoc] = useState<DocDetail | null>(null);
  const [page, setPage] = useState<Page | null>(null);
  const [missing, setMissing] = useState(false);
  useEffect(() => {
    let live = true;
    setDoc(null);
    setPage(null);
    setMissing(false);
    const fail = () => live && setMissing(true);
    if (kind === 'file') void api.doc(id).then((d) => live && setDoc(d), fail);
    else void api.page(id).then((p) => live && setPage(p), fail);
    return () => {
      live = false;
    };
  }, [kind, id]);

  const width = 300;
  const left = Math.min(window.innerWidth - width - 12, Math.max(12, rect.left));
  const below = rect.bottom + 8 + 260 < window.innerHeight;
  const style = below ? { left, top: rect.bottom + 6, width } : { left, bottom: window.innerHeight - rect.top + 6, width };

  let body;
  if (missing) body = <div className="p-3 text-faint">{kind === 'file' ? 'This document is not in the vault any more.' : 'This page was deleted.'}</div>;
  else if (doc) {
    const t = type(doc.doc_type);
    const Icon = iconByName(t?.icon);
    const s = STATUS[doc.status];
    const n = daysUntil(doc.expiry_date);
    body = (
      <>
        <div className="paper-bg flex h-28 items-center justify-center overflow-hidden border-b border-border">
          {doc.has_thumb ? <img src={fileUrl(doc.id, 'thumb')} alt="" className="h-full w-full object-cover object-top" /> : <Icon className="size-7 text-faint" strokeWidth={1.5} />}
        </div>
        <div className="space-y-1.5 p-3">
          <div className="font-medium leading-snug">{doc.title}</div>
          <div className="flex flex-wrap gap-1">
            <Pill tone={GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'}>{t?.label ?? doc.doc_type}</Pill>
            {doc.expiry_date && (
              <Pill tone={s.tone} icon={s.icon}>
                {n !== null ? untilText(n) : s.label}
              </Pill>
            )}
          </div>
          {doc.summary && <p className="line-clamp-2 text-muted-foreground">{doc.summary}</p>}
          <div className="text-[11.5px] text-faint">Click to open</div>
        </div>
      </>
    );
  } else if (page) {
    body = (
      <div className="space-y-1.5 p-3">
        <div className="flex items-center gap-2 font-medium">
          <span>{page.icon || '📄'}</span>
          {page.title}
        </div>
        <p className="line-clamp-4 text-muted-foreground">{page.body.replace(LINK_RE, (_m, _k, _i, l: string | undefined) => l ?? '').replace(/[#*`>]/g, '').trim().slice(0, 300) || 'Empty page'}</p>
        <div className="flex flex-wrap items-center gap-1">
          {page.tags.map((x) => (
            <TagPill key={x} tag={x} />
          ))}
          <span className="ml-auto text-[11.5px] text-faint">edited {relative(page.updated_at)}</span>
        </div>
      </div>
    );
  } else body = <div className="p-3 text-faint">Loading…</div>;

  return (
    <div
      onMouseEnter={onEnter}
      onMouseLeave={onLeave}
      style={style}
      className="fixed z-50 overflow-hidden rounded-lg border border-border bg-popover text-[12.5px] shadow-xl animate-in fade-in zoom-in-95"
    >
      {body}
    </div>
  );
}
