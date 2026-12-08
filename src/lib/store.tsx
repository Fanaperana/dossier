import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { LoaderCircle, Save, Timer } from 'lucide-react';
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Button, Dialog } from '@/components/ui';
import { startDownloads } from './downloads';
import { api, type Country, type DocFilter, type DocType, type Facets, type Meta, type Progress, type VaultInfo } from './api';

export type Route =
  | { name: 'home' }
  | { name: 'docs'; filter: DocFilter; title: string; peek?: string }
  | { name: 'inbox' }
  | { name: 'sources' }
  | { name: 'packs'; id?: string }
  /** The pack editor; no id: a new pack. */
  | { name: 'pack-edit'; id?: string }
  | { name: 'delegation' }
  | { name: 'settings' }
  | { name: 'activity' }
  | { name: 'pages'; tag?: string }
  | { name: 'page'; id: string }
  | { name: 'pdf'; id: string }
  | { name: 'ask'; question?: string };

/**
 * A screen with edits that are not saved yet. While one is registered, leaving it (any route
 * change, Lock, closing the window) asks first: Save, Discard or Cancel.
 */
export interface LeaveGuard {
  dirty(): boolean;
  /** Save; true when it worked (the screen shows its own error otherwise). */
  save(): Promise<boolean>;
  /** Save without asking (a screen that saves on its own); ask only if that fails. */
  autosave?: boolean;
}

type Leave = { kind: 'route'; route: Route } | { kind: 'lock'; switchVault?: boolean } | { kind: 'close' };

interface Ctx {
  info: VaultInfo;
  meta: Meta;
  facets: Facets;
  progress: Progress | null;
  route: Route;
  /** Change screen. Asks first when the current screen has unsaved edits, unless `force`. */
  go(route: Route, opts?: { force?: boolean }): void;
  /** Register the current screen's guard; returns the unregister function. */
  guard(g: LeaveGuard): () => void;
  /** Bumps when documents change, so lists reload. */
  version: number;
  inboxVersion: number;
  refresh(): void;
  type(id: string): DocType | undefined;
  country(code: string | null | undefined): Country | undefined;
  lock(): void;
  /** Lock and show the lock screen's vault list (open, create or restore another vault). */
  switchVault(): void;
}

const AppContext = createContext<Ctx | null>(null);

export function useApp() {
  const c = useContext(AppContext);
  if (!c) throw new Error('useApp outside AppProvider');
  return c;
}

const EMPTY: Facets = { total: 0, types: [], countries: [], tags: [], expired: 0, expiring: 0, starred: 0, inbox: 0 };

export function AppProvider({ info, meta, onLock, children }: { info: VaultInfo; meta: Meta; onLock(switchVault?: boolean): void; children: ReactNode }) {
  const [facets, setFacets] = useState<Facets>(EMPTY);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [route, setRoute] = useState<Route>({ name: 'home' });
  const [version, setVersion] = useState(0);
  const [inboxVersion, setInboxVersion] = useState(0);
  const pending = useRef<number | null>(null);
  const guardRef = useRef<LeaveGuard | null>(null);
  const [asking, setAsking] = useState<Leave | null>(null);
  const [savingLeave, setSavingLeave] = useState(false);
  const [soon, setSoon] = useState<{ left: number } | null>(null);
  const soonBox = useRef<HTMLDivElement>(null);
  const soonTimer = useRef<number | undefined>(undefined);
  const lastInput = useRef(0);
  const lastTouch = useRef(0);

  const proceed = useCallback(
    (l: Leave) => {
      setAsking(null);
      if (l.kind === 'route') setRoute(l.route);
      else if (l.kind === 'lock') onLock(l.switchVault);
      else {
        guardRef.current = null;
        void getCurrentWindow().destroy();
      }
    },
    [onLock],
  );
  const leave = useCallback(
    async (l: Leave) => {
      const g = guardRef.current;
      if (!g?.dirty()) return proceed(l);
      if (g.autosave && (await g.save().catch(() => false))) return proceed(l);
      setAsking(l);
    },
    [proceed],
  );
  const go = useCallback((r: Route, opts?: { force?: boolean }) => (opts?.force ? setRoute(r) : void leave({ kind: 'route', route: r })), [leave]);
  const lock = useCallback(() => void leave({ kind: 'lock' }), [leave]);
  const switchVault = useCallback(() => void leave({ kind: 'lock', switchVault: true }), [leave]);
  const guard = useCallback((g: LeaveGuard) => {
    guardRef.current = g;
    return () => {
      if (guardRef.current === g) guardRef.current = null;
    };
  }, []);

  // Closing the window with unsaved edits asks too. With this listener, the window closes only
  // through destroy() (core:window:allow-destroy), which the JS API calls when not prevented.
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested((e) => {
      if (!guardRef.current?.dirty()) return;
      e.preventDefault();
      void leave({ kind: 'close' });
    });
    return () => void off.then((f) => f());
  }, [leave]);

  const refresh = useCallback(() => {
    setVersion((v) => v + 1);
    setInboxVersion((v) => v + 1);
  }, []);

  useEffect(() => {
    void api.facets().then(setFacets, () => {});
  }, [version, inboxVersion]);

  useEffect(() => {
    startDownloads();
    void api.progress().then(setProgress);
    const offs = [
      listen<Progress>('jobs', (e) => setProgress(e.payload)),
      // The worker emits one event per file: coalesce reloads to at most one per 600 ms.
      listen<string>('changed', (e) => {
        if (pending.current) return;
        const what = e.payload;
        pending.current = window.setTimeout(() => {
          pending.current = null;
          if (what === 'documents') setVersion((v) => v + 1);
          setInboxVersion((v) => v + 1);
        }, 600);
      }),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, []);

  // Tell the core a person is here, so auto-lock waits (at most once a minute). Only real
  // input counts: other commands (reloads after worker events) do not keep the vault open.
  useEffect(() => {
    const onInput = (e: Event) => {
      lastInput.current = Date.now();
      // Any input outside the warning answers it: the touch below resets the lock clock.
      if (!soonBox.current?.contains(e.target as Node)) setSoon(null);
      if (Date.now() - lastTouch.current > 60_000) {
        lastTouch.current = Date.now();
        void api.touch();
      }
    };
    // Scrolling counts too: a person reading a long document may not click or type.
    const events = ['pointerdown', 'keydown', 'wheel'] as const;
    for (const ev of events) window.addEventListener(ev, onInput, { passive: true });
    return () => {
      for (const ev of events) window.removeEventListener(ev, onInput);
    };
  }, []);

  // Auto-lock is near and a screen has unsaved edits (the core sends `locking-soon` only then).
  // The lock itself stays on time; this only saves first. Doing nothing saves a version a few
  // seconds before the lock; any input (or Keep working) touches and so moves the lock away.
  useEffect(() => {
    const off = listen<number>('locking-soon', (e) => {
      if (!guardRef.current?.dirty()) return;
      const warnedAt = Date.now();
      lastTouch.current = 0; // the next input touches at once, even within the minute
      setSoon({ left: e.payload });
      window.clearTimeout(soonTimer.current);
      soonTimer.current = window.setTimeout(
        () => {
          setSoon(null);
          const g = guardRef.current;
          if (lastInput.current > warnedAt || !g?.dirty()) return;
          void g.save().catch(() => false);
        },
        Math.max(2, e.payload - 8) * 1000,
      );
    });
    return () => {
      window.clearTimeout(soonTimer.current);
      void off.then((f) => f());
    };
  }, []);
  const keepWorking = () => {
    window.clearTimeout(soonTimer.current);
    lastTouch.current = Date.now();
    void api.touch();
    setSoon(null);
  };
  const saveSoon = async () => {
    window.clearTimeout(soonTimer.current);
    setSoon(null);
    await guardRef.current?.save().catch(() => false);
  };

  const value = useMemo<Ctx>(() => {
    const types = new Map(meta.doc_types.map((t) => [t.id, t]));
    const countries = new Map(meta.countries.map((c) => [c.code, c]));
    return {
      info,
      meta,
      facets,
      progress,
      route,
      go,
      guard,
      version,
      inboxVersion,
      refresh,
      type: (id) => types.get(id),
      country: (code) => (code ? countries.get(code) : undefined),
      lock,
      switchVault,
    };
  }, [info, meta, facets, progress, route, go, guard, version, inboxVersion, refresh, lock, switchVault]);

  const saveAndLeave = async () => {
    const l = asking;
    if (!l || !guardRef.current) return;
    setSavingLeave(true);
    const ok = await guardRef.current.save().catch(() => false);
    setSavingLeave(false);
    if (ok) proceed(l);
  };

  return (
    <AppContext.Provider value={value}>
      {children}
      {soon && (
        <div ref={soonBox} role="alert" className="fixed bottom-4 right-4 z-50 flex w-[360px] flex-col gap-2 rounded-lg border border-amber/40 bg-popover p-3 text-[13px] shadow-lg">
          <div className="flex items-start gap-2">
            <Timer className="mt-0.5 size-4 shrink-0 text-amber" />
            <span>
              Dossier will lock in {soon.left} s. You have unsaved changes; if you do nothing, they are saved as a version first.
            </span>
          </div>
          <div className="flex justify-end gap-2">
            <Button onClick={keepWorking}>Keep working</Button>
            <Button variant="primary" onClick={() => void saveSoon()}>
              <Save /> Save now
            </Button>
          </div>
        </div>
      )}
      <Dialog
        open={!!asking}
        onOpenChange={(v) => !v && !savingLeave && setAsking(null)}
        title="You have unsaved changes"
        description={asking?.kind === 'close' ? 'Save them before Dossier closes?' : asking?.kind === 'lock' ? 'Save them before the vault locks?' : 'Save them before you leave this screen?'}
        width={400}
      >
        <div className="flex justify-end gap-2">
          <Button disabled={savingLeave} onClick={() => setAsking(null)}>
            Cancel
          </Button>
          <Button variant="danger" disabled={savingLeave} onClick={() => asking && proceed(asking)}>
            Discard
          </Button>
          <Button variant="primary" autoFocus disabled={savingLeave} onClick={() => void saveAndLeave()}>
            {savingLeave ? <LoaderCircle className="animate-spin" /> : <Save />} Save
          </Button>
        </div>
      </Dialog>
    </AppContext.Provider>
  );
}

/**
 * Ask before leaving a screen with unsaved edits. `dirty` and `save` are read when the user
 * leaves, so they may change on every render.
 */
export function useLeaveGuard(dirty: () => boolean, save: () => Promise<boolean>, autosave = false) {
  const { guard } = useApp();
  const cur = useRef({ dirty, save });
  cur.current = { dirty, save };
  useEffect(() => guard({ dirty: () => cur.current.dirty(), save: () => cur.current.save(), autosave }), [guard, autosave]);
  // Tell the core whether there is unsaved work, so auto-lock warns first (`locking-soon`).
  // Checked after every render of the screen; sent only when it changes.
  useEffect(() => reportUnsaved(cur.current.dirty()));
  useEffect(() => () => reportUnsaved(false), []);
}

let unsavedSent = false;
function reportUnsaved(dirty: boolean) {
  if (dirty === unsavedSent) return;
  unsavedSent = dirty;
  void api.setUnsaved(dirty).catch(() => {});
}

export const allDocs: Route = { name: 'docs', filter: {}, title: 'All documents' };
