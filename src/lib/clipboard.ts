// Clipboard helpers shared by the page editor and the global paste handler.
//
// Inside Dossier, "Copy link" puts `[[file:id|title]]` or `[[page:id|title]]` on the clipboard
// (plain text, so it also pastes into other apps), plus a custom MIME type that marks it as ours.

import { api, type DocSummary, type PageSummary } from './api';

export const DOSSIER_MIME = 'web application/x-dossier-link';

export function linkText(kind: 'file' | 'page', id: string, title: string) {
  return `[[${kind}:${id}|${title.replace(/[\]|]/g, ' ').trim()}]]`;
}

/** Copy a link to a document or page. Plain text works everywhere; Dossier pastes it as a chip. */
export async function copyLink(kind: 'file' | 'page', item: DocSummary | PageSummary) {
  await navigator.clipboard.writeText(linkText(kind, item.id, item.title));
}

/** Links pasted as text: `[[file:..]]` / `[[page:..]]`. */
export function parseLinks(text: string): { kind: 'file' | 'page'; id: string; title: string }[] {
  const out: { kind: 'file' | 'page'; id: string; title: string }[] = [];
  for (const m of text.matchAll(/\[\[(file|page):([^|\]\s]+)(?:\|([^\]]*))?\]\]/g)) out.push({ kind: m[1] as 'file' | 'page', id: m[2]!, title: m[3] ?? '' });
  return out;
}

const EXT: Record<string, string> = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/gif': 'gif', 'image/bmp': 'bmp', 'application/pdf': 'pdf' };

/** Files on a paste or drop event: files copied in Explorer, or a screenshot as an image. */
export function clipboardFiles(data: DataTransfer | null): File[] {
  if (!data) return [];
  const files = [...data.files];
  if (files.length) return files;
  return [...data.items].filter((i) => i.kind === 'file').map((i) => i.getAsFile()).filter((f): f is File => !!f);
}

/** A good file name for pasted bytes ("image.png" from a screenshot becomes a dated name). */
export function nameFor(f: File) {
  if (f.name && f.name !== 'image.png') return f.name;
  // Local time, as the user reads the clock (toISOString would give UTC).
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, '0');
  const stamp = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}.${p(d.getMinutes())}`;
  return `Pasted ${stamp}.${EXT[f.type] ?? 'png'}`;
}

/** Add pasted or dropped files to the vault. Returns the new document ids. */
export async function importFiles(files: File[], hint?: { title?: string; tags?: string[] }) {
  const ids: string[] = [];
  for (const f of files) ids.push(await api.importBytes(nameFor(f), new Uint8Array(await f.arrayBuffer()), files.length === 1 ? hint : undefined));
  return ids;
}
