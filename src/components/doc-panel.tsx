import { save } from '@tauri-apps/plugin-dialog';
import {
  Building2, CalendarCheck, CalendarClock, Download, FilePen, FileText, NotebookPen, FolderOpen, History, Link2, Network, Globe, Hash, LoaderCircle, Plus, ScanText, Sparkles, Star, Tag, Trash2, UserRound, X,
} from 'lucide-react';
import { useContext, useEffect, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { api, fileUrl, type DocDetail, type DocPatch } from '@/lib/api';
import { GROUP_TONE, STATUS, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { bytes, cn, daysUntil, message, relative, untilText } from '@/lib/utils';
import { invoke } from '@tauri-apps/api/core';
import { PeekHeaderSlot } from './data-table';
import { DocPreview } from './doc-preview';
import { PdfPasswordButton } from './pdf-password';
import { RelatedList, VersionList } from './related-list';
import { TagInput } from './tag-input';
import { copyLink } from '@/lib/clipboard';
import { canEditAsPdf } from '@/pages/pdf-editor';
import { openDocxAsPage } from './docx-preview';
import { Button, Pill, Prop, Textarea, Tip, toneText } from './ui';

/** A value that edits in place, like a Notion property. Commits on Enter or blur; a refused value goes back to the saved one. */
function Editable({ value, placeholder, onSave, type = 'text', mono, list }: { value: string | null; placeholder: string; onSave(v: string): Promise<boolean>; type?: 'text' | 'date'; mono?: boolean; list?: string }) {
  const [v, setV] = useState(value ?? '');
  useEffect(() => setV(value ?? ''), [value]);
  const commit = () => {
    if ((value ?? '') !== v) void onSave(v).then((ok) => ok || setV(value ?? ''));
  };
  return (
    <input
      type={type}
      value={v}
      list={list}
      placeholder={placeholder}
      onChange={(e) => setV(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
        if (e.key === 'Escape') {
          setV(value ?? '');
          (e.target as HTMLInputElement).blur();
        }
      }}
      className={cn('h-7 w-full min-w-0 rounded-md bg-transparent px-1.5 text-[13px] outline-none placeholder:text-faint hover:bg-hover focus:bg-hover', mono && 'font-mono text-[12.5px]')}
    />
  );
}

function ExpiryBadge({ doc }: { doc: DocDetail }) {
  const s = STATUS[doc.status];
  const d = daysUntil(doc.expiry_date);
  return (
    <Pill tone={s.tone} icon={s.icon}>
      {s.label}
      {d !== null && <span className="font-normal opacity-80">· {untilText(d)}</span>}
    </Pill>
  );
}

export function useDoc(id: string | undefined) {
  const { version } = useApp();
  const [doc, setDoc] = useState<DocDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!id) return;
    let live = true;
    api.doc(id).then(
      (d) => live && (setDoc(d), setError(null)),
      (e) => live && setError(message(e)),
    );
    return () => {
      live = false;
    };
  }, [id, version]);
  return { doc: doc?.id === id ? doc : null, error, setDoc };
}

export function DocPanel({ id, onDeleted }: { id: string; onDeleted?(): void }) {
  const { meta, type, refresh, go } = useApp();
  const toast = useToast();
  const { doc, error, setDoc } = useDoc(id);
  const [tab, setTab] = useState<'preview' | 'text' | 'related' | 'versions'>('preview');
  // In a side preview the actions go into its header (right side); elsewhere they stay above the title.
  const headerSlot = useContext(PeekHeaderSlot);
  const [relatedCount, setRelatedCount] = useState(0);
  const [versionCount, setVersionCount] = useState(0);
  const [newField, setNewField] = useState<{ k: string; v: string } | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  useEffect(() => setConfirmDelete(false), [id]);
  // A protected PDF has no text until its password is given: ask whether it needs one.
  const [locked, setLocked] = useState(false);
  const maybeLocked = !!doc && doc.ext === 'pdf' && !doc.text.trim();
  useEffect(() => {
    setLocked(false);
    if (!maybeLocked) return;
    let live = true;
    void invoke<boolean>('doc_needs_password', { id }).then((v) => live && setLocked(v), () => {});
    return () => {
      live = false;
    };
  }, [id, maybeLocked]);

  if (error) return <div className="p-6 text-[13px] text-red">{error}</div>;
  if (!doc) {
    return (
      <div className="flex items-center justify-center gap-2 py-16 text-[13px] text-muted-foreground">
        <LoaderCircle className="size-4 animate-spin" /> Decrypting…
      </div>
    );
  }

  const patch = async (p: DocPatch) => {
    try {
      await api.apply({ op: 'update_doc', id: doc.id, patch: p });
      setDoc(await api.doc(doc.id));
      refresh();
      return true;
    } catch (e) {
      toast(message(e), 'error');
      return false;
    }
  };
  const setTags = async (tags: string[]) => {
    setDoc({ ...doc, tags });
    try {
      await api.apply({ op: 'set_tags', id: doc.id, tags });
      refresh();
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  const t = type(doc.doc_type);
  const Icon = iconByName(t?.icon);
  const tone = GROUP_TONE[t?.group ?? 'Other'] ?? 'gray';
  const groups = [...new Set(meta.doc_types.map((x) => x.group))];

  return (
    <div className="pb-10">
      <div className="px-6 pt-5">
        <div className="flex flex-wrap items-start gap-x-3">
          <div className={cn('mt-1 flex size-9 shrink-0 items-center justify-center rounded-lg bg-gray-soft', toneText[tone])}>
            <Icon className="size-5" />
          </div>
          <div className="min-w-0 flex-1">
            <textarea
              key={doc.id + doc.title}
              defaultValue={doc.title}
              rows={1}
              onBlur={(e) => e.target.value.trim() && e.target.value !== doc.title && void patch({ title: e.target.value.trim() })}
              onKeyDown={(e) => e.key === 'Enter' && (e.preventDefault(), (e.target as HTMLTextAreaElement).blur())}
              className="w-full resize-none overflow-hidden bg-transparent font-heading text-[16px] font-bold leading-snug outline-none [field-sizing:content]"
              aria-label="Title"
            />
            <div className="mt-1 flex flex-wrap items-center gap-1.5">
              <ExpiryBadge doc={doc} />
              {doc.ai_state === 'pending' && <Pill tone="purple" icon={Sparkles}>AI pending</Pill>}
              {doc.ai_state === 'done' && doc.ai_confidence !== null && (
                <Tip label="How sure the local AI was about the type and dates. Check the values before you rely on them.">
                  <span><Pill tone={doc.ai_confidence >= 0.8 ? 'gray' : 'amber'} icon={Sparkles}>AI {Math.round(doc.ai_confidence * 100)}%</Pill></span>
                </Tip>
              )}
            </div>
          </div>
          {/* Actions go into the side preview's header; without one they sit on their own row above the title. */}
          {(() => {
            const actions = (
          <>
            <Tip label={doc.starred ? 'Unstar' : 'Star'}>
              <Button variant="ghost" size="icon" aria-label="Star" onClick={() => void patch({ starred: !doc.starred })}>
                <Star className={cn(doc.starred && 'fill-amber text-amber')} />
              </Button>
            </Tip>
            {doc.ext === 'docx' && (
              <Tip label="Open as page: edit the text, then export to Word again">
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label="Open as page"
                  onClick={async () => {
                    try {
                      const pageId = await openDocxAsPage(doc.id, doc.title, doc.tags);
                      refresh();
                      go({ name: 'page', id: pageId });
                    } catch (e) {
                      toast(message(e), 'error');
                    }
                  }}
                >
                  <NotebookPen />
                </Button>
              </Tip>
            )}
            {canEditAsPdf(doc.ext) && (
              <Tip label={doc.ext === 'pdf' ? 'Edit PDF: pages, notes, signature, redaction, forms' : 'Edit as PDF: notes, signature, redaction'}>
                <Button variant="ghost" size="icon" aria-label="Edit PDF" onClick={() => go({ name: 'pdf', id: doc.id })}>
                  <FilePen />
                </Button>
              </Tip>
            )}
            <Tip label="Copy link (paste it into a page)">
              <Button
                variant="ghost"
                size="icon"
                aria-label="Copy link"
                onClick={async () => {
                  await copyLink('file', doc);
                  toast('Link copied. Paste it into a page.');
                }}
              >
                <Link2 />
              </Button>
            </Tip>
            <Tip label="Read it again with the local AI">
              <Button
                variant="ghost"
                size="icon"
                aria-label="Re-run AI"
                onClick={async () => {
                  await api.reanalyze(doc.id);
                  toast('Queued for the AI. Values you typed stay.');
                }}
              >
                <Sparkles />
              </Button>
            </Tip>
            <Tip label="Save a decrypted copy…">
              <Button
                variant="ghost"
                size="icon"
                aria-label="Save a copy"
                onClick={async () => {
                  const path = await save({ defaultPath: doc.file_name, title: 'Save a decrypted copy' });
                  if (!path) return;
                  try {
                    await api.saveOriginal(doc.id, path);
                    toast(`Saved to ${path}`);
                  } catch (e) {
                    toast(message(e), 'error');
                  }
                }}
              >
                <Download />
              </Button>
            </Tip>
            <Tip label="Delete from the vault…">
              <Button variant="ghost" size="icon" aria-label="Delete" className={cn('hover:text-red', confirmDelete && 'text-red')} onClick={() => setConfirmDelete(true)}>
                <Trash2 />
              </Button>
            </Tip>
          </>
            );
            return headerSlot ? createPortal(actions, headerSlot) : <div className="order-first -mt-2 mb-1 flex w-full items-center justify-end gap-0.5">{actions}</div>;
          })()}
        </div>

        {confirmDelete && (
          <div className="mt-3 flex flex-wrap items-center gap-2 rounded-md bg-red-soft px-3 py-2 text-[12.5px]">
            <span className="min-w-0 flex-1">Delete from the vault? Your original file is not touched.</span>
            <Button
              variant="danger"
              size="sm"
              onClick={async () => {
                await api.apply({ op: 'delete_doc', id: doc.id });
                refresh();
                toast('Deleted. Your original file was not touched.');
                onDeleted ? onDeleted() : go({ name: 'home' });
              }}
            >
              Delete
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setConfirmDelete(false)}>
              Keep
            </Button>
          </div>
        )}

        {locked && (
          <div className="mt-3 flex flex-wrap items-center gap-2 rounded-md bg-amber-soft px-3 py-2 text-[12.5px]">
            <span className="min-w-0 flex-1">This PDF is protected with a password, so its text was not read.</span>
            <PdfPasswordButton
              kind="doc"
              id={doc.id}
              onDone={() => {
                setLocked(false);
                refresh();
              }}
            />
          </div>
        )}

        <div className="mt-4 space-y-px">
          <Prop icon={Icon} label="Type">
            <select
              value={doc.doc_type}
              onChange={(e) => void patch({ doc_type: e.target.value })}
              className="h-7 w-full rounded-md bg-transparent px-1 text-[13px] outline-none hover:bg-hover focus:bg-hover"
            >
              {groups.map((g) => (
                <optgroup key={g} label={g}>
                  {meta.doc_types.filter((x) => x.group === g).map((x) => (
                    <option key={x.id} value={x.id}>{x.label}</option>
                  ))}
                </optgroup>
              ))}
            </select>
          </Prop>
          <Prop icon={Globe} label="Country">
            <datalist id="countries">
              {meta.countries.map((c) => (
                <option key={c.code} value={c.code}>{c.name}</option>
              ))}
            </datalist>
            <Editable value={doc.country} placeholder="Issuing country" list="countries" mono onSave={(v) => patch({ country: v })} />
          </Prop>
          <Prop icon={UserRound} label="Holder">
            <Editable value={doc.holder} placeholder="Person or business" onSave={(v) => patch({ holder: v })} />
          </Prop>
          <Prop icon={Hash} label="Number">
            <Editable value={doc.doc_number} placeholder="ID, licence or policy number" mono onSave={(v) => patch({ doc_number: v })} />
          </Prop>
          <Prop icon={Building2} label="Issuer">
            <Editable value={doc.issuer} placeholder="Who issued it" onSave={(v) => patch({ issuer: v })} />
          </Prop>
          <Prop icon={CalendarCheck} label="Issued">
            <Editable type="date" value={doc.issue_date} placeholder="" onSave={(v) => patch({ issue_date: v })} />
          </Prop>
          <Prop icon={CalendarClock} label="Expires">
            <Editable type="date" value={doc.expiry_date} placeholder="" onSave={(v) => patch({ expiry_date: v })} />
          </Prop>
          <Prop icon={Tag} label="Tags">
            <TagInput value={doc.tags} onChange={(t) => void setTags(t)} />
          </Prop>
          {Object.entries(doc.fields).map(([k, v]) => (
            <Prop key={k} icon={ScanText} label={k}>
              {/* One row: the value takes the width, the remove button stays beside it. */}
              <div className="flex min-w-0 flex-1 items-center">
                <Editable value={v} placeholder="" onSave={(nv) => patch({ fields: { ...doc.fields, [k]: nv } })} />
                <button
                  aria-label={`Remove ${k}`}
                  onClick={() => {
                    const f = { ...doc.fields };
                    delete f[k];
                    void patch({ fields: f });
                  }}
                  className="rounded p-1 text-faint opacity-0 hover:bg-hover hover:text-foreground [div:hover>&]:opacity-100"
                >
                  <X className="size-3" />
                </button>
              </div>
            </Prop>
          ))}
          {newField ? (
            <div className="flex items-center gap-2 py-1">
              <input autoFocus value={newField.k} onChange={(e) => setNewField({ ...newField, k: e.target.value })} placeholder="Name" className="h-7 w-32 rounded-md bg-hover px-2 text-[13px] outline-none" />
              <input
                value={newField.v}
                onChange={(e) => setNewField({ ...newField, v: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && newField.k.trim()) {
                    void patch({ fields: { ...doc.fields, [newField.k.trim()]: newField.v } });
                    setNewField(null);
                  }
                  if (e.key === 'Escape') {
                    e.stopPropagation();
                    setNewField(null);
                  }
                }}
                placeholder="Value, then Enter"
                className="h-7 flex-1 rounded-md bg-hover px-2 text-[13px] outline-none"
              />
            </div>
          ) : (
            <button onClick={() => setNewField({ k: '', v: '' })} className="flex h-7 items-center gap-1.5 rounded-md px-1 text-[12.5px] text-faint hover:bg-hover hover:text-muted-foreground">
              <Plus className="size-3.5" /> Add a property
            </button>
          )}
        </div>

        {doc.summary && <p className="mt-3 rounded-md bg-muted px-3 py-2 text-[13px] leading-relaxed text-muted-foreground">{doc.summary}</p>}

        <Textarea
          key={doc.id + 'notes'}
          defaultValue={doc.notes}
          placeholder="Notes (where the paper original is, who has a copy…)"
          onBlur={(e) => e.target.value !== doc.notes && void patch({ notes: e.target.value })}
          className="mt-3 border-transparent bg-transparent shadow-none hover:bg-hover focus-visible:bg-card"
        />

        <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-[11.5px] text-faint">
          <span>{doc.file_name}</span>
          <span>{bytes(doc.size)}</span>
          {doc.pages > 1 && <span>{doc.pages} pages</span>}
          <span>Added {relative(doc.added_at)}</span>
          {doc.source_path && (
            <Tip label={doc.source_path}>
              <span className="flex items-center gap-1">
                <FolderOpen className="size-3" /> from your files
              </span>
            </Tip>
          )}
        </div>
      </div>

      <div className="mt-4 flex items-center gap-1 border-b border-border px-6">
        <TabButton active={tab === 'preview'} onClick={() => setTab('preview')}>
          Preview
        </TabButton>
        <TabButton active={tab === 'text'} onClick={() => setTab('text')}>
          <FileText className="size-3.5" /> Text
        </TabButton>
        <TabButton active={tab === 'related'} onClick={() => setTab('related')}>
          <Network className="size-3.5" /> Related
          {relatedCount > 0 && <span className="text-[11.5px] tabular-nums text-faint">{relatedCount}</span>}
        </TabButton>
        {versionCount > 0 && (
          <TabButton active={tab === 'versions'} onClick={() => setTab('versions')}>
            <History className="size-3.5" /> Versions <span className="text-[11.5px] tabular-nums text-faint">{versionCount}</span>
          </TabButton>
        )}
      </div>
      {/* Kept mounted (hidden) so the tab counts load without opening the tabs. */}
      <div className={cn(tab !== 'related' && 'hidden')}>
        <RelatedList kind="file" id={doc.id} onCount={setRelatedCount} />
      </div>
      <div className={cn(tab !== 'versions' && 'hidden')}>
        <VersionList id={doc.id} onCount={setVersionCount} />
      </div>
      {tab === 'related' || tab === 'versions' ? null : tab === 'preview' ? (
        <DocPreview id={doc.id} ext={doc.ext} text={doc.text} src={fileUrl(doc.id, 'file')} viewSrc={fileUrl(doc.id, 'view')} />
      ) : (
        <pre className="whitespace-pre-wrap px-6 py-4 font-sans text-[12.5px] leading-relaxed text-muted-foreground">{doc.text.trim() || 'No text was read from this file.'}</pre>
      )}
    </div>
  );
}

function TabButton({ active, onClick, children }: { active: boolean; onClick(): void; children: ReactNode }) {
  return (
    <button
      onClick={onClick}
      className={cn('-mb-px flex h-8 items-center gap-1.5 border-b-2 px-2 text-[13px]', active ? 'border-signal font-medium text-foreground' : 'border-transparent text-muted-foreground hover:text-foreground')}
    >
      {children}
    </button>
  );
}

