// pdf.js helpers: open sources, render a page canvas (unrotated), and rasterize for redaction.

import * as pdfjs from 'pdfjs-dist';
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import { fileUrl } from '@/lib/api';
import type { Asset, PageItem, Rotation } from './model';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

export interface Source {
  bytes: Uint8Array;
  doc: pdfjs.PDFDocumentProxy;
}

/** pdf.js transfers the buffer it is given: always pass a copy and keep our own bytes. */
export async function openPdf(bytes: Uint8Array): Promise<Source> {
  const doc = await pdfjs.getDocument({ data: bytes.slice() }).promise;
  return { bytes, doc };
}

export async function fetchBytes(url: string) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(res.status === 423 ? 'The vault is locked.' : 'The file could not be read.');
  return new Uint8Array(await res.arrayBuffer());
}

/** Page items for every page of a source, with the source's own rotation. */
export async function pagesOf(srcId: string, src: Source, key: () => string): Promise<PageItem[]> {
  const out: PageItem[] = [];
  for (let i = 0; i < src.doc.numPages; i++) {
    const p = await src.doc.getPage(i + 1);
    const [x0, y0, x1, y1] = p.view as [number, number, number, number];
    out.push({ key: key(), src: { kind: 'pdf', srcId, index: i }, rotation: (((p.rotate % 360) + 360) % 360) as Rotation, width: x1 - x0, height: y1 - y0, ox: x0, oy: y0 });
  }
  return out;
}

/** Render a source page unrotated into a canvas, `scale` px per point. */
export async function renderInto(canvas: HTMLCanvasElement, src: Source, index: number, scale: number) {
  const page = await src.doc.getPage(index + 1);
  const vp = page.getViewport({ scale, rotation: 0 });
  canvas.width = Math.max(1, Math.floor(vp.width));
  canvas.height = Math.max(1, Math.floor(vp.height));
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.fillStyle = 'white';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  await page.render({ canvas, canvasContext: ctx, viewport: vp }).promise;
}

/** Decode an image asset into a bitmap for canvas drawing. */
export async function bitmapOf(a: Asset) {
  return createImageBitmap(new Blob([a.bytes.slice()], { type: a.mime }));
}

/** Read width and height of an image file. */
export async function imageAsset(bytes: Uint8Array, mime: string): Promise<Asset> {
  const m: Asset['mime'] = mime === 'image/png' ? 'image/png' : 'image/jpeg';
  const bmp = await createImageBitmap(new Blob([bytes.slice()], { type: m }));
  const a = { bytes, mime: m, w: bmp.width, h: bmp.height };
  bmp.close();
  return a;
}

/** Bytes of a vault document as an image pdf-lib can embed (PNG or JPEG). */
export async function vaultImage(id: string, ext: string): Promise<Asset> {
  if (ext === 'png') return imageAsset(await fetchBytes(fileUrl(id, 'file')), 'image/png');
  if (ext === 'jpg' || ext === 'jpeg') return imageAsset(await fetchBytes(fileUrl(id, 'file')), 'image/jpeg');
  // Other formats (HEIC, TIFF, WebP...): the vault keeps a JPEG view, or re-encode in the browser.
  const res = await fetch(fileUrl(id, ['webp', 'gif', 'bmp'].includes(ext) ? 'file' : 'view'));
  const blob = await res.blob();
  const bmp = await createImageBitmap(blob);
  const c = document.createElement('canvas');
  c.width = bmp.width;
  c.height = bmp.height;
  c.getContext('2d')?.drawImage(bmp, 0, 0);
  bmp.close();
  const jpeg = await new Promise<Blob>((ok, bad) => c.toBlob((b) => (b ? ok(b) : bad(new Error('image encode failed'))), 'image/jpeg', 0.9));
  return imageAsset(new Uint8Array(await jpeg.arrayBuffer()), 'image/jpeg');
}

/**
 * A page as a JPEG at about 2x (144 dpi), unrotated, with black boxes burned in.
 * Used for redaction: the result has no text layer left.
 */
export async function rasterize(page: PageItem, render: (c: HTMLCanvasElement, scale: number) => Promise<void>, boxes: { x: number; y: number; w: number; h: number }[]) {
  const scale = 2;
  const c = document.createElement('canvas');
  await render(c, scale);
  const ctx = c.getContext('2d');
  if (!ctx) throw new Error('canvas unavailable');
  ctx.fillStyle = '#000';
  for (const b of boxes) ctx.fillRect(Math.floor(b.x * scale), Math.floor(b.y * scale), Math.ceil(b.w * scale) + 1, Math.ceil(b.h * scale) + 1);
  const blob = await new Promise<Blob>((ok, bad) => c.toBlob((b) => (b ? ok(b) : bad(new Error('raster failed'))), 'image/jpeg', 0.88));
  void page;
  return new Uint8Array(await blob.arrayBuffer());
}
