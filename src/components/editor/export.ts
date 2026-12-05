// Page export: Markdown as is, and Word (.docx) built from the Markdown with the `docx` library.
// Supported in Word: headings, paragraphs, bold, italic, inline code, bullet and numbered lists,
// checklists (☐/☑), quotes, code blocks, rules and simple tables. Links become their titles.

import { AlignmentType, BorderStyle, Document, LevelFormat, Packer, Paragraph, Table, TableCell, TableRow, TextRun, WidthType, type ParagraphChild } from 'docx';
import { LINK_RE } from './links';

/** `[[file:id|Title]]` → `Title`; `[text](url)` → `text`. */
export function plainLinks(text: string) {
  return text.replace(LINK_RE, (_m, _k, _id, label: string | undefined) => label || 'linked item').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1');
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

function tableFrom(lines: string[]): Table {
  const cells = (l: string) => l.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
  const rows = lines.filter((l, i) => !(i === 1 && /^\s*\|?\s*:?-{2,}/.test(l))).map(cells);
  const width = Math.max(...rows.map((r) => r.length));
  return new Table({
    width: { size: 100, type: WidthType.PERCENTAGE },
    rows: rows.map(
      (r, ri) =>
        new TableRow({
          children: Array.from({ length: width }, (_, ci) => new TableCell({ children: [new Paragraph({ children: runs(r[ci] ?? '', ri === 0 ? { bold: true } : {}) })] })),
        }),
    ),
  });
}

/** Markdown (the page body) to a Word document. */
export async function markdownToDocx(title: string, md: string): Promise<Uint8Array> {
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
    if (/^\s*\|.*\|\s*$/.test(line)) {
      const group: string[] = [];
      while (i < lines.length && /^\s*\|.*\|\s*$/.test(lines[i]!)) group.push(lines[i++]!);
      blocks.push(tableFrom(group));
      continue;
    }
    i++;
    if (!line.trim()) continue;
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
      while (i < lines.length && lines[i]!.trim() && !/^(#|>|\s*[-*+]\s|\s*\d+[.)]\s|```|~~~|\s*\|)/.test(lines[i]!)) text += ` ${lines[i++]!.trim()}`;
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
