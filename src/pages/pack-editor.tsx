import { ArrowLeft, ChevronsDownUp, ChevronsUpDown, CircleCheck, Copy, Info, LoaderCircle, Package, Plus, Save, Sparkles, StickyNote, Trash2, TriangleAlert, Undo2, UserRound } from 'lucide-react';
import { Popover } from 'radix-ui';
import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { DocHover } from '@/components/hover-preview';
import { ITEM_STATE, TEMPLATES, blankItem, newItemId } from '@/components/pack-bits';
import { ComboPicker, LookPicker } from '@/components/pack-fields';
import { ItemCard } from '@/components/pack-item-card';
import { Button, Empty, Pill, Prop, SectionLabel, Tip, toneText } from '@/components/ui';
import { api, type Pack, type PackCheck, type PackItem } from '@/lib/api';
import { useApp, useLeaveGuard } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, message, modKey, plural } from '@/lib/utils';

const NEW_PACK: Pack = { id: '', name: '', description: '', items: [], builtin: false, updated_at: '', holder: null, icon: 'package', tone: 'blue' };

/** Item ids must be set and unique: picks, React keys and the preview use them. */
function withIds(p: Pack): Pack {
  const items: PackItem[] = [];
  for (const it of p.items) items.push(!it.id || items.some((x) => x.id === it.id) ? { ...it, id: newItemId(items) } : it);
  return { ...p, items };
}

/** The full-height pack editor: the form on the left, a live check of the unsaved rules on the right. */
export function PackEditorPage({ id }: { id?: string }) {
  const { go, refresh, version } = useApp();
  const toast = useToast();
  const [p, setP] = useState<Pack | null>(null);
  const [orig, setOrig] = useState('');
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [holders, setHolders] = useState<string[]>([]);
  const [preview, setPreview] = useState<PackCheck | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [saving, setSaving] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [undo, setUndo] = useState<{ item: PackItem; index: number } | null>(null);
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const undoTimer = useRef<number | undefined>(undefined);

  // Load once: later document changes must not reset the form.
  useEffect(() => {
    let live = true;
    void (async () => {
      const found = id ? (await api.packs()).find((x) => x.id === id) : undefined;
      if (!live) return;
      if (id && !found) {
        toast('This pack no longer exists.', 'error');
        go({ name: 'packs' }, { force: true });
        return;
      }
      const start = withIds(found ? structuredClone(found) : NEW_PACK);
      setP(start);
      setOrig(JSON.stringify(start));
      // A new pack, or a short one, opens with its items open.
      setOpen(new Set(start.items.length <= 2 ? start.items.map((i) => i.id) : []));
    })();
    void api.packHolders().then(setHolders, () => {});
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

  // The live check: the same rules as the pack view, on the unsaved pack (debounced).
  const json = p ? JSON.stringify(p) : '';
  useEffect(() => {
    if (!p) return;
    let live = true;
    setPreviewing(true);
    const t = window.setTimeout(() => {
      api.packPreview(p).then(
        (c) => live && setPreview(c),
        () => live && setPreview(null),
      ).finally(() => live && setPreviewing(false));
    }, 250);
    return () => {
      live = false;
      window.clearTimeout(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [json, version]);

  const dirty = !!p && json !== orig;
  const invalid = !p || !p.name.trim() || p.items.some((it) => !it.label.trim());

  const saveAs = useCallback(
    async (pack: Pack): Promise<string | null> => {
      setSaving(true);
      try {
        const out = await api.apply({ op: 'save_pack', pack });
        refresh();
        return String(out.id);
      } catch (e) {
        toast(message(e), 'error');
        return null;
      } finally {
        setSaving(false);
      }
    },
    [refresh, toast],
  );

  const save = async (): Promise<boolean> => {
    if (!p) return false;
    if (invalid) {
      toast(!p.name.trim() ? 'The pack needs a name.' : 'Every item needs a name.', 'error');
      return false;
    }
    const newId = await saveAs(p);
    if (!newId) return false;
    setOrig(json);
    return true;
  };
  useLeaveGuard(() => dirty, save);

  const saveAndClose = async () => {
    if (!p) return;
    if (invalid) return void save();
    const newId = await saveAs(p);
    if (newId) go({ name: 'packs', id: newId }, { force: true });
  };

  // Ctrl+S saves and stays.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
        e.preventDefault();
        void save().then((ok) => ok && toast('Pack saved.'));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const checks = useMemo(() => new Map(preview?.items.map((c) => [c.item.id, c]) ?? []), [preview]);

  if (!p) {
    return (
      <div className="flex h-full items-center justify-center text-faint">
        <LoaderCircle className="size-5 animate-spin" />
      </div>
    );
  }

  const setPack = (patch: Partial<Pack>) => setP({ ...p, ...patch });
  const setItems = (items: PackItem[]) => setP({ ...p, items });
  const setItem = (i: number, patch: Partial<PackItem>) => setItems(p.items.map((it, j) => (j === i ? { ...it, ...patch } : it)));
  const toggle = (itemId: string, on?: boolean) =>
    setOpen((s) => {
      const n = new Set(s);
      if (on ?? !n.has(itemId)) n.add(itemId);
      else n.delete(itemId);
      return n;
    });
  const move = (from: number, to: number) => {
    if (from === to) return;
    const items = [...p.items];
    const [it] = items.splice(from, 1);
    items.splice(to, 0, it!);
    setItems(items);
    // Keep the keyboard focus on the moved card.
    requestAnimationFrame(() => listRef.current?.querySelector<HTMLElement>(`[data-item-index="${to}"] button`)?.focus());
  };
  const add = (patch: Partial<PackItem>) => {
    const it = blankItem({ ...patch, id: newItemId(p.items) });
    setItems([...p.items, it]);
    toggle(it.id, true);
    requestAnimationFrame(() => listRef.current?.lastElementChild?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }));
  };
  const duplicate = (i: number) => {
    const src = p.items[i]!;
    const copy = { ...structuredClone(src), id: newItemId(p.items), label: `${src.label} (copy)` };
    setItems([...p.items.slice(0, i + 1), copy, ...p.items.slice(i + 1)]);
    toggle(copy.id, true);
  };
  const remove = (i: number) => {
    setUndo({ item: p.items[i]!, index: i });
    setItems(p.items.filter((_, j) => j !== i));
    window.clearTimeout(undoTimer.current);
    undoTimer.current = window.setTimeout(() => setUndo(null), 8000);
  };
  const restore = () => {
    if (!undo) return;
    const items = [...p.items];
    items.splice(Math.min(undo.index, items.length), 0, undo.item.id && !items.some((x) => x.id === undo.item.id) ? undo.item : { ...undo.item, id: newItemId(items) });
    setItems(items);
    setUndo(null);
  };

  // Pointer drag on the grip: the drop line shows where the item lands.
  const startDrag = (from: number) => (e: ReactPointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const slot = (y: number) => {
      const cards = [...(listRef.current?.querySelectorAll<HTMLElement>('[data-item-index]') ?? [])];
      const i = cards.findIndex((c) => {
        const r = c.getBoundingClientRect();
        return y < r.top + r.height / 2;
      });
      return i < 0 ? cards.length : i;
    };
    setDrag({ from, to: from });
    const onMove = (ev: PointerEvent) => setDrag({ from, to: slot(ev.clientY) });
    const onUp = (ev: PointerEvent) => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      const to = slot(ev.clientY);
      setDrag(null);
      move(from, to > from ? to - 1 : to);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  };
  const dropAt = drag && drag.to !== drag.from && drag.to !== drag.from + 1 ? drag.to : null;

  const holderOptions = [...new Set([...(p.holder ? [p.holder] : []), ...holders])].map((h) => ({ id: h, label: h }));
  const title = p.id ? `Edit ${p.name.trim() || 'pack'}` : 'New pack';

  return (
    <div className="flex h-full min-w-0 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border px-3">
        <Tip label="Back to the pack">
          <Button variant="ghost" size="icon" aria-label="Back" onClick={() => go({ name: 'packs', id: p.id || undefined })}>
            <ArrowLeft />
          </Button>
        </Tip>
        <h1 className="min-w-0 flex-1 truncate font-heading text-[14px] font-bold">{title}</h1>
        {dirty && <span className="text-[12px] text-faint">Unsaved changes</span>}
        {p.id && (
          <Button
            variant="danger"
            onClick={async () => {
              if (!confirmDelete) return setConfirmDelete(true);
              try {
                await api.apply({ op: 'delete_pack', id: p.id });
                refresh();
                toast(`Deleted the pack ${p.name}.`);
                go({ name: 'packs' }, { force: true });
              } catch (e) {
                toast(message(e), 'error');
              }
            }}
            onBlur={() => setConfirmDelete(false)}
          >
            <Trash2 /> {confirmDelete ? 'Delete for good?' : 'Delete pack'}
          </Button>
        )}
        {p.id && (
          <Button
            disabled={invalid || saving}
            onClick={async () => {
              const newId = await saveAs({ ...p, id: '', name: `${p.name.trim()} (copy)`, builtin: false });
              if (newId) go({ name: 'packs', id: newId }, { force: true });
            }}
          >
            <Copy /> Save as a copy
          </Button>
        )}
        <Button onClick={() => go({ name: 'packs', id: p.id || undefined })}>Cancel</Button>
        <Tip label={`Save and close (${modKey}+S saves and stays)`}>
          <Button variant="primary" disabled={invalid || saving} onClick={() => void saveAndClose()}>
            {saving ? <LoaderCircle className="animate-spin" /> : <Save />} Save
          </Button>
        </Tip>
      </header>

      <div className="flex min-h-0 flex-1">
        <div className="min-w-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-[720px] px-6 pb-16 pt-6">
            <div className="flex items-start gap-3">
              <LookPicker pack={p} onChange={setPack} />
              <div className="min-w-0 flex-1">
                <input
                  value={p.name}
                  onChange={(e) => setPack({ name: e.target.value })}
                  placeholder="Pack name, e.g. Schengen visa"
                  aria-label="Pack name"
                  autoFocus={!p.id}
                  className="w-full bg-transparent font-heading text-[22px] font-bold leading-tight outline-none placeholder:text-faint"
                />
                <textarea
                  value={p.description}
                  onChange={(e) => setPack({ description: e.target.value })}
                  placeholder="What the form is for (optional)"
                  aria-label="Description"
                  rows={1}
                  className="mt-1 field-sizing-content w-full resize-none bg-transparent text-[13px] text-muted-foreground outline-none placeholder:text-faint"
                />
              </div>
            </div>

            <div className="mt-3 border-y border-border/70 py-1">
              <Prop icon={UserRound} label="For">
                <ComboPicker value={p.holder} options={holderOptions} onChange={(holder) => setPack({ holder })} placeholder="Anyone" empty="Anyone (every person's documents)" free />
                <span className="text-[11.5px] text-faint">{p.holder ? 'Only documents with this holder count.' : 'Documents of every person count.'}</span>
              </Prop>
              {p.builtin && (
                <Prop icon={Info} label="Built-in">
                  <span className="text-[12px] text-faint">Save changes this pack in place. Save as a copy keeps the original.</span>
                </Prop>
              )}
            </div>

            <div className="mt-5">
              <SectionLabel
                right={
                  p.items.length > 0 && (
                    <button onClick={() => setOpen(open.size ? new Set() : new Set(p.items.map((i) => i.id)))} className="flex items-center gap-1 hover:text-foreground">
                      {open.size ? <ChevronsDownUp className="size-3.5" /> : <ChevronsUpDown className="size-3.5" />}
                      {open.size ? 'Collapse all' : 'Expand all'}
                    </button>
                  )
                }
              >
                {plural(p.items.length, 'item')}
              </SectionLabel>
              <div ref={listRef} className="mt-1 space-y-2">
                {p.items.map((it, i) => (
                  <ItemCard
                    key={it.id}
                    item={it}
                    index={i}
                    total={p.items.length}
                    open={open.has(it.id)}
                    check={checks.get(it.id)}
                    dragging={drag?.from === i}
                    dropBefore={dropAt === i}
                    dropAfter={dropAt === p.items.length && i === p.items.length - 1}
                    onToggle={() => toggle(it.id)}
                    onChange={(patch) => setItem(i, patch)}
                    onMove={(to) => move(i, to)}
                    onDuplicate={() => duplicate(i)}
                    onDelete={() => remove(i)}
                    onDragStart={startDrag(i)}
                  />
                ))}
              </div>
              {p.items.length === 0 && <div className="rounded-lg border border-dashed border-border px-4 py-6 text-center text-[13px] text-faint">No items yet. Add what the form asks for, one item per document.</div>}
              <div className="mt-2 flex items-center gap-2">
                <AddItem onAdd={add} />
                {undo && (
                  <div role="status" className="flex items-center gap-2 rounded-md bg-hover px-2 py-1 text-[12.5px] animate-in fade-in">
                    Removed “{undo.item.label || 'Untitled item'}”.
                    <button onClick={restore} className="flex items-center gap-1 font-medium text-signal hover:underline">
                      <Undo2 className="size-3.5" /> Undo
                    </button>
                  </div>
                )}
              </div>
            </div>
          </div>
        </div>

        <PreviewPane check={preview} busy={previewing} onItem={(itemId) => {
          toggle(itemId, true);
          requestAnimationFrame(() => listRef.current?.querySelector(`[data-item-index="${p.items.findIndex((x) => x.id === itemId)}"]`)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }));
        }} />
      </div>
    </div>
  );
}

function AddItem({ onAdd }: { onAdd(patch: Partial<PackItem>): void }) {
  const [open, setOpen] = useState(false);
  const pick = (patch: Partial<PackItem>) => {
    onAdd(patch);
    setOpen(false);
  };
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <Button>
          <Plus /> Add item
        </Button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="start" sideOffset={4} className="z-50 w-[240px] rounded-lg border border-border bg-popover p-1 shadow-lg animate-in fade-in">
          <div className="px-2 pb-0.5 pt-1 text-[11px] font-medium text-faint">Start from</div>
          {TEMPLATES.map((t) => (
            <button key={t.name} onClick={() => pick(t.item)} className="flex h-8 w-full items-center gap-2 rounded-md px-2 text-left text-[13px] hover:bg-hover [&_svg]:size-4 [&_svg]:text-muted-foreground">
              <t.icon /> {t.name}
            </button>
          ))}
          <div className="my-1 h-px bg-border" />
          <button onClick={() => pick({})} className="flex h-8 w-full items-center gap-2 rounded-md px-2 text-left text-[13px] hover:bg-hover [&_svg]:size-4 [&_svg]:text-muted-foreground">
            <Sparkles /> Custom
          </button>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** The check of the unsaved pack: per item, the picked documents and the state. */
function PreviewPane({ check, busy, onItem }: { check: PackCheck | null; busy: boolean; onItem(id: string): void }) {
  return (
    <aside className="flex w-[360px] shrink-0 flex-col border-l border-border bg-sidebar/40" aria-label="Live check">
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border px-4">
        <span className="flex-1 text-[12px] font-medium text-muted-foreground">Live check</span>
        {busy && <LoaderCircle className="size-3.5 animate-spin text-faint" />}
      </div>
      {!check ? (
        <Empty icon={Package} title="Nothing to check yet" />
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto p-3">
          <div className="flex items-center gap-2 rounded-lg border border-border bg-card p-2.5">
            {check.ready ? <CircleCheck className="size-4 text-green" /> : <TriangleAlert className="size-4 text-amber" />}
            <div className="min-w-0 flex-1">
              <div className="text-[12.5px] font-medium">{check.items.length === 0 ? 'Add items to see the check' : check.ready ? 'Ready to send' : `${check.have} of ${check.need} required items ready`}</div>
              <div className="mt-1 flex flex-wrap gap-0.5">
                {check.items.filter((i) => !i.item.optional).map((i) => (
                  <span key={i.item.id} className={cn('h-1.5 w-5 rounded-full', i.state === 'ok' ? 'bg-green' : i.state === 'missing' ? 'bg-gray-soft' : 'bg-amber')} />
                ))}
              </div>
            </div>
          </div>
          <div className="mt-3 space-y-1">
            {check.items.map((i) => {
              const s = ITEM_STATE[i.state];
              return (
                <div key={i.item.id} className="rounded-md px-2 py-1.5 hover:bg-hover">
                  <button onClick={() => onItem(i.item.id)} className="flex w-full items-center gap-2 text-left">
                    <s.icon className={cn('size-3.5 shrink-0', i.item.optional && i.state === 'missing' ? 'text-faint' : toneText[s.tone])} />
                    <span className="min-w-0 flex-1 truncate text-[12.5px] font-medium">{i.item.label.trim() || 'Untitled item'}</span>
                    {i.item.optional && i.state === 'missing' ? <Pill>Optional</Pill> : <Pill tone={s.tone}>{i.item.count > 1 ? `${i.good}/${i.item.count}` : s.label}</Pill>}
                  </button>
                  <div className="ml-5.5 mt-0.5 space-y-0.5">
                    {i.chosen_all.map((d) => (
                      <DocHover key={d.id} id={d.id} doc={d} side="left">
                        <div className="truncate text-[11.5px] text-muted-foreground">{d.title}</div>
                      </DocHover>
                    ))}
                    {i.chosen_all.length === 0 && <div className="text-[11.5px] text-faint">No matching document</div>}
                    {i.problem && <div className={cn('text-[11.5px]', toneText[s.tone])}>{i.problem}</div>}
                    {i.item.note && (
                      <div className="flex items-start gap-1 text-[11.5px] text-faint">
                        <StickyNote className="mt-px size-3 shrink-0" /> {i.item.note}
                      </div>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
          <p className="mt-3 px-2 text-[11.5px] leading-relaxed text-faint">The check runs on your unsaved changes with the same rules as the pack view. Nothing is saved until you click Save.</p>
        </div>
      )}
    </aside>
  );
}
