import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { FileUp, LoaderCircle } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { UpdateBanner } from './components/about';
import { CommandPalette } from './components/command-palette';
import { ErrorBoundary } from './components/error-boundary';
import { PasteCatcher } from './components/paste-catcher';
import { Sidebar } from './components/sidebar';
import { api, type Meta, type VaultInfo } from './lib/api';
import { AppProvider, useApp } from './lib/store';
import { useToast } from './lib/toast';
import { checkOnStart } from './lib/updates';
import { message, plural } from './lib/utils';
import { DelegationPage } from './pages/delegation';
import { DocumentsPage } from './pages/documents';
import { HomePage } from './pages/home';
import { InboxPage } from './pages/inbox';
import { LockScreen } from './pages/lock';
import { PackEditorPage } from './pages/pack-editor';
import { PacksPage } from './pages/packs';
import { PageEditor, PagesList } from './pages/page-editor';
import { PdfEditor } from './pages/pdf-editor';
import { AskPage } from './pages/ask';
import { ActivityPage, SettingsPage } from './pages/settings';
import { SourcesPage } from './pages/sources';

function Main() {
  const { route } = useApp();
  switch (route.name) {
    case 'home':
      return <HomePage />;
    case 'docs':
      return <DocumentsPage filter={route.filter} title={route.title} initialPeek={route.peek} />;
    case 'inbox':
      return <InboxPage />;
    case 'sources':
      return <SourcesPage />;
    case 'packs':
      return <PacksPage initial={route.id} />;
    case 'pack-edit':
      return <PackEditorPage key={route.id ?? 'new'} id={route.id} />;
    case 'delegation':
      return <DelegationPage />;
    case 'settings':
      return <SettingsPage />;
    case 'activity':
      return <ActivityPage />;
    case 'pages':
      return <PagesList tag={route.tag} />;
    case 'page':
      return <PageEditor key={route.id} id={route.id} />;
    case 'pdf':
      return <PdfEditor key={route.id} id={route.id} />;
    case 'ask':
      return <AskPage initial={route.question} />;
  }
}

/** Drop files anywhere to add them to the vault. */
function DropZone() {
  const toast = useToast();
  const { go, route } = useApp();
  const [over, setOver] = useState(false);
  // On the Sources page a dropped folder becomes a source; elsewhere its files are read once.
  const onSources = route.name === 'sources';
  // One subscription for the app's life: a new one per page change could leave two listeners
  // for a moment (unlisten is async) and add a drop twice. The handler reads the latest values.
  const latest = useRef({ onSources, toast, go });
  latest.current = { onSources, toast, go };
  useEffect(() => {
    const off = getCurrentWebview().onDragDropEvent(async (e) => {
      if (e.payload.type === 'enter' || e.payload.type === 'over') setOver(true);
      else if (e.payload.type === 'leave') setOver(false);
      else if (e.payload.type === 'drop') {
        setOver(false);
        const { onSources, toast, go } = latest.current;
        try {
          const r = await api.addFiles(e.payload.paths, onSources);
          const failed = r.errors.length ? ` Not added: ${r.errors.join('; ')}` : '';
          if (r.folders > 0) {
            const known = r.folders - r.sources;
            const what = r.sources ? `${plural(r.sources, 'folder')} added as ${r.sources === 1 ? 'a source' : 'sources'}.` : `Already ${known === 1 ? 'a source' : 'sources'}.`;
            toast(`${what} Sweeping now, subfolders included.${r.files ? ` ${plural(r.files, 'file')} queued.` : ''}${failed}`, r.errors.length ? 'error' : undefined);
            return;
          }
          if (!r.files) {
            toast(failed ? failed.trim() : 'No new documents found: nothing was added.', failed ? 'error' : undefined);
            return;
          }
          toast(`${plural(r.files, 'file')} added. They appear in the vault as soon as they are read.${failed}`, r.errors.length ? 'error' : undefined);
          go({ name: 'inbox' });
        } catch (err) {
          toast(message(err), 'error');
        }
      }
    });
    return () => void off.then((f) => f());
  }, []);
  if (!over) return null;
  return (
    <div className="pointer-events-none fixed inset-0 z-[70] flex items-center justify-center bg-signal/10 backdrop-blur-[1px]">
      <div className="flex items-center gap-3 rounded-xl border-2 border-dashed border-signal bg-card px-6 py-4 text-[14px] font-medium shadow-xl">
        <FileUp className="size-5 text-signal" /> {onSources ? 'Drop a folder to sweep it, subfolders included' : 'Drop to add to the vault (encrypted)'}
      </div>
    </div>
  );
}

function Unlocked() {
  const [palette, setPalette] = useState(false);
  const { route, go } = useApp();
  return (
    <div className="flex h-full">
      {/* The PDF editor needs the width: it has its own back button. */}
      {route.name !== 'pdf' && <Sidebar onSearch={() => setPalette(true)} />}
      <main className="min-w-0 flex-1">
        <ErrorBoundary resetKey={JSON.stringify(route)} onHome={() => go({ name: 'home' })}>
          <Main />
        </ErrorBoundary>
      </main>
      <CommandPalette open={palette} setOpen={setPalette} />
      <DropZone />
      <PasteCatcher />
    </div>
  );
}

export function App() {
  const [state, setState] = useState<{ info: VaultInfo | null; meta: Meta | null; ready: boolean; switching?: boolean }>({ info: null, meta: null, ready: false });

  useEffect(() => {
    void Promise.all([api.lockState(), api.meta()]).then(([l, meta]) => setState({ info: l.info, meta, ready: true }));
    const off = listen('locked', () => setState((s) => ({ ...s, info: null, switching: false })));
    // At most once a day; finds and offers, never installs without a click.
    void checkOnStart();
    return () => void off.then((f) => f());
  }, []);

  const lock = useCallback((switching?: boolean) => {
    void api.lock();
    setState((s) => ({ ...s, info: null, switching: !!switching }));
  }, []);

  if (!state.ready || !state.meta) {
    return (
      <div className="flex h-full items-center justify-center">
        <LoaderCircle className="size-5 animate-spin text-faint" />
      </div>
    );
  }
  return (
    <div className="flex h-full flex-col">
      <UpdateBanner />
      <div className="min-h-0 flex-1">
        {!state.info ? (
          <LockScreen switching={state.switching} onUnlocked={(info) => setState((s) => ({ ...s, info, switching: false }))} />
        ) : (
          <AppProvider key={state.info.id} info={state.info} meta={state.meta} onLock={lock}>
            <Unlocked />
          </AppProvider>
        )}
      </div>
    </div>
  );
}
