/**
 * Built-in AI model downloads, shared by Settings, the first-run card and the sidebar.
 * The core downloads in the background and sends `ai-model` events; this module keeps the
 * latest state per model (bytes, speed) for every screen, also after a screen is left.
 */
import { listen } from '@tauri-apps/api/event';
import { useSyncExternalStore } from 'react';
import { api, type ModelEvent } from './api';

export interface Download {
  id: string;
  state: ModelEvent['state'];
  have: number;
  total: number;
  /** Bytes per second, smoothed. */
  speed: number;
  error: string | null;
}

let state: Record<string, Download> = {};
const subs = new Set<() => void>();
const lastAt: Record<string, { t: number; have: number }> = {};
let started = false;

function set(next: Record<string, Download>) {
  state = next;
  subs.forEach((f) => f());
}

function onEvent(e: ModelEvent) {
  const prev = state[e.id];
  let speed = prev?.speed ?? 0;
  const now = performance.now();
  const last = lastAt[e.id];
  if (e.state === 'downloading' && last && e.have >= last.have && now > last.t) {
    const s = ((e.have - last.have) * 1000) / (now - last.t);
    speed = speed ? speed * 0.7 + s * 0.3 : s;
  }
  lastAt[e.id] = { t: now, have: e.have };
  if (e.state !== 'downloading') delete lastAt[e.id];
  set({ ...state, [e.id]: { id: e.id, state: e.state, have: e.state === 'downloading' ? e.have : (prev?.have ?? e.have), total: e.total, speed: e.state === 'downloading' ? speed : 0, error: e.error } });
  if (e.state !== 'downloading') listeners.forEach((f) => f(e));
}

const listeners = new Set<(e: ModelEvent) => void>();
/** Called when a download ends (done, failed or cancelled). */
export function onDownloadEnd(f: (e: ModelEvent) => void) {
  listeners.add(f);
  return () => void listeners.delete(f);
}

/** Start listening (once per app run) and pick up downloads already running. */
export function startDownloads() {
  if (started) return;
  started = true;
  void listen<ModelEvent>('ai-model', (e) => onEvent(e.payload));
  void api.aiModels().then((v) => {
    const next = { ...state };
    for (const id of v.downloading) {
      const m = v.models.find((x) => x.id === id);
      if (m && !next[id]) next[id] = { id, state: 'downloading', have: m.have, total: m.size, speed: 0, error: null };
    }
    set(next);
  }, () => {});
}

/** Mark a download as started at once (the first event comes within a second). */
export async function startDownload(id: string, have: number, total: number) {
  set({ ...state, [id]: { id, state: 'downloading', have, total, speed: 0, error: null } });
  try {
    await api.aiModelDownload(id);
  } catch (e) {
    set({ ...state, [id]: { id, state: 'failed', have, total, speed: 0, error: String(e) } });
    throw e;
  }
}

export function useDownloads(): Record<string, Download> {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => void subs.delete(f);
    },
    () => state,
  );
}

/** The downloads running now, summed: for the sidebar item. */
export function running(d: Record<string, Download>) {
  const list = Object.values(d).filter((x) => x.state === 'downloading');
  return { count: list.length, have: list.reduce((s, x) => s + x.have, 0), total: list.reduce((s, x) => s + x.total, 0), speed: list.reduce((s, x) => s + x.speed, 0) };
}

/** "12 MB/s", "2 min left" */
export function speedText(bps: number) {
  if (bps <= 0) return '';
  return bps >= 1024 * 1024 ? `${(bps / 1024 / 1024).toFixed(bps >= 10 * 1024 * 1024 ? 0 : 1)} MB/s` : `${Math.round(bps / 1024)} KB/s`;
}

export function etaText(left: number, bps: number) {
  if (bps <= 0 || left <= 0) return '';
  const s = left / bps;
  if (s < 60) return `${Math.ceil(s)} s left`;
  if (s < 3600) return `${Math.ceil(s / 60)} min left`;
  return `${(s / 3600).toFixed(1)} h left`;
}
