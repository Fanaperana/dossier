import { History, Link2, NotebookText, RotateCcw, Trash2 } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { api, versionUrl, type Related, type Version } from '@/lib/api';
import { GROUP_TONE, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { bytes, cn, message, relative } from '@/lib/utils';
import { DocHover, PageHover } from './hover-preview';
import { Button, Empty, SectionLabel, toneText } from './ui';

function Row({ icon, title, why, onClick }: { icon: ReactNode; title: string; why?: string; onClick(): void }) {
  return (
    <button onClick={onClick} className="flex h-8 w-full items-center gap-2 rounded-md px-2 text-left text-[13px] hover:bg-hover">
      <span className="flex size-4 shrink-0 items-center justify-center [&_svg]:size-4">{icon}</span>
      <span className="min-w-0 flex-1 truncate">{title}</span>
      {why && <span className="max-w-[45%] shrink-0 truncate text-[11.5px] text-faint">{why}</span>}
    </button>
  );
}

/** Backlinks, links and related items (shared tags, same holder) for a document or a page. */
export function RelatedList({ kind, id, onCount }: { kind: 'file' | 'page'; id: string; onCount?(n: number): void }) {
  const { go, type, version } = useApp();
  const [r, setR] = useState<Related | null>(null);
  useEffect(() => {
    let live = true;
    void api.related(kind, id).then((x) => {
      if (!live) return;
      setR(x);
      onCount?.(x.backlinks.length + x.links_docs.length + x.links_pages.length + x.docs.length + x.pages.length);
    });
    return () => {
      live = false;
    };
  }, [kind, id, version, onCount]);
  if (!r) return null;
  const openDoc = (d: string) => go({ name: 'docs', filter: {}, title: 'All documents', peek: d });
  const docIcon = (t: string) => {
    const dt = type(t);
    const Icon = iconByName(dt?.icon);
    return <Icon className={toneText[GROUP_TONE[dt?.group ?? 'Other'] ?? 'gray']} />;
  };
  const page = (p: { id: string; title: string; icon: string }, why?: string) => (
    <PageHover key={p.id} id={p.id} side="left">
      <div>
        <Row icon={p.icon ? <span className="text-[13px]">{p.icon}</span> : <NotebookText className="text-faint" />} title={p.title} why={why} onClick={() => go({ name: 'page', id: p.id })} />
      </div>
    </PageHover>
  );
  const empty = !r.backlinks.length && !r.links_docs.length && !r.links_pages.length && !r.docs.length && !r.pages.length;
  if (empty) {
    return (
      <Empty icon={Link2} title="Nothing related yet">
        Add tags (shared tags connect items), or link this {kind === 'file' ? 'document' : 'page'} from a page with <code className="font-mono">[[</code>.
      </Empty>
    );
  }
  return (
    <div className="space-y-4 px-4 py-3">
      {r.backlinks.length > 0 && (
        <div>
          <SectionLabel>Mentioned in</SectionLabel>
          {r.backlinks.map((p) => page(p))}
        </div>
      )}
      {(r.links_docs.length > 0 || r.links_pages.length > 0) && (
        <div>
          <SectionLabel>Links on this page</SectionLabel>
          {r.links_docs.map((d) => (
            <DocHover key={d.id} id={d.id} doc={d} side="left">
              <div>
                <Row icon={docIcon(d.doc_type)} title={d.title} onClick={() => openDoc(d.id)} />
              </div>
            </DocHover>
          ))}
          {r.links_pages.map((p) => page(p))}
        </div>
      )}
      {r.docs.length > 0 && (
        <div>
          <SectionLabel>Related documents</SectionLabel>
          {r.docs.map(([d, why]) => (
            <DocHover key={d.id} id={d.id} doc={d} side="left">
              <div>
                <Row icon={docIcon(d.doc_type)} title={d.title} why={why} onClick={() => openDoc(d.id)} />
              </div>
            </DocHover>
          ))}
        </div>
      )}
      {r.pages.length > 0 && (
        <div>
          <SectionLabel>Related pages</SectionLabel>
          {r.pages.map(([p, why]) => page(p, why))}
        </div>
      )}
    </div>
  );
}

/** Earlier files of a document (kept when it is edited), with restore and download. */
export function VersionList({ id, onCount }: { id: string; onCount?(n: number): void }) {
  const { version, refresh } = useApp();
  const toast = useToast();
  const [rows, setRows] = useState<Version[]>([]);
  // Restoring swaps the current file for this version: ask first, inline, like other destructive actions.
  const [confirm, setConfirm] = useState<number | 'all' | null>(null);
  useEffect(() => setConfirm(null), [id]);
  useEffect(() => {
    void api.versions(id).then((v) => {
      setRows(v);
      onCount?.(v.length);
    });
  }, [id, version, onCount]);
  if (!rows.length) return <Empty icon={History} title="No earlier versions">When you edit this file, the old one is kept here.</Empty>;
  return (
    <div className="px-4 py-3">
      {rows.map((v) => (
        <div key={v.id} className="flex h-9 items-center gap-2 border-b border-border/70 text-[13px] last:border-0">
          <History className="size-4 text-faint" />
          <span className="min-w-0 flex-1 truncate">{v.note || 'Earlier version'}</span>
          <span className="text-[12px] text-faint">{bytes(v.size)} · {relative(v.created_at)}</span>
          <a href={versionUrl(id, v.id)} download className={cn('rounded px-1.5 text-[12px] text-muted-foreground hover:bg-hover')}>
            Open
          </a>
          {confirm === v.id ? (
            <>
              <span className="text-[12px] text-muted-foreground">Replace the current file?</span>
              <Button
                size="sm"
                variant="primary"
                onClick={async () => {
                  setConfirm(null);
                  try {
                    await api.apply({ op: 'restore_version', doc_id: id, version: v.id });
                    toast('Restored. The file you had is now a version.');
                    refresh();
                  } catch (e) {
                    toast(message(e), 'error');
                  }
                }}
              >
                Restore
              </Button>
              <Button size="sm" variant="ghost" onClick={() => setConfirm(null)}>
                Cancel
              </Button>
            </>
          ) : (
            <Button size="sm" onClick={() => setConfirm(v.id)}>
              <RotateCcw className="size-3.5" /> Restore
            </Button>
          )}
        </div>
      ))}
      {/* After a redaction the versions still hold the unredacted file: this removes them for good. */}
      {confirm === 'all' ? (
        <div className="mt-2 flex flex-wrap items-center gap-2 rounded-md bg-red-soft px-3 py-2 text-[12.5px]">
          <span className="min-w-0 flex-1">Delete every earlier version? They cannot be restored.</span>
          <Button
            variant="danger"
            size="sm"
            onClick={async () => {
              setConfirm(null);
              try {
                await api.apply({ op: 'delete_versions', doc_id: id });
                toast('Older versions deleted.');
                refresh();
              } catch (e) {
                toast(message(e), 'error');
              }
            }}
          >
            Delete
          </Button>
          <Button variant="ghost" size="sm" onClick={() => setConfirm(null)}>
            Keep
          </Button>
        </div>
      ) : (
        <Button variant="danger" size="sm" className="mt-2" onClick={() => setConfirm('all')}>
          <Trash2 className="size-3.5" /> Delete older versions
        </Button>
      )}
    </div>
  );
}
