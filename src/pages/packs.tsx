import { save } from '@tauri-apps/plugin-dialog';
import { CalendarClock, ChevronsUpDown, CircleCheck, CircleDashed, CircleX, Copy, FileArchive, FileText, Package, Pencil, Plus, Trash2, TriangleAlert, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { DocHover } from '@/components/hover-preview';
import { Button, Dialog, Empty, Field, Input, Pill, Select, Switch, Tip, toneText } from '@/components/ui';
import { api, type ItemCheck, type Pack, type PackCheck, type PackItem } from '@/lib/api';
import { GROUP_TONE, iconByName, type Tone } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, message, plural } from '@/lib/utils';

const ITEM_STATE: Record<ItemCheck['state'], { label: string; tone: Tone; icon: typeof CircleCheck }> = {
  ok: { label: 'Ready', tone: 'green', icon: CircleCheck },
  missing: { label: 'Missing', tone: 'gray', icon: CircleDashed },
  expired: { label: 'Expired', tone: 'red', icon: CircleX },
  too_old: { label: 'Too old', tone: 'amber', icon: CalendarClock },
  expires_soon: { label: 'Expires too soon', tone: 'amber', icon: TriangleAlert },
  needs_date: { label: 'Needs a date', tone: 'amber', icon: CalendarClock },
};

const PROVES = ['identity', 'address', 'income', 'status', 'education', 'ownership', 'nationality'];

export function PacksPage({ initial }: { initial?: string }) {
  const { version, go } = useApp();
  const toast = useToast();
  const [packs, setPacks] = useState<Pack[]>([]);
  const [id, setId] = useState<string | undefined>(initial);
  const [check, setCheck] = useState<PackCheck | null>(null);
  const [editing, setEditing] = useState<Pack | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void api.packs().then((p) => {
      setPacks(p);
      setId((cur) => cur ?? p[0]?.id);
    });
  }, [version]);
  useEffect(() => {
    if (initial) setId(initial);
  }, [initial]);
  useEffect(() => {
    if (!id) return;
    let live = true;
    api.packCheck(id).then((c) => live && setCheck(c), () => live && setCheck(null));
    return () => {
      live = false;
    };
  }, [id, version]);

  const exportPack = async (format: 'pdf' | 'zip') => {
    if (!check) return;
    const path = await save({ defaultPath: `${check.pack.name}.${format}`, title: 'Export the pack (decrypted)', filters: [{ name: format.toUpperCase(), extensions: [format] }] });
    if (!path) return;
    setBusy(true);
    try {
      const r = await api.packExport(check.pack.id, path, format);
      toast(`Exported ${plural(r.files, 'document')}${r.pages ? ` (${r.pages} pages)` : ''} in ${(r.millis / 1000).toFixed(1)} s to ${r.path}${r.skipped.length ? `\nSkipped: ${r.skipped.join('; ')}` : ''}`);
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };

  const pick = async (item: string, doc: string | null) => {
    if (!check) return;
    await api.apply({ op: 'pick_for_pack', pack_id: check.pack.id, item, doc_id: doc });
    setCheck(await api.packCheck(check.pack.id));
  };

  return (
    <div className="flex h-full min-w-0">
      <aside className="flex w-64 shrink-0 flex-col border-r border-border">
        <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border px-4">
          <h1 className="flex-1 font-heading text-[14px] font-bold">Packs</h1>
          <Tip label="New pack">
            <Button variant="ghost" size="icon" aria-label="New pack" onClick={() => setEditing({ id: '', name: '', description: '', items: [], builtin: false, updated_at: '' })}>
              <Plus />
            </Button>
          </Tip>
        </header>
        <div className="min-h-0 flex-1 space-y-px overflow-y-auto p-2">
          {packs.map((p) => (
            <button key={p.id} onClick={() => setId(p.id)} className={cn('flex h-8 w-full items-center gap-2 rounded-md px-2 text-left text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground', id === p.id && 'bg-hover font-medium text-foreground')}>
              <Package className="size-4 shrink-0" />
              <span className="min-w-0 flex-1 truncate">{p.name}</span>
              <span className="text-[11.5px] text-faint">{p.items.length}</span>
            </button>
          ))}
        </div>
        <div className="border-t border-border p-3 text-[11.5px] leading-relaxed text-faint">A pack is a checklist for one form. Dossier picks the best document for each line: valid, and the newest.</div>
      </aside>
      <div className="min-w-0 flex-1 overflow-y-auto">
        {!check ? (
          <Empty icon={Package} title="Choose a pack" />
        ) : (
          <div className="mx-auto max-w-[860px] px-8 py-6">
            <div className="flex items-start gap-3">
              <div className="min-w-0 flex-1">
                <h2 className="font-heading text-[20px] font-bold">{check.pack.name}</h2>
                {check.pack.description && <p className="mt-1 text-[13px] text-muted-foreground">{check.pack.description}</p>}
              </div>
              <Button size="md" onClick={() => setEditing(structuredClone(check.pack))}>
                <Pencil /> Edit
              </Button>
            </div>
            <div className="mt-4 flex items-center gap-3 rounded-lg border border-border bg-card p-3">
              {check.ready ? <CircleCheck className="size-5 text-green" /> : <TriangleAlert className="size-5 text-amber" />}
              <div className="flex-1">
                <div className="text-[13px] font-medium">{check.ready ? 'Ready to send' : `${check.need - check.have} required ${check.need - check.have === 1 ? 'item needs' : 'items need'} attention`}</div>
                <div className="mt-1 flex gap-0.5">
                  {check.items.filter((i) => !i.item.optional).map((i) => (
                    <span key={i.item.id} className={cn('h-1.5 w-6 rounded-full', i.state === 'ok' ? 'bg-green' : i.state === 'missing' ? 'bg-gray-soft' : 'bg-amber')} />
                  ))}
                </div>
              </div>
              <Button size="md" disabled={busy || check.items.every((i) => !i.chosen)} onClick={() => void exportPack('pdf')}>
                <FileText /> One PDF
              </Button>
              <Button size="md" disabled={busy || check.items.every((i) => !i.chosen)} onClick={() => void exportPack('zip')}>
                <FileArchive /> Zip
              </Button>
            </div>

            <div className="mt-4 overflow-hidden rounded-lg border border-border">
              {check.items.map((i) => (
                <ItemRow key={i.item.id} check={i} onPick={(doc) => void pick(i.item.id, doc)} onOpen={(doc) => go({ name: 'docs', filter: {}, title: 'All documents', peek: doc })} />
              ))}
              {check.items.length === 0 && <div className="p-6 text-center text-[13px] text-muted-foreground">This pack has no items. Edit it to add some.</div>}
            </div>
            <p className="mt-3 text-[12px] text-faint">Exports are decrypted copies at a place you choose. Delete them after you send them.</p>
          </div>
        )}
      </div>
      {editing && (
        <PackEditor
          pack={editing}
          onClose={() => setEditing(null)}
          onSaved={(newId) => {
            setEditing(null);
            setId(newId);
          }}
          onDeleted={() => {
            setEditing(null);
            setId(undefined);
            setCheck(null);
          }}
        />
      )}
    </div>
  );
}

function ItemRow({ check: i, onPick, onOpen }: { check: ItemCheck; onPick(doc: string | null): void; onOpen(doc: string): void }) {
  const { type } = useApp();
  const s = ITEM_STATE[i.state];
  const what = i.item.types.length ? i.item.types.map((t) => type(t)?.label ?? t).join(', ') : i.item.proves ? `anything that proves ${i.item.proves}` : 'any document';
  const rules = [i.item.min_valid_days ? `valid ${i.item.min_valid_days}+ more days` : null, i.item.max_age_days ? `issued within ${i.item.max_age_days} days` : null].filter(Boolean).join(' · ');
  const d = i.chosen;
  const t = d ? type(d.doc_type) : undefined;
  const Icon = iconByName(t?.icon);
  return (
    <div className="flex items-start gap-3 border-b border-border/70 px-4 py-3 last:border-0">
      <s.icon className={cn('mt-0.5 size-4 shrink-0', i.item.optional && i.state === 'missing' ? 'text-faint' : toneText[s.tone])} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-[13px] font-medium">
          {i.item.label}
          {i.item.optional && <Pill>Optional</Pill>}
          {i.state !== 'ok' && !(i.item.optional && i.state === 'missing') && <Pill tone={s.tone}>{s.label}</Pill>}
        </div>
        <div className="mt-0.5 text-[12px] text-faint">
          {what}
          {rules && ` · ${rules}`}
        </div>
        {i.item.note && <div className="mt-0.5 text-[12px] text-muted-foreground">{i.item.note}</div>}
        {i.problem && <div className={cn('mt-1 text-[12px]', toneText[s.tone])}>{i.problem}</div>}
      </div>
      <div className="w-[42%] max-w-[300px] shrink-0">
        {d ? (
          <div className="flex items-center gap-2 rounded-md border border-border bg-card px-2 py-1.5">
            <Icon className={cn('size-4 shrink-0', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} />
            <DocHover id={d.id} doc={d} side="left">
            <button onClick={() => onOpen(d.id)} className="min-w-0 flex-1 text-left">
              <div className="truncate text-[12.5px] font-medium hover:underline">{d.title}</div>
              <div className="truncate text-[11.5px] text-faint">{d.expiry_date ? `expires ${day(d.expiry_date)}` : d.issue_date ? `issued ${day(d.issue_date)}` : t?.label}</div>
            </button>
            </DocHover>
            {i.options.length > 1 && (
              <span className="relative flex size-6 shrink-0 items-center justify-center rounded text-faint hover:bg-hover hover:text-foreground" title="Choose another document">
                <ChevronsUpDown className="size-3.5" />
                <select value={d.id} onChange={(e) => onPick(e.target.value)} className="absolute inset-0 cursor-pointer opacity-0" aria-label="Choose another document">
                  {i.options.map((o) => (
                    <option key={o.id} value={o.id}>
                      {o.title}
                    </option>
                  ))}
                </select>
              </span>
            )}
            {i.picked_by_user && (
              <Tip label="Let Dossier choose again">
                <button aria-label="Reset choice" onClick={() => onPick(null)} className="rounded p-0.5 text-faint hover:bg-hover">
                  <X className="size-3.5" />
                </button>
              </Tip>
            )}
          </div>
        ) : (
          <div className="rounded-md border border-dashed border-border px-2 py-2 text-[12px] text-faint">No matching document in the vault</div>
        )}
      </div>
    </div>
  );
}

function PackEditor({ pack, onClose, onSaved, onDeleted }: { pack: Pack; onClose(): void; onSaved(id: string): void; onDeleted(): void }) {
  const { meta, refresh } = useApp();
  const toast = useToast();
  const [p, setP] = useState<Pack>(pack);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const set = (i: number, patch: Partial<PackItem>) => setP({ ...p, items: p.items.map((it, j) => (j === i ? { ...it, ...patch } : it)) });
  const groups = [...new Set(meta.doc_types.map((t) => t.group))];
  const save_ = async (pack: Pack = p) => {
    try {
      const out = await api.apply({ op: 'save_pack', pack });
      refresh();
      onSaved(String(out.id));
    } catch (e) {
      toast(message(e), 'error');
    }
  };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()} title={pack.id ? `Edit ${pack.name}` : 'New pack'} width={720}>
      <div className="space-y-3">
        <div className="grid grid-cols-[1fr_2fr] gap-3">
          <Field label="Name">
            <Input value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} placeholder="Schengen visa" autoFocus />
          </Field>
          <Field label="Description">
            <Input value={p.description} onChange={(e) => setP({ ...p, description: e.target.value })} placeholder="What the form is for" />
          </Field>
        </div>
        <div className="space-y-2">
          {p.items.map((it, i) => (
            <div key={i} className="rounded-lg border border-border p-3">
              <div className="flex items-center gap-2">
                <Input value={it.label} onChange={(e) => set(i, { label: e.target.value })} placeholder="What the form asks for" className="flex-1 font-medium" />
                <label className="flex items-center gap-1.5 text-[12px] text-muted-foreground">
                  <Switch checked={it.optional} onChange={(v) => set(i, { optional: v })} label="Optional" /> Optional
                </label>
                <Button variant="ghost" size="icon-sm" aria-label="Remove item" onClick={() => setP({ ...p, items: p.items.filter((_, j) => j !== i) })}>
                  <Trash2 />
                </Button>
              </div>
              <div className="mt-2 grid grid-cols-4 gap-2">
                <Field label="Accepted types">
                  <select
                    multiple
                    value={it.types}
                    onChange={(e) => set(i, { types: [...e.target.selectedOptions].map((o) => o.value) })}
                    className="h-24 w-full rounded-md border border-input bg-card text-[12px]"
                  >
                    {groups.map((g) => (
                      <optgroup key={g} label={g}>
                        {meta.doc_types.filter((t) => t.group === g).map((t) => (
                          <option key={t.id} value={t.id}>{t.label}</option>
                        ))}
                      </optgroup>
                    ))}
                  </select>
                </Field>
                <Field label="Or anything that proves" hint="Used when no type is chosen">
                  <Select value={it.proves ?? ''} onChange={(e) => set(i, { proves: e.target.value || null })}>
                    <option value="">—</option>
                    {PROVES.map((x) => (
                      <option key={x} value={x}>{x}</option>
                    ))}
                  </Select>
                </Field>
                <Field label="Must stay valid (days)" hint="0 = not expired">
                  <Input type="number" min={0} value={it.min_valid_days ?? ''} onChange={(e) => set(i, { min_valid_days: e.target.value === '' ? null : Number(e.target.value) })} />
                </Field>
                <Field label="Issued within (days)">
                  <Input type="number" min={1} value={it.max_age_days ?? ''} onChange={(e) => set(i, { max_age_days: e.target.value === '' ? null : Number(e.target.value) })} />
                </Field>
              </div>
            </div>
          ))}
          <Button
            onClick={() =>
              setP({ ...p, items: [...p.items, { id: '', label: '', types: [], proves: null, tags_any: [], country: null, min_valid_days: null, max_age_days: null, optional: false, note: '' }] })
            }
          >
            <Plus /> Add item
          </Button>
        </div>
        <div className="flex items-center gap-2 border-t border-border pt-3">
          {pack.id && (
            <Button
              variant="danger"
              onClick={async () => {
                if (!confirmDelete) return setConfirmDelete(true);
                try {
                  await api.apply({ op: 'delete_pack', id: pack.id });
                  refresh();
                  onDeleted();
                } catch (e) {
                  toast(message(e), 'error');
                }
              }}
            >
              <Trash2 /> {confirmDelete ? 'Delete for good?' : 'Delete pack'}
            </Button>
          )}
          {pack.id && (
            <Button disabled={!p.name.trim() || p.items.some((it) => !it.label.trim())} onClick={() => void save_({ ...p, id: '', name: `${p.name.trim()} (copy)`, builtin: false })}>
              <Copy /> Save as a copy
            </Button>
          )}
          <div className="flex-1" />
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!p.name.trim() || p.items.some((it) => !it.label.trim())} onClick={() => void save_()}>
            Save
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
