/* Auto-update. Updates come only from the address in tauri.conf.json (this repository's GitHub
 * Releases) and install only when their signature matches the public key there (the updater
 * plugin checks it). Dossier looks at most once a day on start, and on "Check for updates";
 * it downloads only when the user asks and installs only on "Restart to update". */
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { useSyncExternalStore } from 'react';
import { api } from './api';

export type UpdatePhase = 'idle' | 'checking' | 'none' | 'available' | 'downloading' | 'ready' | 'installing' | 'error';

export interface UpdateState {
  phase: UpdatePhase;
  /** The new version, when one was found. */
  version?: string;
  notes?: string;
  got: number;
  total: number;
  error?: string;
  checkedAt?: string;
  /** The banner was closed with "Later" (until the next check). */
  dismissed: boolean;
}

const LAST_CHECK = 'dossier.updates.lastCheck';
const DAY = 24 * 60 * 60 * 1000;

let state: UpdateState = { phase: 'idle', got: 0, total: 0, dismissed: false, checkedAt: localStorage.getItem(LAST_CHECK) ?? undefined };
let update: Update | null = null;
const listeners = new Set<() => void>();

function set(patch: Partial<UpdateState>) {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

export function useUpdates(): UpdateState {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => state,
  );
}

/** Ask the release address whether there is a newer version. Downloads nothing. */
export async function checkForUpdates(): Promise<UpdateState> {
  if (state.phase === 'checking' || state.phase === 'downloading' || state.phase === 'installing') return state;
  set({ phase: 'checking', error: undefined });
  try {
    const found = await check({ timeout: 30_000 });
    const now = new Date().toISOString();
    localStorage.setItem(LAST_CHECK, now);
    update = found;
    if (found) set({ phase: 'available', version: found.version, notes: found.body ?? undefined, checkedAt: now, dismissed: false, got: 0, total: 0 });
    else set({ phase: 'none', checkedAt: now });
  } catch (e) {
    set({ phase: 'error', error: e instanceof Error ? e.message : String(e) });
  }
  return state;
}

/** On start: check once a day at most, only in a build that has updates set up. Silent on errors. */
export async function checkOnStart() {
  try {
    const about = await api.about();
    if (!about.updates || about.debug) return;
    const last = Date.parse(localStorage.getItem(LAST_CHECK) ?? '');
    if (Number.isFinite(last) && Date.now() - last < DAY) return;
    const s = await checkForUpdates();
    if (s.phase === 'error') set({ phase: 'idle' });
  } catch {
    /* no network or no release yet: try again tomorrow */
  }
}

/** Download the update found by the last check (the signature is checked by the plugin). */
export async function downloadUpdate() {
  if (!update || state.phase !== 'available') return;
  set({ phase: 'downloading', got: 0, total: 0, error: undefined });
  try {
    await update.download((ev) => {
      if (ev.event === 'Started') set({ total: ev.data.contentLength ?? 0 });
      else if (ev.event === 'Progress') set({ got: state.got + ev.data.chunkLength });
    });
    set({ phase: 'ready' });
  } catch (e) {
    // A bad signature, a broken download or no network: nothing was installed.
    const why = e instanceof Error ? e.message : String(e);
    set({ phase: 'available', error: `The update was not installed: its download or signature check failed (${why}).` });
  }
}

/** Lock the vault (keys wiped, in-use marker removed), install, then start the new version. */
export async function restartToUpdate() {
  if (!update || state.phase !== 'ready') return;
  set({ phase: 'installing' });
  try {
    await api.lock().catch(() => undefined);
    // On Windows the installer closes Dossier and opens the new version itself.
    await update.install();
    await relaunch();
  } catch (e) {
    set({ phase: 'ready', error: e instanceof Error ? e.message : String(e) });
  }
}

export function dismissUpdate() {
  set({ dismissed: true });
}
