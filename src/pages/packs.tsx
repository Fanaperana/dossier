import { save } from '@tauri-apps/plugin-dialog';
import { ChevronsUpDown, CircleCheck, PanelLeftClose, PanelLeftOpen, FileArchive, FileText, Package, Pencil, Plus, StickyNote, TriangleAlert, UserRound, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { PeekPanel, useListKeys, useWindowWidth } from '@/components/data-table';
import { DocPanel } from '@/components/doc-panel';
import { DocHover } from '@/components/hover-preview';
import { ITEM_STATE, PackIcon, itemSummary } from '@/components/pack-bits';
import { Button, Empty, Pill, Tip, toneText } from '@/components/ui';
import { api, type DocSummary, type ItemCheck, type Pack, type PackCheck } from '@/lib/api';
import { GROUP_TONE, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, day, message, plural } from '@/lib/utils';

export function PacksPage({ initial }: { initial?: string }) {
  const { version, go } = useApp();
  const toast = useToast();
  const [packs, setPacks] = useState<Pack[]>([]);
  const [id, setId] = useState<string | undefined>(initial);
  const [check, setCheck] = useState<PackCheck | null>(null);
  const [busy, setBusy] = useState(false);
  // The document shown in the side preview (the checklist stays on screen).
  const [peek, setPeek] = useState<string | undefined>();
  const [reload, setReload] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void api.packs().then((p) => {
      setPacks(p);
      setId((cur) => (cur && p.some((x) => x.id === cur) ? cur : p[0]?.id));
    });
  }, [version]);
  useEffect(() => {
    if (initial) setId(initial);
  }, [initial]);
  useEffect(() => setPeek(undefined), [id]);
  useEffect(() => {
    if (!id) return;
    let live = true;
    api.packCheck(id).then((c) => live && setCheck(c), () => live && setCheck(null));
    return () => {
      live = false;
    };
  }, [id, version, reload]);

  // J/K (and the arrows) walk the picked documents in checklist order.
  const ordered = useMemo(() => {
    const seen = new Set<string>();
    return (check?.items ?? []).flatMap((i) => i.chosen_all).filter((d) => !seen.has(d.id) && !!seen.add(d.id));
  }, [check]);
  useListKeys({ ordered, peek, onPeek: setPeek });
  useEffect(() => {
    if (peek) listRef.current?.querySelector(`[data-doc="${CSS.escape(peek)}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [peek]);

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
    try {
      await api.apply({ op: 'pick_for_pack', pack_id: check.pack.id, item, doc_id: doc });
      const c = await api.packCheck(check.pack.id);
      setCheck(c);
      // The chosen document opens in the preview (after "Let Dossier choose", the one it chose).
      const now = c.items.find((i) => i.item.id === item)?.chosen?.id;
      if (now && (doc || peek)) setPeek(now);
    } catch (e) {
      toast(message(e), 'error');
    }
  };

  // The pack list shrinks to icons only when it does not fit: next to the app sidebar (248), the
  // list (256), the checklist (at least 520) and the preview (its saved width). Or when you collapse it.
  const winW = useWindowWidth();
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem('dossier-packs-collapsed') === '1');
  const toggleCollapsed = () => {
    localStorage.setItem('dossier-packs-collapsed', collapsed ? '0' : '1');
    setCollapsed(!collapsed);
  };
  const peekW = Math.max(340, Math.min(Number(localStorage.getItem('dossier-peek-width')) || 560, winW - 248 - 440));
  const fits = winW - 248 - 256 - peekW >= 400;
  const narrow = collapsed || (!!peek && !fits);
  // With a preview open the checklist is narrower: documents go under their item.
  const stacked = !!peek;
  const exportable = !!check && check.items.some((i) => i.chosen_all.length > 0);

  return (
    <div className="flex h-full min-w-0">
      <aside className={cn('flex shrink-0 flex-col border-r border-border transition-[width]', narrow ? 'w-[52px]' : 'w-64')}>
        <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border px-2.5">
          {!narrow && <h1 className="flex-1 pl-1.5 font-heading text-[14px] font-bold">Packs</h1>}
          {!narrow && (
            <Tip label="New pack">
              <Button variant="ghost" size="icon" aria-label="New pack" onClick={() => go({ name: 'pack-edit' })}>
                <Plus />
              </Button>
            </Tip>
          )}
          <Tip label={narrow ? (collapsed ? 'Show the pack list' : 'The window is too narrow for the list and the preview') : 'Collapse the pack list'} side="right">
            <Button variant="ghost" size="icon" aria-label={narrow ? 'Show the pack list' : 'Collapse the pack list'} onClick={() => (collapsed || !narrow ? toggleCollapsed() : setPeek(undefined))}>
              {narrow ? <PanelLeftOpen /> : <PanelLeftClose />}
            </Button>
          </Tip>
        </header>
        <div className="min-h-0 flex-1 space-y-px overflow-y-auto p-2">
          {packs.map((p) => {
            const row = (
              <button
                key={p.id}
                onClick={() => setId(p.id)}
                aria-label={narrow ? p.name : undefined}
                className={cn('flex h-8 w-full items-center gap-2 rounded-md px-1.5 text-left text-[13px] text-muted-foreground hover:bg-hover hover:text-foreground', id === p.id && 'bg-hover font-medium text-foreground')}
              >
                <PackIcon pack={p} />
                {!narrow && <span className="min-w-0 flex-1 truncate">{p.name}</span>}
                {!narrow && <span className="text-[11.5px] text-faint">{p.items.length}</span>}
              </button>
            );
            return narrow ? (
              <Tip key={p.id} label={p.name} side="right">
                {row}
              </Tip>
            ) : (
              row
            );
          })}
        </div>
        {!narrow && <div className="border-t border-border p-3 text-[11.5px] leading-relaxed text-faint">A pack is a checklist for one form. Dossier picks the best document for each line: valid, and the newest.</div>}
      </aside>
      <div ref={listRef} className="min-w-0 flex-1 overflow-y-auto">
        {!check ? (
          <Empty icon={Package} title="Choose a pack" />
        ) : (
          <div className={cn('mx-auto max-w-[860px] py-6', narrow ? 'px-5' : 'px-8')}>
            <div className="flex items-start gap-3">
              <PackIcon pack={check.pack} size="lg" />
              <div className="min-w-0 flex-1">
                <h2 className="font-heading text-[20px] font-bold leading-tight">{check.pack.name}</h2>
                {check.pack.description && <p className="mt-1 text-[13px] text-muted-foreground">{check.pack.description}</p>}
                {check.pack.holder && (
                  <p className="mt-1 flex items-center gap-1 text-[12.5px] text-muted-foreground">
                    <UserRound className="size-3.5" /> For {check.pack.holder}: only their documents count.
                  </p>
                )}
              </div>
              <Button size="md" onClick={() => go({ name: 'pack-edit', id: check.pack.id })}>
                <Pencil /> Edit
              </Button>
            </div>
            <div className="mt-4 flex flex-wrap items-center gap-3 rounded-lg border border-border bg-card p-3">
              {check.ready ? <CircleCheck className="size-5 text-green" /> : <TriangleAlert className="size-5 text-amber" />}
              <div className="min-w-40 flex-1">
                <div className="text-[13px] font-medium">{check.ready ? 'Ready to send' : `${check.need - check.have} required ${check.need - check.have === 1 ? 'item needs' : 'items need'} attention`}</div>
                <div className="mt-1 flex gap-0.5">
                  {check.items.filter((i) => !i.item.optional).map((i) => (
                    <span key={i.item.id} className={cn('h-1.5 w-6 rounded-full', i.state === 'ok' ? 'bg-green' : i.state === 'missing' ? 'bg-gray-soft' : 'bg-amber')} />
                  ))}
                </div>
              </div>
              <Button size="md" disabled={busy || !exportable} onClick={() => void exportPack('pdf')}>
                <FileText /> One PDF
              </Button>
              <Button size="md" disabled={busy || !exportable} onClick={() => void exportPack('zip')}>
                <FileArchive /> Zip
              </Button>
            </div>

            <div className="mt-4 overflow-hidden rounded-lg border border-border">
              {check.items.map((i) => (
                <ItemRow key={i.item.id} check={i} stacked={stacked} peek={peek} onPick={(doc) => void pick(i.item.id, doc)} onOpen={setPeek} />
              ))}
              {check.items.length === 0 && <div className="p-6 text-center text-[13px] text-muted-foreground">This pack has no items. Edit it to add some.</div>}
            </div>
            <p className="mt-3 text-[12px] text-faint">Exports are decrypted copies at a place you choose. Delete them after you send them.</p>
          </div>
        )}
      </div>
      {peek && (
        <PeekPanel label="Document" onClose={() => setPeek(undefined)}>
          <DocPanel
            key={peek}
            id={peek}
            onDeleted={() => {
              setPeek(undefined);
              setReload((n) => n + 1);
            }}
          />
        </PeekPanel>
      )}
    </div>
  );
}

function ItemRow({ check: i, stacked, peek, onPick, onOpen }: { check: ItemCheck; stacked: boolean; peek?: string; onPick(doc: string | null): void; onOpen(doc: string): void }) {
  const { type, country } = useApp();
  const s = ITEM_STATE[i.state];
  const summary = itemSummary({ ...i.item, optional: false }, (t) => type(t)?.label ?? t, (c) => country(c)?.name ?? c);
  const missingSlots = Math.max(0, i.item.count - i.chosen_all.length);
  return (
    <div className={cn('flex gap-3 border-b border-border/70 px-4 py-3 last:border-0', stacked ? 'flex-col' : 'items-start')}>
      <div className="flex min-w-0 flex-1 items-start gap-3">
        <s.icon className={cn('mt-0.5 size-4 shrink-0', i.item.optional && i.state === 'missing' ? 'text-faint' : toneText[s.tone])} />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] font-medium">
            {i.item.label}
            {i.item.count > 1 && <Pill tone={i.good >= i.item.count ? 'green' : 'gray'}>{`${i.good}/${i.item.count}`}</Pill>}
            {i.item.optional && <Pill>Optional</Pill>}
            {i.state !== 'ok' && !(i.item.optional && i.state === 'missing') && <Pill tone={s.tone}>{s.label}</Pill>}
          </div>
          <div className="mt-0.5 text-[12px] text-faint">{summary}</div>
          {i.item.note && (
            <div className="mt-1 flex items-start gap-1.5 text-[12px] text-muted-foreground">
              <StickyNote className="mt-px size-3.5 shrink-0 text-faint" />
              <span>{i.item.note}</span>
            </div>
          )}
          {i.problem && <div className={cn('mt-1 text-[12px]', toneText[s.tone])}>{i.problem}</div>}
        </div>
      </div>
      <div className={cn('shrink-0 space-y-1', stacked ? 'pl-7' : 'w-[42%] max-w-[300px]')}>
        {i.chosen_all.map((d, n) => (
          <DocChip key={d.id} doc={d} active={peek === d.id} stacked={stacked} onOpen={() => onOpen(d.id)}>
            {n === 0 && i.options.length > 1 && (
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
            {n === 0 && i.picked_by_user && (
              <Tip label="Let Dossier choose again">
                <button aria-label="Reset choice" onClick={() => onPick(null)} className="rounded p-0.5 text-faint hover:bg-hover">
                  <X className="size-3.5" />
                </button>
              </Tip>
            )}
          </DocChip>
        ))}
        {i.chosen_all.length === 0 ? (
          <div className="rounded-md border border-dashed border-border px-2 py-2 text-[12px] text-faint">No matching document in the vault</div>
        ) : (
          missingSlots > 0 && <div className="rounded-md border border-dashed border-border px-2 py-1.5 text-[12px] text-faint">{plural(missingSlots, 'more document')} needed</div>
        )}
      </div>
    </div>
  );
}

function DocChip({ doc: d, active, stacked = false, onOpen, children }: { doc: DocSummary; active: boolean; stacked?: boolean; onOpen(): void; children?: React.ReactNode }) {
  const { type } = useApp();
  const t = type(d.doc_type);
  const Icon = iconByName(t?.icon);
  return (
    <div data-doc={d.id} className={cn('flex items-center gap-2 rounded-md border px-2 py-1.5', active ? 'border-signal/50 bg-signal-soft' : 'border-border bg-card')}>
      <Icon className={cn('size-4 shrink-0', toneText[GROUP_TONE[t?.group ?? 'Other'] ?? 'gray'])} />
      {/* Beside the chip when there is room; under it when the preview is open (the chip is then full
          width and "left" would put the card far from it). Never for the document already previewed. */}
      <DocHover id={d.id} doc={d} side={stacked ? 'bottom' : 'left'} disabled={active}>
        <button onClick={onOpen} aria-pressed={active} className="min-w-0 flex-1 text-left" title="Show in the preview">
          <div className="truncate text-[12.5px] font-medium hover:underline">{d.title}</div>
          <div className="truncate text-[11.5px] text-faint">{d.expiry_date ? `expires ${day(d.expiry_date)}` : d.issue_date ? `issued ${day(d.issue_date)}` : t?.label}</div>
        </button>
      </DocHover>
      {children}
    </div>
  );
}
