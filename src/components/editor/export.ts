// Page export: Markdown as is, and Word (.docx) built from the Markdown with the `docx` library.
// Supported in Word: headings, paragraphs, bold, italic, inline code, bullet and numbered lists,
// checklists (☐/☑), quotes, code blocks, rules, images and tables. Links become their titles.
//
// Images: a line that is only a link to an image document (`[[file:id|Photo]]`, what a pasted
// screenshot becomes) or a Markdown image (`![alt](src)`) is embedded. Bytes come from the vault
// through the `dossier://` protocol, in memory; other files stay as their title.
// Tables: Markdown pipe tables and Markdoc `{% table %}` blocks become Word tables with a
// repeating bold header row, borders, the column alignment from `:--:` and widths from the content.

import { AlignmentType, BorderStyle, Document, ImageRun, LevelFormat, Packer, Paragraph, ShadingType, Table, TableCell, TableRow, TextRun, WidthType, type ParagraphChild } from 'docx';
import { fileUrl } from '@/lib/api';
import { LINK_RE } from './links';

/** `[[file:id|Title]]` → `Title`; `[text](url)` → `text`. */
export function plainLinks(text: string) {
  return text.replace(LINK_RE, (_m, _k, _id, label: string | undefined) => label || 'linked item').replace(/!?\[([^\]]*)\]\([^)]+\)/g, '$1');
}

/** Inline Markdown to runs: **bold**, *italic* / _italic_, `code`, ~~strike~~. */
function runs(text: string, base: { bold?: boolean; italics?: boolean } = {}): TextRun[] {
  const out: TextRun[] = [];
  const re = /(\*\*[^*]+\*\*|__[^_]+__|\*[^*\s][^*]*\*|_[^_\s][^_]*_|`[^`]+`|~~[^~]+~~)/g;
  let last = 0;
  const src = plainLinks(text);
  for (const m of src.matchAll(re)) {
    if (m.index! > last) out.push(new TextRun({ text: src.slice(last, m.index), ...base }));
    const tok = m[0];
    if (tok.startsWith('**') || tok.startsWith('__')) out.push(new TextRun({ text: tok.slice(2, -2), bold: true, italics: base.italics }));
    else if (tok.startsWith('`')) out.push(new TextRun({ text: tok.slice(1, -1), font: 'Consolas', size: 20, ...base }));
    else if (tok.startsWith('~~')) out.push(new TextRun({ text: tok.slice(2, -2), strike: true, ...base }));
    else out.push(new TextRun({ text: tok.slice(1, -1), italics: true, bold: base.bold }));
    last = m.index! + tok.length;
  }
  if (last < src.length) out.push(new TextRun({ text: src.slice(last), ...base }));
  return out;
}

// ---- Tables ----

/** Text width of A4 with Word's default 1 inch margins, in twips. */
const TEXT_TWIPS = 9026;
type Align = (typeof AlignmentType)[keyof typeof AlignmentType];
const BORDER = { style: BorderStyle.SINGLE, size: 4, color: 'B8BEC8' };

/** Column widths in twips from the longest cell text (clamped, so one long cell cannot squeeze the rest). */
export function columnWidths(rows: string[][], total = TEXT_TWIPS): number[] {
  const cols = Math.max(1, ...rows.map((r) => r.length));
  const weight = Array.from({ length: cols }, (_, c) => Math.min(40, Math.max(4, ...rows.map((r) => plainLinks(r[c] ?? '').length))));
  const sum = weight.reduce((a, b) => a + b, 0);
  const widths = weight.map((w) => Math.floor((w / sum) * total));
  widths[cols - 1]! += total - widths.reduce((a, b) => a + b, 0);
  return widths;
}

function wordTable(rows: string[][], aligns: Align[] = []): Table {
  const width = Math.max(1, ...rows.map((r) => r.length));
  const widths = columnWidths(rows);
  return new Table({
    width: { size: TEXT_TWIPS, type: WidthType.DXA },
    columnWidths: widths,
    borders: { top: BORDER, bottom: BORDER, left: BORDER, right: BORDER, insideHorizontal: BORDER, insideVertical: BORDER },
    rows: rows.map(
      (r, ri) =>
        new TableRow({
          tableHeader: ri === 0,
          children: Array.from(
            { length: width },
            (_, ci) =>
              new TableCell({
                width: { size: widths[ci]!, type: WidthType.DXA },
                margins: { top: 40, bottom: 40, left: 80, right: 80 },
                shading: ri === 0 ? { type: ShadingType.CLEAR, color: 'auto', fill: 'F3F1EC' } : undefined,
                children: [new Paragraph({ alignment: aligns[ci], children: runs(r[ci] ?? '', ri === 0 ? { bold: true } : {}) })],
              }),
          ),
        }),
    ),
  });
}

/** A Markdown pipe table; the `|---|:--:|` row sets the alignment. */
function pipeTable(lines: string[]): Table {
  const cells = (l: string) => l.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
  const isSep = (l: string) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(l);
  const sep = lines.length > 1 && isSep(lines[1]!) ? cells(lines[1]!) : [];
  const aligns = sep.map((s) => (s.startsWith(':') && s.endsWith(':') ? AlignmentType.CENTER : s.endsWith(':') ? AlignmentType.RIGHT : AlignmentType.LEFT));
  return wordTable(lines.filter((l, i) => !(i === 1 && isSep(l))).map(cells), aligns);
}

/** A Markdoc table: rows split by `---`, cells are `* text` list items; the first row is the header. */
function markdocTable(lines: string[]): Table {
  const rows: string[][] = [[]];
  for (const l of lines) {
    if (/^\s*-{3,}\s*$/.test(l)) rows.push([]);
    else {
      const cell = /^\s*[*-]\s+(.*)$/.exec(l);
      if (cell) rows[rows.length - 1]!.push(cell[1]!);
      else if (l.trim() && rows[rows.length - 1]!.length) rows[rows.length - 1]![rows[rows.length - 1]!.length - 1] += ` ${l.trim()}`;
    }
  }
  return wordTable(rows.filter((r) => r.length));
}

// ---- Images ----

export type DocxImage = { data: Uint8Array; type: 'png' | 'jpg' | 'gif' | 'bmp'; width: number; height: number };
/** Image bytes for a vault document id or a Markdown image source; null keeps the text. */
export type ImageSource = (ref: { id?: string; src?: string }) => Promise<DocxImage | null>;

/** Type and pixel size from the file header (PNG, JPEG, GIF, BMP). */
export function sniffImage(b: Uint8Array): Omit<DocxImage, 'data'> | null {
  const u16be = (i: number) => (b[i]! << 8) | b[i + 1]!;
  const u32le = (i: number) => (b[i]! | (b[i + 1]! << 8) | (b[i + 2]! << 16) | (b[i + 3]! << 24)) >>> 0;
  if (b.length > 24 && b[0] === 0x89 && b[1] === 0x50 && b[2] === 0x4e && b[3] === 0x47) return { type: 'png', width: (u16be(16) << 16) | u16be(18), height: (u16be(20) << 16) | u16be(22) };
  if (b.length > 10 && b[0] === 0x47 && b[1] === 0x49 && b[2] === 0x46) return { type: 'gif', width: b[6]! | (b[7]! << 8), height: b[8]! | (b[9]! << 8) };
  if (b.length > 26 && b[0] === 0x42 && b[1] === 0x4d) return { type: 'bmp', width: u32le(18), height: Math.abs(u32le(22) | 0) };
  if (b.length > 4 && b[0] === 0xff && b[1] === 0xd8) {
    let i = 2;
    while (i + 9 < b.length) {
      if (b[i] !== 0xff) {
        i++;
        continue;
      }
      const m = b[i + 1]!;
      if (m >= 0xc0 && m <= 0xcf && m !== 0xc4 && m !== 0xc8 && m !== 0xcc) return { type: 'jpg', height: u16be(i + 5), width: u16be(i + 7) };
      i += 2 + u16be(i + 2);
    }
  }
  return null;
}

/** Any image the WebView can decode (WebP, for example), redrawn as PNG. */
async function toPng(bytes: Uint8Array, mime: string): Promise<DocxImage | null> {
  if (typeof createImageBitmap !== 'function' || typeof OffscreenCanvas !== 'function') return null;
  try {
    const bmp = await createImageBitmap(new Blob([bytes as BlobPart], { type: mime }));
    const canvas = new OffscreenCanvas(bmp.width, bmp.height);
    canvas.getContext('2d')!.drawImage(bmp, 0, 0);
    const png = new Uint8Array(await (await canvas.convertToBlob({ type: 'image/png' })).arrayBuffer());
    return { data: png, type: 'png', width: bmp.width, height: bmp.height };
  } catch {
    return null;
  }
}

/** Fetch an image in memory: the original if Word can show it, else a decoded copy, else the JPEG view (HEIC). */
async function fetchImage(url: string, viewUrl?: string): Promise<DocxImage | null> {
  const res = await fetch(url);
  if (!res.ok) return null;
  const mime = res.headers.get('content-type') ?? '';
  const bytes = new Uint8Array(await res.arrayBuffer());
  const known = sniffImage(bytes);
  if (known) return { ...known, data: bytes };
  if (!mime.startsWith('image/')) return null;
  return (await toPng(bytes, mime)) ?? (viewUrl ? fetchImage(viewUrl) : null);
}

/** The app's image source: vault documents by id, and `dossier.localhost` or `data:` image URLs. */
export const vaultImages: ImageSource = async ({ id, src }) => {
  try {
    if (id) return await fetchImage(fileUrl(id, 'file'), fileUrl(id, 'view'));
    if (src && /^(data:image\/|https?:\/\/dossier\.localhost\/)/.test(src)) return await fetchImage(src);
  } catch {
    // An image that cannot be read stays as its title.
  }
  return null;
};

/** Fit inside the text width (6.25 in at 96 px/in) and at most 8 inches tall. */
function imageRun(img: DocxImage, alt: string) {
  const scale = Math.min(1, 600 / img.width, 768 / img.height);
  return new ImageRun({
    type: img.type,
    data: img.data,
    transformation: { width: Math.max(1, Math.round(img.width * scale)), height: Math.max(1, Math.round(img.height * scale)) },
    altText: { name: alt || 'Image', description: alt, title: alt },
  });
}

/** `[[file:id|T]]` alone on a line, or `![alt](src)` alone on a line. */
function imageRef(line: string): { id?: string; src?: string; alt: string } | null {
  const t = line.trim();
  const link = /^\[\[file:([^|\]\s]+)(?:\|([^\]\n]*))?\]\]$/.exec(t);
  if (link) return { id: link[1]!, alt: link[2] ?? '' };
  const md = /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)$/.exec(t);
  if (md) {
    const id = /^https?:\/\/dossier\.localhost\/doc\/([^/]+)\//.exec(md[2]!)?.[1];
    return id ? { id: decodeURIComponent(id), alt: md[1]! } : { src: md[2]!, alt: md[1]! };
  }
  return null;
}

// ---- Document ----

/** Markdown (the page body) to a Word document. `images` resolves embedded images (default: the vault). */
export async function markdownToDocx(title: string, md: string, images: ImageSource = vaultImages): Promise<Uint8Array> {
  const blocks: (Paragraph | Table)[] = [new Paragraph({ heading: 'Title', children: [new TextRun({ text: title })] })];
  const lines = md.replace(/\r/g, '').split('\n');
  let i = 0;
  while (i < lines.length) {
    const line = lines[i]!;
    const fence = /^(```|~~~)/.exec(line);
    if (fence) {
      i++;
      while (i < lines.length && !lines[i]!.startsWith(fence[1]!)) {
        blocks.push(new Paragraph({ children: [new TextRun({ text: lines[i]!, font: 'Consolas', size: 20 })], shading: { fill: 'F3F1EC' } }));
        i++;
      }
      i++;
      continue;
    }
    if (/^\s*\{%\s*table\s*%\}\s*$/.test(line)) {
      const group: string[] = [];
      i++;
      while (i < lines.length && !/^\s*\{%\s*\/table\s*%\}\s*$/.test(lines[i]!)) group.push(lines[i++]!);
      i++;
      blocks.push(markdocTable(group));
      continue;
    }
    if (/^\s*\|.*\|\s*$/.test(line)) {
      const group: string[] = [];
      while (i < lines.length && /^\s*\|.*\|\s*$/.test(lines[i]!)) group.push(lines[i++]!);
      blocks.push(pipeTable(group));
      continue;
    }
    i++;
    if (!line.trim()) continue;
    const ref = imageRef(line);
    if (ref) {
      const img = await images(ref);
      if (img) {
        blocks.push(new Paragraph({ spacing: { after: 120 }, children: [imageRun(img, ref.alt)] }));
        continue;
      }
    }
    const h = /^(#{1,6})\s+(.*)$/.exec(line);
    const task = /^(\s*)[-*+]\s+\[( |x|X)\]\s+(.*)$/.exec(line);
    const bullet = /^(\s*)[-*+]\s+(.*)$/.exec(line);
    const num = /^(\s*)\d+[.)]\s+(.*)$/.exec(line);
    const level = (indent: string) => Math.min(3, Math.floor(indent.replace(/\t/g, '  ').length / 2));
    if (h) blocks.push(new Paragraph({ heading: (['Heading1', 'Heading2', 'Heading3', 'Heading4', 'Heading5', 'Heading6'] as const)[h[1]!.length - 1], children: runs(h[2]!) }));
    else if (/^(-{3,}|\*{3,}|_{3,})\s*$/.test(line)) blocks.push(new Paragraph({ border: { bottom: { style: BorderStyle.SINGLE, size: 6, color: 'C9CED6', space: 1 } }, children: [] }));
    else if (task) blocks.push(new Paragraph({ indent: { left: 360 * (level(task[1]!) + 1) }, children: [new TextRun({ text: task[2] === ' ' ? '☐ ' : '☑ ' }), ...runs(task[3]!)] }));
    else if (bullet) blocks.push(new Paragraph({ bullet: { level: level(bullet[1]!) }, children: runs(bullet[2]!) }));
    else if (num) blocks.push(new Paragraph({ numbering: { reference: 'numbers', level: level(num[1]!) }, children: runs(num[2]!) }));
    else if (line.startsWith('>')) blocks.push(new Paragraph({ indent: { left: 400 }, border: { left: { style: BorderStyle.SINGLE, size: 12, color: '888888', space: 8 } }, children: runs(line.replace(/^>\s?/, ''), { italics: true }) }));
    else {
      // Join the lines of one paragraph.
      let text = line;
      while (i < lines.length && lines[i]!.trim() && !imageRef(lines[i]!) && !/^(#|>|\s*[-*+]\s|\s*\d+[.)]\s|```|~~~|\s*\||\s*\{%)/.test(lines[i]!)) text += ` ${lines[i++]!.trim()}`;
      blocks.push(new Paragraph({ children: runs(text) as ParagraphChild[], spacing: { after: 120 } }));
    }
  }
  const doc = new Document({
    styles: { default: { document: { run: { font: 'Calibri', size: 22 } } } },
    numbering: {
      config: [
        {
          reference: 'numbers',
          levels: [0, 1, 2, 3].map((l) => ({ level: l, format: LevelFormat.DECIMAL, text: `%${l + 1}.`, alignment: AlignmentType.START, style: { paragraph: { indent: { left: 720 * (l + 1), hanging: 360 } } } })),
        },
      ],
    },
    sections: [{ children: blocks }],
  });
  const blob = await Packer.toBlob(doc);
  return new Uint8Array(await blob.arrayBuffer());
}

/** A file name without characters Windows refuses. */
export function safeFileName(s: string) {
  return (s.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '_').trim() || 'Untitled').slice(0, 80);
}
