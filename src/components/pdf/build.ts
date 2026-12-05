// Build the saved PDF with pdf-lib: page order and rotation, inserted pages, annotations,
// form values and redactions (redacted pages are rasterized, so no hidden text survives).

import fontkit from '@pdf-lib/fontkit';
import { PDFCheckBox, PDFDocument, PDFDropdown, PDFOptionList, PDFRadioGroup, PDFTextField, StandardFonts, degrees, rgb, type PDFFont, type PDFImage, type PDFPage } from 'pdf-lib';
import { thaiFontUrl } from '@/lib/api';
import type { FieldInfo } from './fields';
import { drawShapedLine } from './shape';
import { HIGHLIGHT, hexToRgb01, rotVec, type Annotation, type Asset, type EditorState, type FontFamily, type PageItem } from './model';
import { fetchBytes, openPdf, rasterize, renderInto, type Source } from './render';

export { readFields, type FieldInfo } from './fields';

let fontCache: Uint8Array | null = null;
async function thaiFontBytes() {
  if (!fontCache) fontCache = await fetchBytes(thaiFontUrl);
  return fontCache;
}

export interface BuildInput {
  state: EditorState;
  sources: Map<string, Source>;
  assets: Map<string, Asset>;
  /** Form values that differ from the file. */
  formChanges: Record<string, string>;
  fields: FieldInfo[];
  flatten: boolean;
  /** Render a page unrotated into a canvas (for redaction). */
  renderPage(p: PageItem, canvas: HTMLCanvasElement, scale: number): Promise<void>;
}

/** The PDF base font for each family (WinAnsi text only). */
const STANDARD: Record<FontFamily, StandardFonts> = { sans: StandardFonts.Helvetica, serif: StandardFonts.TimesRoman, mono: StandardFonts.Courier };

/** Text that the base fonts (WinAnsi) can draw. Anything else needs the embedded Thai/Latin font. */
const latin = (s: string) => /^[\x20-\x7e\xa0-\xff\n]*$/.test(s);

class Drawer {
  private font: PDFFont | null = null;
  /** The same font file, parsed for shaping (null when it could not be embedded). */
  private shaper: ReturnType<typeof fontkit.create> | null = null;
  private base = new Map<FontFamily, PDFFont>();
  private images = new Map<string, PDFImage>();
  constructor(
    private doc: PDFDocument,
    private assets: Map<string, Asset>,
  ) {}

  private async getFont(text: string, family: FontFamily = 'sans') {
    if (latin(text)) {
      let f = this.base.get(family);
      if (!f) {
        f = await this.doc.embedFont(STANDARD[family]);
        this.base.set(family, f);
      }
      return f;
    }
    if (!this.font) {
      try {
        // Not subset: pdf-lib's fontkit subsetting drops glyphs (saved text showed only some letters).
        const bytes = await thaiFontBytes();
        this.font = await this.doc.embedFont(bytes, { subset: false });
        this.shaper = fontkit.create(bytes);
      } catch {
        this.font = await this.doc.embedFont(StandardFonts.Helvetica);
      }
    }
    return this.font;
  }

  async image(id: string) {
    const hit = this.images.get(id);
    if (hit) return hit;
    const a = this.assets.get(id);
    if (!a) throw new Error('an image is missing');
    const img = a.mime === 'image/png' ? await this.doc.embedPng(a.bytes) : await this.doc.embedJpg(a.bytes);
    this.images.set(id, img);
    return img;
  }

  /** Draw annotations on a page whose unrotated box starts at (ox, oy) and is H points high. */
  async draw(page: PDFPage, item: PageItem, annots: Annotation[], ox: number, oy: number) {
    const H = item.height;
    const pt = (x: number, y: number) => ({ x: ox + x, y: oy + H - y });
    const at = (a: Annotation, lx: number, ly: number) => {
      const [vx, vy] = rotVec([lx, ly], a.rot);
      return pt(a.x + vx, a.y + vy);
    };
    for (const a of annots) {
      const [r, g, b] = hexToRgb01(a.color);
      const color = rgb(r, g, b);
      switch (a.kind) {
        case 'highlight': {
          const [hr, hg, hb] = hexToRgb01(a.color || HIGHLIGHT);
          page.drawRectangle({ ...pt(a.x, a.y + a.h), width: a.w, height: a.h, color: rgb(hr, hg, hb), opacity: 0.35 });
          break;
        }
        case 'rect':
          page.drawRectangle({ ...pt(a.x, a.y + a.h), width: a.w, height: a.h, borderColor: color, borderWidth: a.strokeWidth ?? 1.5 });
          break;
        case 'redact':
          page.drawRectangle({ ...pt(a.x, a.y + a.h), width: a.w, height: a.h, color: rgb(0, 0, 0) });
          break;
        case 'ink': {
          const pts = a.points ?? [];
          if (pts.length < 2) break;
          const path = pts.map(([x, y], i) => `${i ? 'L' : 'M'} ${x.toFixed(2)} ${y.toFixed(2)}`).join(' ');
          page.drawSvgPath(path, { x: ox, y: oy + H, borderColor: color, borderWidth: a.strokeWidth ?? 2 });
          break;
        }
        case 'text': {
          const font = await this.getFont(a.text ?? '', a.font);
          const size = a.fontSize ?? 12;
          const lines = (a.text ?? '').split('\n');
          const shaper = font === this.font ? this.shaper : null;
          lines.forEach((line, i) => {
            if (!line) return;
            const o = at(a, 3, 3 + size * 0.86 + i * size * 1.25);
            // Thai and other complex scripts: glyphs placed by fontkit's GSUB/GPOS layout.
            if (shaper) drawShapedLine(page, font, shaper, line, { ...o, size, color: [r, g, b], deg: -a.rot });
            else page.drawText(line, { ...o, size, font, color, rotate: degrees(-a.rot) });
          });
          if (a.border) page.drawRectangle({ ...at(a, 0, a.h), width: a.w, height: a.h, borderColor: color, borderWidth: 1.5, rotate: degrees(-a.rot) });
          break;
        }
        case 'image': {
          if (!a.assetId) break;
          const img = await this.image(a.assetId);
          page.drawImage(img, { ...at(a, 0, a.h), width: a.w, height: a.h, rotate: degrees(-a.rot) });
          break;
        }
      }
    }
  }
}

function applyForm(doc: PDFDocument, changes: Record<string, string>) {
  const form = doc.getForm();
  for (const [name, value] of Object.entries(changes)) {
    try {
      const f = form.getField(name);
      if (f instanceof PDFTextField) f.setText(value);
      else if (f instanceof PDFCheckBox) (value === 'true' ? f.check() : f.uncheck());
      else if (f instanceof PDFDropdown && value) f.select(value);
      else if (f instanceof PDFOptionList && value) f.select(value);
      else if (f instanceof PDFRadioGroup && value) f.select(value);
    } catch {
      // A value the field does not accept (for example a missing option) is skipped.
    }
  }
}

/** True when the page list is the main file's pages, in order, with nothing burned in. */
function unchangedStructure(input: BuildInput) {
  const main = input.sources.get('main');
  if (!main) return false;
  const { pages, annots } = input.state;
  return (
    pages.length === main.doc.numPages &&
    pages.every((p, i) => p.src.kind === 'pdf' && p.src.srcId === 'main' && p.src.index === i) &&
    !annots.some((a) => a.kind === 'redact') &&
    !input.flatten
  );
}

export async function buildPdf(input: BuildInput): Promise<Uint8Array> {
  const main = input.sources.get('main');
  if (!main) throw new Error('the document is not loaded');
  const mainLib = await PDFDocument.load(main.bytes, { ignoreEncryption: true });
  mainLib.registerFontkit(fontkit);
  const byPage = (key: string) => input.state.annots.filter((a) => a.pageKey === key);

  if (Object.keys(input.formChanges).length) {
    applyForm(mainLib, input.formChanges);
    // Thai and other scripts in field values need a font that has them; Latin values use the chosen base font.
    try {
      const family = input.state.formFont ?? 'sans';
      if (!Object.values(input.formChanges).every(latin)) mainLib.getForm().updateFieldAppearances(await mainLib.embedFont(await thaiFontBytes(), { subset: false }));
      else if (family !== 'sans') mainLib.getForm().updateFieldAppearances(await mainLib.embedFont(STANDARD[family]));
    } catch {
      /* keep the default appearances */
    }
  }

  // Same pages in the same order: edit the file in place, so form fields stay editable.
  if (unchangedStructure(input)) {
    const drawer = new Drawer(mainLib, input.assets);
    const libPages = mainLib.getPages();
    for (let i = 0; i < input.state.pages.length; i++) {
      const item = input.state.pages[i]!;
      const page = libPages[i]!;
      page.setRotation(degrees(item.rotation));
      await drawer.draw(page, item, byPage(item.key), item.ox, item.oy);
    }
    return mainLib.save();
  }

  // Anything else: a fresh file that holds only what is shown, so deleted and redacted content is gone.
  if (mainLib.getForm().getFields().length) mainLib.getForm().flatten();
  // A redacted page is rasterized from a render. For pages of the main file with filled-in
  // values, render the flattened file, so the new values are in the image as on screen.
  let flatMain: Promise<Source> | null = null;
  const renderForRaster = async (item: PageItem, c: HTMLCanvasElement, scale: number) => {
    if (item.src.kind === 'pdf' && item.src.srcId === 'main' && Object.keys(input.formChanges).length) {
      flatMain ??= mainLib.save().then(openPdf);
      return renderInto(c, await flatMain, item.src.index, scale);
    }
    return input.renderPage(item, c, scale);
  };
  const out = await PDFDocument.create();
  out.registerFontkit(fontkit);
  const drawer = new Drawer(out, input.assets);
  const libs = new Map<string, PDFDocument>([['main', mainLib]]);
  const lib = async (id: string) => {
    let d = libs.get(id);
    if (!d) {
      const s = input.sources.get(id);
      if (!s) throw new Error('a source document is missing');
      d = await PDFDocument.load(s.bytes, { ignoreEncryption: true });
      libs.set(id, d);
    }
    return d;
  };

  for (const item of input.state.pages) {
    const annots = byPage(item.key);
    const redactions = annots.filter((a) => a.kind === 'redact');
    let page: PDFPage;
    let ox = item.ox;
    let oy = item.oy;
    if (redactions.length) {
      const jpeg = await rasterize(item, (c, scale) => renderForRaster(item, c, scale), redactions);
      const img = await out.embedJpg(jpeg);
      page = out.addPage([item.width, item.height]);
      page.drawImage(img, { x: 0, y: 0, width: item.width, height: item.height });
      ox = 0;
      oy = 0;
    } else if (item.src.kind === 'pdf') {
      const [copied] = await out.copyPages(await lib(item.src.srcId), [item.src.index]);
      page = out.addPage(copied);
    } else if (item.src.kind === 'image') {
      page = out.addPage([item.width, item.height]);
      page.drawImage(await drawer.image(item.src.assetId), { x: 0, y: 0, width: item.width, height: item.height });
      ox = 0;
      oy = 0;
    } else {
      page = out.addPage([item.width, item.height]);
      ox = 0;
      oy = 0;
    }
    page.setRotation(degrees(item.rotation));
    await drawer.draw(page, item, annots.filter((a) => a.kind !== 'redact'), ox, oy);
  }
  return out.save();
}

/** A PDF with only some pages (for "extract" and "split"), built the same way. */
export async function buildSubset(input: BuildInput, keys: Set<string>) {
  const state = { ...input.state, pages: input.state.pages.filter((p) => keys.has(p.key)) };
  return buildPdf({ ...input, state, flatten: true });
}

/** A short description of the edits, stored with the old version. */
export function describeEdits(before: EditorState, after: EditorState, formChanges: number) {
  const parts: string[] = [];
  const kinds = (k: Annotation['kind']) => after.annots.filter((a) => a.kind === k).length;
  if (before.pages.length !== after.pages.length) parts.push(`${after.pages.length} pages (was ${before.pages.length})`);
  else if (before.pages.some((p, i) => p.key !== after.pages[i]?.key)) parts.push('pages reordered');
  const rotated = after.pages.filter((p) => before.pages.find((b) => b.key === p.key)?.rotation !== p.rotation).length;
  if (rotated) parts.push(`${rotated} rotated`);
  for (const [k, label] of [['text', 'text'], ['highlight', 'highlight'], ['rect', 'box'], ['ink', 'drawing'], ['image', 'image'], ['redact', 'redaction']] as const) {
    const n = kinds(k);
    if (n) parts.push(`${n} ${label}${n === 1 ? '' : 's'}`);
  }
  if (formChanges) parts.push(`${formChanges} form field${formChanges === 1 ? '' : 's'} filled`);
  return `PDF editor: ${parts.join(', ') || 'saved'}`;
}
