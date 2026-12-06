import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function plural(n: number, one: string, many = `${one}s`) {
  return `${n.toLocaleString()} ${n === 1 ? one : many}`;
}

export function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function bytes(n: number) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

export function folderName(path: string) {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

export function shortPath(path: string, parts = 3) {
  const p = path.split(/[\\/]/).filter(Boolean);
  const sep = path.includes('\\') ? '\\' : '/';
  return p.length <= parts ? path : `…${sep}${p.slice(-parts).join(sep)}`;
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** "14 Mar 2031" for an ISO date. Unambiguous in every country. */
export function day(iso: string | null | undefined) {
  if (!iso) return '';
  // A timestamp (UTC) is shown on its local day; a plain date (an expiry) as it is.
  const local = iso.length > 10 && !Number.isNaN(Date.parse(iso)) ? new Date(iso).toLocaleDateString('sv') : iso;
  const [y, m, d] = local.slice(0, 10).split('-').map(Number);
  if (!y || !m || !d) return iso;
  return `${d} ${MONTHS[m - 1]} ${y}`;
}

export function daysUntil(iso: string | null | undefined) {
  if (!iso) return null;
  const t = new Date(`${iso.slice(0, 10)}T00:00:00`);
  const now = new Date();
  now.setHours(0, 0, 0, 0);
  return Math.round((t.getTime() - now.getTime()) / 86_400_000);
}

export function relative(iso: string | null | undefined) {
  if (!iso) return '';
  const s = (Date.now() - new Date(iso).getTime()) / 1000;
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  if (s < 86400 * 30) return `${Math.floor(s / 86400)} d ago`;
  return day(iso);
}

export function untilText(days: number) {
  if (days < 0) {
    const a = -days;
    return a < 60 ? `${a} d ago` : a < 730 ? `${Math.round(a / 30)} mo ago` : `${Math.round(a / 365)} y ago`;
  }
  if (days === 0) return 'today';
  if (days < 60) return `in ${days} d`;
  if (days < 730) return `in ${Math.round(days / 30)} mo`;
  return `in ${Math.round(days / 365)} y`;
}

export const modKey = navigator.userAgent.includes('Mac') ? '⌘' : 'Ctrl';

/** The platform the window runs on, from the user agent (the same source as `modKey`). */
export const platform: 'mac' | 'windows' | 'linux' = navigator.userAgent.includes('Mac')
  ? 'mac'
  : navigator.userAgent.includes('Windows')
    ? 'windows'
    : 'linux';

/** Join a folder and a name with the separator the folder already uses ("/" when it has none). */
export function joinPath(dir: string, name: string) {
  if (/[\\/]$/.test(dir)) return `${dir}${name}`;
  return `${dir}${dir.includes('\\') ? '\\' : '/'}${name}`;
}

/** True for text that reads like a question: ends with "?" or starts with a question word. */
export function looksLikeQuestion(text: string) {
  const t = text.trim().toLowerCase();
  return t.endsWith('?') || /^(what|when|where|which|who|how|is|do|does|can)\b/.test(t);
}
