// Draw text with full OpenType shaping (GSUB and GPOS) for scripts that need it, such as Thai.
//
// pdf-lib's drawText runs fontkit's layout for glyph substitution but then places every glyph by
// its plain advance width: the GPOS offsets are dropped, so a tone mark over an upper vowel
// (ที่) lands on the vowel, and a mark over a tall consonant (ป, ฝ) sticks out. Here each glyph
// is placed by its own text matrix at the position fontkit's layout gives, so the page shows
// what a shaping text engine shows. The original string is kept as /ActualText for copy and search.
//
// Glyph ids are those of the font file; the font must be embedded without subsetting (pdf-lib
// then writes glyph ids as CIDs, Identity-H).

import type { Font as FkFont } from '@pdf-lib/fontkit';
import {
  PDFHexString, PDFName, PDFOperator, PDFOperatorNames, beginText, endText, popGraphicsState, pushGraphicsState, setFillingRgbColor, setFontAndSize, setTextMatrix, showText, type PDFFont, type PDFPage,
} from 'pdf-lib';

const TONE = /[่-๋]/;

/**
 * Thai SARA AM (ำ) is a nikhahit (ํ) and a sara aa (า). Shaping engines split it and move the
 * nikhahit before any tone mark of the same cluster, so the tone mark stacks on top of it (น้ำ).
 * fontkit's default shaper does not, which puts the nikhahit above the tone mark.
 */
export function thaiReorder(s: string) {
  if (!s.includes('ำ')) return s;
  const out: string[] = [];
  for (const ch of s) {
    if (ch !== 'ำ') {
      out.push(ch);
      continue;
    }
    let i = out.length;
    while (i > 0 && TONE.test(out[i - 1]!)) i--;
    out.splice(i, 0, 'ํ');
    out.push('า');
  }
  return out.join('');
}

export interface PlacedGlyph {
  id: number;
  /** Pen position plus offset, in font units from the start of the line. */
  x: number;
  y: number;
}

/** Glyph ids and positions of one line, in font units. */
export function shapeLine(font: FkFont, text: string): { glyphs: PlacedGlyph[]; advance: number } {
  const run = font.layout(thaiReorder(text));
  const glyphs: PlacedGlyph[] = [];
  let x = 0;
  let y = 0;
  run.glyphs.forEach((g, i) => {
    const p = run.positions[i]!;
    glyphs.push({ id: g.id, x: x + p.xOffset, y: y + p.yOffset });
    x += p.xAdvance;
    y += p.yAdvance;
  });
  return { glyphs, advance: x };
}

const hex4 = (n: number) => n.toString(16).padStart(4, '0');

/**
 * Draw one line of shaped text with its baseline start at (x, y) in PDF user space, rotated
 * `deg` degrees counter-clockwise around that point (pdf-lib's `rotate` convention).
 */
export function drawShapedLine(
  page: PDFPage,
  pdfFont: PDFFont,
  font: FkFont,
  text: string,
  o: { x: number; y: number; size: number; color: [number, number, number]; deg: number },
) {
  const { glyphs } = shapeLine(font, text);
  if (!glyphs.length) return;
  const s = o.size / font.unitsPerEm;
  const rad = (o.deg * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  const key = page.node.newFontDictionary(pdfFont.name, pdfFont.ref);
  // pdf-lib's operator type leaves out dictionaries, but they serialize inline as BDC needs.
  const actual = page.doc.context.obj({ ActualText: PDFHexString.fromText(text) }) as unknown as PDFName;
  const ops: PDFOperator[] = [
    pushGraphicsState(),
    PDFOperator.of(PDFOperatorNames.BeginMarkedContentSequence, [PDFName.of('Span'), actual]),
    beginText(),
    setFontAndSize(key, o.size),
    setFillingRgbColor(...o.color),
  ];
  for (const g of glyphs) {
    const gx = g.x * s;
    const gy = g.y * s;
    ops.push(setTextMatrix(cos, sin, -sin, cos, o.x + gx * cos - gy * sin, o.y + gx * sin + gy * cos), showText(PDFHexString.of(hex4(g.id))));
  }
  ops.push(endText(), PDFOperator.of(PDFOperatorNames.EndMarkedContent), popGraphicsState());
  page.pushOperators(...ops);
}
