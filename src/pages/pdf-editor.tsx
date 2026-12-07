import { save as saveDialog } from '@tauri-apps/plugin-dialog';
import {
  ArrowLeft, CalendarDays, Download, EyeOff, FilePlus, Highlighter, ImagePlus, LoaderCircle, MousePointer2, MoveHorizontal, PenLine, Redo2, Save, Signature, Square, Type, Undo2, ZoomIn, ZoomOut,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { PDFDocument } from 'pdf-lib';
import { buildPdf, buildSubset, describeEdits, readFields, type BuildInput, type FieldInfo } from '@/components/pdf/build';
import { DocPicker, RedactSaveDialog, SignaturePad } from '@/components/pdf/dialogs';
import { fieldMarks, type FieldMark } from '@/components/pdf/fields';
import { COLORS, displaySize, fontCss, uid, useHistory, type Annotation, type Asset, type EditorState, type FontFamily, type PageItem, type Rotation, type Tool } from '@/components/pdf/model';
import { PageView } from '@/components/pdf/page-view';
import { bitmapOf, fetchBytes, openPdf, pagesOf, renderInto, vaultImage, type Source } from '@/components/pdf/render';
import { FontSelect, SidePanel, type PanelTab } from '@/components/pdf/side-panel';
import { ThumbRail } from '@/components/pdf/thumb-rail';
import { Button, Kbd, Select, Tip } from '@/components/ui';
import { api, fileUrl, type DocDetail, type DocSummary, type Version } from '@/lib/api';
import { useApp, useLeaveGuard } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, message, modKey } from '@/lib/utils';

const TOOLS: { id: Tool; label: string; icon: typeof Type; key: string }[] = [
  { id: 'select', label: 'Select and move', icon: MousePointer2, key: 'V' },
  { id: 'text', label: 'Text box', icon: Type, key: 'T' },
  { id: 'date', label: "Today's date", icon: CalendarDays, key: 'D' },
  { id: 'highlight', label: 'Highlight', icon: Highlighter, key: 'H' },
  { id: 'rect', label: 'Box', icon: Square, key: 'R' },
  { id: 'ink', label: 'Draw', icon: PenLine, key: 'P' },
  { id: 'signature', label: 'Signature', icon: Signature, key: 'S' },
  { id: 'image', label: 'Image from the vault', icon: ImagePlus, key: 'I' },
  { id: 'redact', label: 'Redact (removes what is under it)', icon: EyeOff, key: 'X' },
];

const EMPTY: EditorState = { pages: [], annots: [], form: {} };
const IMAGE_EXTS = ['jpg', 'jpeg', 'png', 'heic', 'heif', 'tif', 'tiff', 'webp', 'bmp', 'gif'];

/** Width in points of text in Helvetica (Arial has the same metrics), for auto-sized form values. */
let measureCtx: CanvasRenderingContext2D | null = null;
/** The form font the next measurements use (set before field marks are computed). */
let measureFont: FontFamily = 'sans';
function measure(text: string, size: number) {
  measureCtx ??= document.createElement('canvas').getContext('2d');
  if (!measureCtx) return text.length * size * 0.55;
  measureCtx.font = `100px ${fontCss(measureFont)}`;
  return (measureCtx.measureText(text).width / 100) * size;
}

/** Points for an image page: 96 dpi, the long side at most one A4 length. */
function imagePageSize(a: Asset) {
  const s = Math.min(0.75, 842 / Math.max(a.w, a.h));
  return { width: a.w * s, height: a.h * s };
}

export function PdfEditor({ id }: { id: string }) {
  const { go, refresh } = useApp();
  const toast = useToast();
  const sources = useRef(new Map<string, Source>());
  const assets = useRef(new Map<string, Asset>());
  const [assetUrls, setAssetUrls] = useState(new Map<string, string>());
  const hist = useHistory(EMPTY);
  const { state } = hist;
  const initial = useRef<EditorState>(EMPTY);
  const [doc, setDoc] = useState<DocDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [fields, setFields] = useState<FieldInfo[]>([]);
  const [formBase, setFormBase] = useState<Record<string, string>>({});
  const [tool, setTool] = useState<Tool>('select');
  const [color, setColor] = useState(COLORS[0]!);
  const [fontSize, setFontSize] = useState(12);
  const [font, setFont] = useState<FontFamily>('sans');
  const [zoom, setZoom] = useState(1.25);
  const [selected, setSelected] = useState<string | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [pageSel, setPageSel] = useState<Set<string>>(new Set());
  const [current, setCurrent] = useState<string | null>(null);
  const [tab, setTab] = useState<PanelTab>('form');
  const [suggestions, setSuggestions] = useState<Record<string, string> | null>(null);
  const [aiStats, setAiStats] = useState<{ suggested: number; accepted: number } | null>(null);
  const [filling, setFilling] = useState(false);
  const [flatten, setFlatten] = useState(false);
  const [versions, setVersions] = useState<Version[] | null>(null);
  const [picker, setPicker] = useState<null | 'insert' | 'stamp' | 'ai'>(null);
  const [aiDefaults, setAiDefaults] = useState<string[]>([]);
  const [sigOpen, setSigOpen] = useState(false);
  const [signature, setSignature] = useState<string | null>(null);
  const [stamp, setStamp] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [redactAsk, setRedactAsk] = useState(false);
  /** The file is not a PDF (an image): saving creates a new PDF document. */
  const [asNew, setAsNew] = useState(false);
  const lastEdit = useRef<{ key: string; at: number } | null>(null);
  const scroller = useRef<HTMLDivElement>(null);

  const addAsset = useCallback((a: Asset) => {
    const key = uid();
    assets.current.set(key, a);
    const url = URL.createObjectURL(new Blob([a.bytes.slice()], { type: a.mime }));
    setAssetUrls((m) => new Map(m).set(key, url));
    return key;
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const d = await api.doc(id);
      setDoc(d);
      let bytes: Uint8Array;
      if (d.ext === 'pdf') {
        bytes = await fetchBytes(fileUrl(id, 'file'));
        setAsNew(false);
      } else if (IMAGE_EXTS.includes(d.ext)) {
        // An image opens as a one-page PDF; it is saved as a new PDF document.
        const a = await vaultImage(id, d.ext);
        const pdf = await PDFDocument.create();
        const img = a.mime === 'image/png' ? await pdf.embedPng(a.bytes) : await pdf.embedJpg(a.bytes);
        const { width, height } = imagePageSize(a);
        pdf.addPage([width, height]).drawImage(img, { x: 0, y: 0, width, height });
        bytes = await pdf.save();
        setAsNew(true);
      } else {
        throw new Error(`.${d.ext} files cannot be edited here. Open a PDF or an image.`);
      }
      const src = await openPdf(bytes);
      sources.current = new Map([['main', src]]);
      const pages = await pagesOf('main', src, uid);
      const fs = await readFields(bytes).catch(() => [] as FieldInfo[]);
      setFields(fs);
      setFormBase(Object.fromEntries(fs.map((f) => [f.name, f.value])));
      setTab(fs.length ? 'form' : 'item');
      const s = { pages, annots: [], form: {} };
      initial.current = s;
      hist.reset(s);
      setCurrent(pages[0]?.key ?? null);
      setPageSel(new Set(pages[0] ? [pages[0].key] : []));
      setSuggestions(null);
      setAiStats(null);
      void api.versions(id).then(setVersions, () => setVersions([]));
    } catch (e) {
      setError(message(e));
    } finally {
      setLoading(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);
  useEffect(() => void load(), [load]);
  useEffect(() => () => assetUrls.forEach((u) => URL.revokeObjectURL(u)), [assetUrls]);

  const renderPage = useCallback(async (item: PageItem, canvas: HTMLCanvasElement, scale: number) => {
    if (item.src.kind === 'pdf') {
      const s = sources.current.get(item.src.srcId);
      if (s) await renderInto(canvas, s, item.src.index, scale);
      return;
    }
    canvas.width = Math.max(1, Math.round(item.width * scale));
    canvas.height = Math.max(1, Math.round(item.height * scale));
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    if (item.src.kind === 'image') {
      const a = assets.current.get(item.src.assetId);
      if (!a) return;
      const bmp = await bitmapOf(a);
      ctx.drawImage(bmp, 0, 0, canvas.width, canvas.height);
      bmp.close();
    }
  }, []);

  /* State changes ------------------------------------------------------ */

  const setPages = (pages: PageItem[], annots = state.annots) => hist.commit({ ...state, pages, annots: annots.filter((a) => pages.some((p) => p.key === a.pageKey)) });
  const selIdx = () => state.pages.map((p, i) => (pageSel.has(p.key) ? i : -1)).filter((i) => i >= 0);
  const insertAt = () => {
    const idx = selIdx();
    return idx.length ? Math.max(...idx) + 1 : state.pages.length;
  };
  const insertPages = (items: PageItem[]) => {
    const at = insertAt();
    setPages([...state.pages.slice(0, at), ...items, ...state.pages.slice(at)]);
    setPageSel(new Set(items.map((i) => i.key)));
    setTimeout(() => items[0] && jump(items[0].key), 50);
  };
  const updateAnnot = (a: Annotation, coalesce: boolean) => {
    const annots = state.annots.map((x) => (x.id === a.id ? a : x));
    const now = Date.now();
    const same = coalesce && lastEdit.current?.key === a.id && now - lastEdit.current.at < 900;
    lastEdit.current = { key: a.id, at: now };
    if (same) hist.replace({ ...state, annots });
    else hist.commit({ ...state, annots });
  };
  const deleteSelected = () => {
    if (!selected) return;
    hist.commit({ ...state, annots: state.annots.filter((a) => a.id !== selected) });
    setSelected(null);
    setEditing(null);
  };
  const setField = (name: string, value: string) => {
    const now = Date.now();
    const same = lastEdit.current?.key === `f:${name}` && now - lastEdit.current.at < 900;
    lastEdit.current = { key: `f:${name}`, at: now };
    const next = { ...state, form: { ...state.form, [name]: value } };
    if (same) hist.replace(next);
    else hist.commit(next);
  };

  const formChanges = useMemo(() => {
    const changed = Object.fromEntries(Object.entries(state.form).filter(([k, v]) => (formBase[k] ?? '') !== v));
    // Another field font redraws every filled value, so treat them all as changed: the page view
    // then shows each value in the chosen font, the same as the saved file.
    if (!state.formFont || state.formFont === 'sans') return changed;
    const all = Object.fromEntries(Object.entries({ ...formBase, ...state.form }).filter(([, v]) => v !== ''));
    return { ...all, ...changed };
  }, [state.form, state.formFont, formBase]);
  measureFont = state.formFont ?? 'sans';
  const marksFor = (item: PageItem): FieldMark[] =>
    item.src.kind === 'pdf' && item.src.srcId === 'main' && fields.length ? fieldMarks(fields, formChanges, item.src.index, item, measure) : [];
  const redactions = state.annots.filter((a) => a.kind === 'redact').length;
  const dirty = hist.dirty;
  const input = (): BuildInput => ({ state, sources: sources.current, assets: assets.current, formChanges, fields, flatten, renderPage });
  const title = doc?.title ?? 'Document';

  /* Page operations ---------------------------------------------------- */

  const rotate = (delta: 90 | -90) => setPages(state.pages.map((p) => (pageSel.has(p.key) ? { ...p, rotation: ((((p.rotation + delta) % 360) + 360) % 360) as Rotation } : p)));
  const duplicate = () => {
    const pages: PageItem[] = [];
    const annots = [...state.annots];
    for (const p of state.pages) {
      pages.push(p);
      if (!pageSel.has(p.key)) continue;
      const copy = { ...p, key: uid() };
      pages.push(copy);
      for (const a of state.annots.filter((x) => x.pageKey === p.key)) annots.push({ ...a, id: uid(), pageKey: copy.key });
    }
    setPages(pages, annots);
  };
  const remove = () => {
    if (pageSel.size >= state.pages.length) return;
    setPages(state.pages.filter((p) => !pageSel.has(p.key)));
    setPageSel(new Set());
  };
  const blank = () => {
    const ref = state.pages.find((p) => p.key === current) ?? state.pages[0];
    const d = ref ? displaySize(ref) : { w: 595, h: 842 };
    insertPages([{ key: uid(), src: { kind: 'blank' }, rotation: 0, width: d.w, height: d.h, ox: 0, oy: 0 }]);
  };
  const move = (from: number, to: number) => {
    const pages = [...state.pages];
    const [p] = pages.splice(from, 1);
    if (!p) return;
    pages.splice(to, 0, p);
    setPages(pages);
  };
  const insertFrom = async (d: DocSummary) => {
    setPicker(null);
    setBusy('Adding pages…');
    try {
      if (d.ext === 'pdf') {
        if (!sources.current.has(d.id)) sources.current.set(d.id, await openPdf(await fetchBytes(fileUrl(d.id, 'file'))));
        insertPages(await pagesOf(d.id, sources.current.get(d.id)!, uid));
      } else {
        const a = await vaultImage(d.id, d.ext);
        const assetId = addAsset(a);
        insertPages([{ key: uid(), src: { kind: 'image', assetId }, rotation: 0, ...imagePageSize(a), ox: 0, oy: 0 }]);
      }
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(null);
    }
  };
  const extract = async (keys: Set<string>, label: string) => {
    setBusy('Making a new document…');
    try {
      const bytes = await buildSubset(input(), keys);
      const nums = state.pages.map((p, i) => (keys.has(p.key) ? i + 1 : 0)).filter(Boolean);
      const name = `${title} (${label} ${nums.length > 1 ? `${nums[0]}-${nums.at(-1)}` : nums[0]})`;
      await api.importBytes(`${name}.pdf`, bytes, { title: name, tags: doc?.tags });
      refresh();
      toast(`Saved “${name}” as a new document.`);
      return true;
    } catch (e) {
      toast(message(e), 'error');
      return false;
    } finally {
      setBusy(null);
    }
  };
  const split = async () => {
    const start = state.pages.findIndex((p) => pageSel.has(p.key));
    if (start <= 0) return;
    const keys = new Set(state.pages.slice(start).map((p) => p.key));
    if (await extract(keys, 'pages')) {
      setPages(state.pages.slice(0, start));
      setPageSel(new Set());
      toast('The split-off pages are a new document. Save to remove them from this one.');
    }
  };

  /* Save, export, AI ---------------------------------------------------- */

  /**
   * True when the file was written. A plain Save with redactions first asks where the redacted
   * file goes (`RedactSaveDialog`); `direct` skips that (leaving, auto-lock) and keeps the old
   * file as a version; `purge` deletes the older versions after the save.
   */
  const saveNow = async (mode: 'version' | 'new' | 'export', opt: { direct?: boolean; purge?: boolean } = {}): Promise<boolean> => {
    if (!doc) return false;
    if (mode === 'version' && !asNew && redactions && !opt.direct) {
      setRedactAsk(true);
      return false;
    }
    let path: string | null = null;
    if (mode === 'export') {
      path = await saveDialog({ defaultPath: `${title}.pdf`, title: 'Export a decrypted copy', filters: [{ name: 'PDF', extensions: ['pdf'] }] });
      if (!path) return false;
    }
    setBusy(redactions ? 'Removing redacted content…' : 'Saving…');
    try {
      const bytes = await buildPdf(input());
      if (mode === 'export' && path) {
        await api.writeExport(path, bytes);
        toast(`Exported to ${path}`);
      } else if (mode === 'new' || asNew) {
        const name = asNew ? title : `${title} (edited)`;
        const newId = await api.importBytes(`${name}.pdf`, bytes, { title: name, tags: doc.tags });
        refresh();
        toast(`Saved as a new document: ${name}`);
        if (asNew) go({ name: 'pdf', id: newId }, { force: true });
      } else {
        await api.saveVersion(id, bytes, describeEdits(initial.current, state, Object.keys(formChanges).length));
        if (opt.purge) await api.apply({ op: 'delete_versions', doc_id: id });
        refresh();
        toast(
          opt.purge
            ? 'Saved. The older versions, with the unredacted file, are deleted.'
            : redactions
              ? 'Saved. The unredacted file is kept under Versions; Delete older versions in the document panel removes it.'
              : 'Saved. The previous file is kept under Versions.',
        );
        await load();
      }
      return true;
    } catch (e) {
      toast(message(e), 'error');
      return false;
    } finally {
      setBusy(null);
    }
  };
  // Leaving by any way (sidebar is hidden here, but the command palette, links, Lock and closing
  // the window all go through the app store) asks to save first.
  // The guard saves without the redaction question: leaving or an auto-lock must not lose the
  // edit, and the unredacted file stays a version, as the toast says.
  useLeaveGuard(() => dirty, () => saveNow('version', { direct: true }));

  const openAi = async () => {
    // One person per form: the holder of the newest valid ID, and only that person's documents.
    const ids: DocSummary[] = [];
    for (const t of ['passport', 'national_id', 'drivers_license', 'residence_permit']) for (const d of await api.docs({ doc_type: t })) if (d.status !== 'expired' && d.id !== id) ids.push(d);
    const words = (h: string | null) => new Set((h ?? '').toLowerCase().split(/[^\p{L}]+/u).filter((w) => w.length > 2));
    const person = words(ids[0]?.holder ?? null);
    const same = ids.filter((d) => [...words(d.holder)].some((w) => person.has(w)));
    setAiDefaults((same.length ? same : ids).slice(0, 4).map((d) => d.id));
    setPicker('ai');
  };
  const fillFrom = async (docs: DocSummary[]) => {
    setPicker(null);
    setFilling(true);
    setTab('form');
    try {
      const out = await api.aiFillForm(fields.map((f) => ({ name: f.name, kind: f.kind, options: f.options })), docs.map((d) => d.id), id);
      setSuggestions(Object.keys(out).length ? out : null);
      setAiStats(Object.keys(out).length ? { suggested: Object.keys(out).length, accepted: 0 } : null);
      if (!Object.keys(out).length) toast('The AI found nothing to fill from those documents.', 'error');
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setFilling(false);
    }
  };
  const accept = (names: string[]) => {
    if (!suggestions) return;
    const form = { ...state.form };
    const rest = { ...suggestions };
    let n = 0;
    for (const name of names) {
      if (rest[name] !== undefined) {
        form[name] = rest[name]!;
        n++;
      }
      delete rest[name];
    }
    hist.commit({ ...state, form });
    setAiStats((a) => a && { ...a, accepted: a.accepted + n });
    setSuggestions(Object.keys(rest).length ? rest : null);
  };

  const chooseTool = (t: Tool) => {
    setTool(t);
    setEditing(null);
    if (t === 'signature') signature ? setStamp(signature) : setSigOpen(true);
    if (t === 'image') setPicker('stamp');
  };

  const jump = (key: string) => {
    setCurrent(key);
    scroller.current?.querySelector(`[data-page="${CSS.escape(key)}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' });
  };
  const fitWidth = () => {
    const w = scroller.current?.clientWidth ?? 800;
    const widest = Math.max(...state.pages.map((p) => displaySize(p).w), 1);
    setZoom(Math.max(0.4, Math.min(3, (w - 64) / widest)));
  };

  /* Keyboard ----------------------------------------------------------- */

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      const typing = t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable;
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 's') {
        e.preventDefault();
        void saveNow('version');
        return;
      }
      if (typing || document.querySelector('[role="dialog"]')) return;
      if (mod && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        if (e.shiftKey) hist.redo();
        else hist.undo();
      } else if (mod && e.key.toLowerCase() === 'y') {
        e.preventDefault();
        hist.redo();
      } else if (e.key === 'Delete' || e.key === 'Backspace') {
        if (selected) {
          e.preventDefault();
          deleteSelected();
        }
      } else if (e.key === 'Escape') {
        setTool('select');
        setSelected(null);
        setEditing(null);
      } else if (!mod && !e.altKey) {
        const hit = TOOLS.find((x) => x.key.toLowerCase() === e.key.toLowerCase());
        if (hit) chooseTool(hit.id);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const back = () => {
    go({ name: 'docs', filter: {}, title: 'All documents', peek: id });
  };

  if (error) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 text-[13px]">
        <div className="text-red">{error}</div>
        <Button onClick={back}>
          <ArrowLeft /> Back
        </Button>
      </div>
    );
  }

  const selAnnot = state.annots.find((a) => a.id === selected) ?? null;
  return (
    <div className="flex h-full min-w-0 flex-col">
      {/* One row: the title shrinks first (flex-basis 0), so the bar wraps to two rows, instead of
          hiding Save, only on windows too narrow for every control. */}
      <header className="flex min-h-12 shrink-0 flex-wrap items-center gap-x-1.5 gap-y-1 border-b border-border px-3 py-1.5">
        <Tip label="Back to the document">
          <Button variant="ghost" size="icon" aria-label="Back" onClick={back}>
            <ArrowLeft />
          </Button>
        </Tip>
        <h1 className="min-w-[72px] max-w-[260px] flex-1 truncate font-heading text-[14px] font-bold" title={title}>
          {title}
        </h1>
        {/* Always laid out, so the bar does not move when the first edit makes it show. */}
        <span className={cn('shrink-0 text-[11.5px] text-amber', !dirty && 'invisible')} aria-hidden={!dirty}>
          Unsaved
        </span>
        <div className="mx-1 flex shrink-0 items-center gap-px rounded-md border border-border p-0.5">
          {TOOLS.map((t) => (
            <Tip key={t.id} label={`${t.label} (${t.key})`}>
              <button
                aria-label={t.label}
                onClick={() => chooseTool(t.id)}
                className={cn('flex size-7 items-center justify-center rounded text-muted-foreground hover:bg-hover hover:text-foreground [&_svg]:size-4', tool === t.id && 'bg-signal-soft text-signal hover:bg-signal-soft hover:text-signal', t.id === 'redact' && tool !== t.id && 'text-red/80')}
              >
                <t.icon />
              </button>
            </Tip>
          ))}
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {COLORS.map((c) => (
            <button key={c} aria-label={`Colour ${c}`} onClick={() => setColor(c)} className={cn('size-4 rounded-full border border-border', color === c && 'ring-2 ring-signal ring-offset-1 ring-offset-background')} style={{ background: c }} />
          ))}
          <FontSelect value={font} onChange={setFont} label="Text font" className="ml-1 w-[88px] text-[12px]" />
          <Select value={fontSize} onChange={(e) => setFontSize(Number(e.target.value))} className="h-7 w-[76px] text-[12px]" aria-label="Text size">
            {[8, 10, 12, 14, 18, 24].map((s) => (
              <option key={s} value={s}>
                {s} pt
              </option>
            ))}
          </Select>
        </div>
        <div className="ml-auto flex shrink-0 items-center gap-1">
          <Tip label={`Undo (${modKey}+Z)`}>
            <Button variant="ghost" size="icon" aria-label="Undo" disabled={!hist.canUndo} onClick={hist.undo}>
              <Undo2 />
            </Button>
          </Tip>
          <Tip label={`Redo (${modKey}+Y)`}>
            <Button variant="ghost" size="icon" aria-label="Redo" disabled={!hist.canRedo} onClick={hist.redo}>
              <Redo2 />
            </Button>
          </Tip>
          <div className="mx-1 flex items-center">
            <Button variant="ghost" size="icon" aria-label="Zoom out" onClick={() => setZoom((z) => Math.max(0.4, z - 0.15))}>
              <ZoomOut />
            </Button>
            <Tip label="Fit width">
              <button onClick={fitWidth} className="w-11 rounded text-center text-[11.5px] tabular-nums text-muted-foreground hover:bg-hover">
                {Math.round((zoom / 1.333) * 100)}%
              </button>
            </Tip>
            <Button variant="ghost" size="icon" aria-label="Zoom in" onClick={() => setZoom((z) => Math.min(3, z + 0.15))}>
              <ZoomIn />
            </Button>
          </div>
          <Tip label="Export a decrypted copy">
            <Button size="md" disabled={!!busy || loading} onClick={() => void saveNow('export')}>
              <Download />
            </Button>
          </Tip>
          {!asNew && (
            <Tip label="Keep this document as it is and save the edit as a new one">
              <Button size="md" disabled={!!busy || loading} onClick={() => void saveNow('new')}>
                <FilePlus /> Save as new
              </Button>
            </Tip>
          )}
          <Button size="md" variant="primary" disabled={!!busy || loading || (!dirty && !asNew)} onClick={() => void saveNow('version')}>
            {busy ? <LoaderCircle className="animate-spin" /> : <Save />} {asNew ? 'Save as PDF' : 'Save'} <Kbd className="border-white/30 bg-transparent text-current">{modKey} S</Kbd>
          </Button>
        </div>
      </header>
      <div className="flex min-h-0 flex-1">
        <ThumbRail
          pages={state.pages}
          selected={pageSel}
          current={current}
          setSelected={setPageSel}
          onJump={jump}
          onMove={move}
          onRotate={rotate}
          onDuplicate={duplicate}
          onDelete={remove}
          onBlank={blank}
          onInsert={() => setPicker('insert')}
          onExtract={() => void extract(pageSel, 'pages')}
          onSplit={() => void split()}
          render={renderPage}
        />
        <div ref={scroller} className="paper-bg relative min-w-0 flex-1 overflow-auto">
          {(loading || busy) && (
            <div className="sticky top-3 z-20 mx-auto flex w-fit items-center gap-2 rounded-full border border-border bg-card px-3 py-1 text-[12px] shadow-sm">
              <LoaderCircle className="size-3.5 animate-spin text-signal" /> {busy ?? 'Opening…'}
            </div>
          )}
          {tool !== 'select' && (
            <div className="sticky top-3 z-20 mx-auto flex w-fit items-center gap-2 rounded-full border border-border bg-card px-3 py-1 text-[12px] text-muted-foreground shadow-sm">
              <MoveHorizontal className="size-3.5" />
              {tool === 'ink' ? 'Draw on a page.' : ['highlight', 'rect', 'redact'].includes(tool) ? 'Drag on a page to draw the box.' : 'Click on a page to place it.'} <Kbd>Esc</Kbd> to stop
            </div>
          )}
          {/* w-max + mx-auto (not items-center): a page wider than the view stays fully scrollable. */}
          <div className="mx-auto flex w-max min-w-full flex-col items-center gap-5 px-8 py-6">
            {state.pages.map((item, i) => (
              <div key={item.key} onPointerDownCapture={() => setCurrent(item.key)}>
                <PageView
                  item={item}
                  index={i}
                  zoom={zoom}
                  annots={state.annots.filter((a) => a.pageKey === item.key)}
                  marks={marksFor(item)}
                  tool={tool}
                  color={color}
                  fontSize={fontSize}
                  font={font}
                  formFont={state.formFont ?? 'sans'}
                  selected={selected}
                  editing={editing}
                  assets={assets.current}
                  assetUrls={assetUrls}
                  stampAsset={tool === 'signature' ? signature : stamp}
                  render={renderPage}
                  onSelect={(sid) => {
                    setSelected(sid);
                    if (sid) setTab('item');
                  }}
                  onEdit={setEditing}
                  onBegin={hist.checkpoint}
                  onLive={(a) => hist.replace({ ...hist.state, annots: hist.state.annots.map((x) => (x.id === a.id ? a : x)) })}
                  onAdd={(a) => hist.commit({ ...hist.state, annots: [...hist.state.annots, a] })}
                  onNeedStamp={() => (tool === 'signature' ? setSigOpen(true) : setPicker('stamp'))}
                  onToolDone={() => setTool('select')}
                />
              </div>
            ))}
          </div>
        </div>
        <SidePanel
          docId={id}
          tab={tab}
          setTab={setTab}
          fields={fields}
          loading={loading}
          values={{ ...formBase, ...state.form }}
          formFont={state.formFont ?? 'sans'}
          onFormFont={(formFont) => hist.commit({ ...state, formFont })}
          onValue={(name, value) => {
            setField(name, value);
            // Typing over an AI value replaces it; otherwise the purple suggestion stays on top and the edit is lost.
            if (suggestions?.[name] !== undefined) {
              const { [name]: _, ...rest } = suggestions;
              setSuggestions(Object.keys(rest).length ? rest : null);
            }
          }}
          suggestions={suggestions}
          ai={aiStats}
          filling={filling}
          onFill={() => void openAi()}
          onAccept={accept}
          onDismiss={() => {
            setSuggestions(null);
            setAiStats(null);
          }}
          flatten={flatten}
          setFlatten={setFlatten}
          selected={selAnnot}
          onChange={(a) => updateAnnot(a, true)}
          onDelete={deleteSelected}
          versions={versions}
          onRestore={async (v) => {
            if (dirty && !window.confirm('Restore this version? Your unsaved changes are lost.')) return;
            try {
              await api.apply({ op: 'restore_version', doc_id: id, version: v.id });
              refresh();
              toast('Restored. The file you had is now a version.');
              await load();
            } catch (e) {
              toast(message(e), 'error');
            }
          }}
          redactions={redactions}
        />
      </div>
      <RedactSaveDialog
        open={redactAsk}
        onClose={() => setRedactAsk(false)}
        onNew={() => {
          setRedactAsk(false);
          void saveNow('new');
        }}
        onPurge={() => {
          setRedactAsk(false);
          void saveNow('version', { direct: true, purge: true });
        }}
      />
      <SignaturePad
        open={sigOpen}
        onClose={() => {
          setSigOpen(false);
          if (!signature) setTool('select');
        }}
        onDone={(png, w, h) => {
          const key = addAsset({ bytes: png, mime: 'image/png', w, h });
          setSignature(key);
          setSigOpen(false);
          setTool('signature');
        }}
      />
      <DocPicker open={picker === 'insert'} title="Insert pages from the vault" description="All pages of a PDF, or an image as a page, go after the selected page." kind="pdf-or-image" onClose={() => setPicker(null)} onPick={(d) => d[0] && void insertFrom(d[0])} />
      <DocPicker
        open={picker === 'stamp'}
        title="Place an image from the vault"
        description="For example a stamp, a logo or an ID photo. Click on a page to place it."
        kind="image"
        onClose={() => {
          setPicker(null);
          if (!stamp) setTool('select');
        }}
        onPick={async (d) => {
          setPicker(null);
          const x = d[0];
          if (!x) return;
          try {
            setStamp(addAsset(await vaultImage(x.id, x.ext)));
            setTool('image');
          } catch (e) {
            toast(message(e), 'error');
          }
        }}
      />
      <DocPicker
        open={picker === 'ai'}
        title="Fill the form from your documents"
        description="The local AI reads the facts of the documents you choose (holder, numbers, dates, address) and matches them to the form fields. You check every value before it is applied."
        kind="any"
        multiple
        initial={aiDefaults}
        onClose={() => setPicker(null)}
        onPick={(d) => void fillFrom(d)}
      />
    </div>
  );
}

/** Kept for callers that only need to know if a document can open in the editor. */
export function canEditAsPdf(ext: string) {
  return ext === 'pdf' || IMAGE_EXTS.includes(ext);
}

