import { listen } from '@tauri-apps/api/event';
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { api, type Country, type DocFilter, type DocType, type Facets, type Meta, type Progress, type VaultInfo } from './api';

export type Route =
  | { name: 'home' }
  | { name: 'docs'; filter: DocFilter; title: string; peek?: string }
  | { name: 'inbox' }
  | { name: 'sources' }
  | { name: 'packs'; id?: string }
  | { name: 'delegation' }
  | { name: 'settings' }
  | { name: 'activity' }
  | { name: 'pages'; tag?: string }
  | { name: 'page'; id: string }
  | { name: 'pdf'; id: string }
  | { name: 'ask'; question?: string };

interface Ctx {
  info: VaultInfo;
  meta: Meta;
  facets: Facets;
  progress: Progress | null;
  route: Route;
  go(route: Route): void;
  /** Bumps when documents change, so lists reload. */
  version: number;
  inboxVersion: number;
  refresh(): void;
  type(id: string): DocType | undefined;
  country(code: string | null | undefined): Country | undefined;
  lock(): void;
}

const AppContext = createContext<Ctx | null>(null);

export function useApp() {
  const c = useContext(AppContext);
  if (!c) throw new Error('useApp outside AppProvider');
  return c;
}

const EMPTY: Facets = { total: 0, types: [], countries: [], tags: [], expired: 0, expiring: 0, starred: 0, inbox: 0 };

export function AppProvider({ info, meta, onLock, children }: { info: VaultInfo; meta: Meta; onLock(): void; children: ReactNode }) {
  const [facets, setFacets] = useState<Facets>(EMPTY);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [route, setRoute] = useState<Route>({ name: 'home' });
  const [version, setVersion] = useState(0);
  const [inboxVersion, setInboxVersion] = useState(0);
  const pending = useRef<number | null>(null);

  const refresh = useCallback(() => {
    setVersion((v) => v + 1);
    setInboxVersion((v) => v + 1);
  }, []);

  useEffect(() => {
    void api.facets().then(setFacets, () => {});
  }, [version, inboxVersion]);

  useEffect(() => {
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

  // Tell the core a person is here, so auto-lock waits (at most once a minute).
  useEffect(() => {
    let last = 0;
    const onInput = () => {
      if (Date.now() - last > 60_000) {
        last = Date.now();
        void api.touch();
      }
    };
    window.addEventListener('pointerdown', onInput);
    window.addEventListener('keydown', onInput);
    return () => {
      window.removeEventListener('pointerdown', onInput);
      window.removeEventListener('keydown', onInput);
    };
  }, []);

  const value = useMemo<Ctx>(() => {
    const types = new Map(meta.doc_types.map((t) => [t.id, t]));
    const countries = new Map(meta.countries.map((c) => [c.code, c]));
    return {
      info,
      meta,
      facets,
      progress,
      route,
      go: setRoute,
      version,
      inboxVersion,
      refresh,
      type: (id) => types.get(id),
      country: (code) => (code ? countries.get(code) : undefined),
      lock: onLock,
    };
  }, [info, meta, facets, progress, route, version, inboxVersion, refresh, onLock]);

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export const allDocs: Route = { name: 'docs', filter: {}, title: 'All documents' };
