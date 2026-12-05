// AcroForm fields of a PDF and where their widgets sit, so the editor can show changed values on
// the page in the place and size the saved file will draw them.

import { PDFCheckBox, PDFDocument, PDFDropdown, PDFOptionList, PDFRadioGroup, PDFTextField, TextAlignment, type PDFField } from 'pdf-lib';

export interface WidgetInfo {
  /** Page index in the file. */
  page: number;
  /** Rectangle in PDF user space (bottom-left origin), points. */
  x: number;
  y: number;
  w: number;
  h: number;
  border: number;
  /** Background colour from /MK /BG as CSS, if any. */
  bg: string | null;
  /** For a radio button: the option this widget stands for. */
  option?: string;
}

export interface FieldInfo {
  name: string;
  kind: 'text' | 'checkbox' | 'dropdown' | 'radio';
  options: string[];
  value: string;
  /** Font size from /DA; 0 means "auto" (fit the box), as pdf-lib does when it writes the value. */
  fontSize: number;
  align: 'left' | 'center' | 'right';
  multiline: boolean;
  widgets: WidgetInfo[];
}

function fontSizeOf(f: PDFField) {
  const das = [...f.acroField.getWidgets().map((w) => w.getDefaultAppearance()), f.acroField.getDefaultAppearance()];
  for (const da of das) {
    const m = da && /(\d+(?:\.\d+)?)\s+Tf/.exec(da);
    if (m) return Number(m[1]);
  }
  return 0;
}

function cssColor(c: number[] | undefined) {
  if (!c?.length) return null;
  const v = (n: number) => Math.round(Math.max(0, Math.min(1, n)) * 255);
  if (c.length === 1) return `rgb(${v(c[0]!)} ${v(c[0]!)} ${v(c[0]!)})`;
  if (c.length === 3) return `rgb(${v(c[0]!)} ${v(c[1]!)} ${v(c[2]!)})`;
  const [cy, m, y, k] = c as [number, number, number, number];
  return `rgb(${v((1 - cy) * (1 - k))} ${v((1 - m) * (1 - k))} ${v((1 - y) * (1 - k))})`;
}

/** The AcroForm fields of a PDF with their current values and widget rectangles. */
export async function readFields(bytes: Uint8Array): Promise<FieldInfo[]> {
  const doc = await PDFDocument.load(bytes, { ignoreEncryption: true });
  // Which page holds a widget: look the widget's object up in each page's /Annots.
  const pageOf = new Map<string, number>();
  doc.getPages().forEach((p, i) => {
    for (const ref of p.node.Annots()?.asArray() ?? []) pageOf.set(ref.toString(), i);
  });
  const out: FieldInfo[] = [];
  for (const f of doc.getForm().getFields()) {
    const name = f.getName();
    let kind: FieldInfo['kind'];
    let options: string[] = [];
    let value = '';
    if (f instanceof PDFTextField) {
      kind = 'text';
      value = f.getText() ?? '';
    } else if (f instanceof PDFCheckBox) {
      kind = 'checkbox';
      value = f.isChecked() ? 'true' : 'false';
    } else if (f instanceof PDFDropdown || f instanceof PDFOptionList) {
      kind = 'dropdown';
      options = f.getOptions();
      value = f.getSelected()[0] ?? '';
    } else if (f instanceof PDFRadioGroup) {
      kind = 'radio';
      options = f.getOptions();
      value = f.getSelected() ?? '';
    } else continue;
    const widgets: WidgetInfo[] = [];
    f.acroField.getWidgets().forEach((w, i) => {
      const ref = doc.context.getObjectRef(w.dict);
      const page = ref ? pageOf.get(ref.toString()) : undefined;
      if (page === undefined) return;
      const r = w.getRectangle();
      widgets.push({
        page,
        x: Math.min(r.x, r.x + r.width),
        y: Math.min(r.y, r.y + r.height),
        w: Math.abs(r.width),
        h: Math.abs(r.height),
        border: w.getBorderStyle()?.getWidth() ?? 0,
        bg: cssColor(w.getAppearanceCharacteristics()?.getBackgroundColor()),
        option: kind === 'radio' ? options[i] : undefined,
      });
    });
    const text = f instanceof PDFTextField ? f : null;
    const al = text?.getAlignment();
    out.push({
      name,
      kind,
      options,
      value,
      fontSize: fontSizeOf(f),
      align: al === TextAlignment.Center ? 'center' : al === TextAlignment.Right ? 'right' : 'left',
      multiline: text?.isMultiline() ?? false,
      widgets,
    });
  }
  return out;
}

/** Helvetica: height of ascender to descender per point, and ascender only (pdf-lib's metrics). */
const HEIGHT = 0.925;
const ASCENT = 0.718;

/**
 * The size pdf-lib picks for a value when the field's size is "auto" (0): the largest whole size,
 * from 4 up, at which the text fits the box (pdf-lib's computeFontSize, single line).
 * `measure(text, size)` gives the text width in points.
 */
export function autoFontSize(text: string, bw: number, bh: number, measure: (s: string, size: number) => number, multiline = false) {
  for (let size = 4; size < 500; size++) {
    if (!multiline && measure(text, size) >= bw) return Math.max(4, size - 1);
    if (HEIGHT * size * 1.2 > Math.abs(bh)) return Math.max(4, size - 1);
  }
  return 500;
}

export interface FieldMark {
  key: string;
  /** Box in unrotated page space, top-left origin, points. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** Cover what the file draws there now (the old value). */
  cover: string | null;
  text: string;
  size: number;
  align: FieldInfo['align'];
  multiline: boolean;
  /** Inner padding (border + 1), points. */
  pad: number;
  /** Baseline offset of a single line below the box centre, points. */
  drop: number;
}

/**
 * What the page should show for the changed fields of one page of the file: the new value at
 * each widget, laid out as pdf-lib lays it out when it saves.
 */
export function fieldMarks(
  fields: FieldInfo[],
  changes: Record<string, string>,
  page: number,
  box: { ox: number; oy: number; height: number },
  measure: (s: string, size: number) => number,
): FieldMark[] {
  const out: FieldMark[] = [];
  for (const f of fields) {
    const value = changes[f.name];
    if (value === undefined) continue;
    f.widgets.forEach((w, i) => {
      if (w.page !== page) return;
      const pad = w.border + 1;
      let text = value;
      let hadValue = f.value !== '' && f.value !== 'false';
      if (f.kind === 'checkbox') text = value === 'true' ? '✓' : '';
      if (f.kind === 'radio') {
        text = w.option === value ? '●' : '';
        hadValue = w.option === f.value;
      }
      if (f.kind === 'text' && !f.multiline) text = text.replace(/\s*\n\s*/g, ' ');
      const bw = w.w - pad * 2;
      const bh = w.h - pad * 2;
      const size = f.kind === 'checkbox' || f.kind === 'radio' ? Math.max(4, Math.min(w.w, w.h) * 0.8) : f.fontSize || autoFontSize(text, bw, bh, measure, f.multiline);
      out.push({
        key: `${f.name}:${i}`,
        x: w.x - box.ox,
        y: box.oy + box.height - (w.y + w.h),
        w: w.w,
        h: w.h,
        cover: hadValue ? (w.bg ?? '#ffffff') : null,
        text,
        size,
        align: f.kind === 'checkbox' || f.kind === 'radio' ? 'center' : f.align,
        multiline: f.multiline,
        pad,
        drop: (ASCENT * size) / 2,
      });
    });
  }
  return out;
}
