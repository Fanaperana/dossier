import { open } from '@tauri-apps/plugin-dialog';
import { CircleAlert, Cloud, Folder, FolderPlus, HardDrive, LoaderCircle, Pause, Play, Plus, RefreshCw, ShieldCheck, Sparkles, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Button, Pill, SectionLabel, Tip } from '@/components/ui';
import { api, type InboxCounts, type Source, type Suggestion } from '@/lib/api';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, message, plural, relative } from '@/lib/utils';

const KIND_ICON = { folder: Folder, cloud: Cloud, drive: HardDrive };

export function SourcesPage() {
  const { progress, inboxVersion, go } = useApp();
  const toast = useToast();
  const [sources, setSources] = useState<Source[]>([]);
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [counts, setCounts] = useState<InboxCounts | null>(null);

  const load = () => {
    void api.sources().then(setSources);
    void api.inboxCounts().then(setCounts);
  };
  useEffect(load, [inboxVersion]);
  useEffect(() => void api.suggestSources().then(setSuggestions), []);

  const add = async (path: string) => {
    try {
      await api.apply({ op: 'add_source', path });
      load();
      toast(`Added ${path}. Press "Sweep now" to look for documents.`);
    } catch (e) {
      toast(message(e), 'error');
    }
  };
  const pick = async () => {
    const p = await open({ directory: true, title: 'Choose a folder to sweep' });
    if (typeof p === 'string') await add(p);
  };

  const known = new Set(sources.map((s) => s.path.toLowerCase().replace(/[\\/]+$/, '')));
  const open_ = suggestions.filter((s) => !known.has(s.path.toLowerCase().replace(/[\\/]+$/, '')));
  const phase = progress?.phase ?? 'idle';
  const busy = phase !== 'idle' && phase !== 'paused';

  return (
    <div className="h-full overflow-y-auto">
      <header className="flex h-12 items-center gap-3 border-b border-border px-6">
        <h1 className="font-heading text-[14px] font-bold">Sources</h1>
        <span className="text-[12px] text-faint">Where Dossier looks for your documents</span>
        <div className="ml-auto flex items-center gap-2">
          <Button size="md" onClick={() => void pick()}>
            <FolderPlus /> Add folder…
          </Button>
          <Button
            size="md"
            variant="primary"
            disabled={!sources.length || phase === 'sweeping'}
            onClick={async () => {
              await api.sweep();
              toast('Sweeping. New files show up in the Inbox as they are read.');
            }}
          >
            <RefreshCw className={cn(phase === 'sweeping' && 'animate-spin')} /> Sweep now
          </Button>
        </div>
      </header>
      <div className="mx-auto max-w-[920px] space-y-8 px-8 py-6">
        <section>
          <div className="rounded-lg border border-border bg-card p-4">
            <div className="flex items-center gap-3">
              {phase === 'paused' ? <Pause className="size-5 text-amber" /> : busy ? <LoaderCircle className="size-5 animate-spin text-signal" /> : <ShieldCheck className="size-5 text-green" />}
              <div className="min-w-0 flex-1">
                <div className="text-[13px] font-medium">
                  {phase === 'idle' && 'Up to date'}
                  {phase === 'sweeping' && `Looking for files… ${plural(progress?.swept_files ?? 0, 'file')} seen`}
                  {phase === 'reading' && 'Reading text (OCR)'}
                  {phase === 'understanding' && 'The local AI is reading'}
                  {phase === 'indexing' && 'Indexing for search'}
                  {phase === 'paused' && 'Paused'}
                </div>
                <div className="truncate text-[12px] text-muted-foreground">
                  {progress?.current && busy ? progress.current : `${counts?.pending ?? 0} to review · ${counts?.imported ?? 0} added · ${counts?.not_doc ?? 0} skipped as not documents`}
                  {counts && counts.queued > 0 ? ` · ${counts.queued} waiting` : ''}
                </div>
              </div>
              {phase === 'paused' ? (
                <Button onClick={() => void api.pause(false)}>
                  <Play /> Resume
                </Button>
              ) : (
                busy && (
                  <Button onClick={() => void api.pause(true)}>
                    <Pause /> Pause
                  </Button>
                )
              )}
              {(counts?.pending ?? 0) > 0 && (
                <Button variant="primary" onClick={() => go({ name: 'inbox' })}>
                  Review {counts?.pending}
                </Button>
              )}
            </div>
            <div className="mt-3 flex items-center gap-2 border-t border-border pt-3 text-[12px] text-muted-foreground">
              <Sparkles className={cn('size-3.5', progress?.ai_ready ? 'text-purple' : 'text-faint')} />
              {progress?.ai_ready ? 'Local AI is ready: files are named and sorted automatically.' : 'Local AI is off or not reachable: files are sorted by keywords only.'}
              {!progress?.ai_ready && (
                <button className="text-signal hover:underline" onClick={() => go({ name: 'settings' })}>
                  Set up AI
                </button>
              )}
            </div>
            {progress?.last_error && (
              <div className="mt-2 flex items-start gap-1.5 text-[12px] text-amber">
                <CircleAlert className="mt-px size-3.5 shrink-0" /> {progress.last_error}
              </div>
            )}
          </div>
        </section>

        <section>
          <SectionLabel>Your sources</SectionLabel>
          {sources.length === 0 ? (
            <div className="rounded-lg border border-dashed border-border p-6 text-center text-[13px] text-muted-foreground">No sources yet. Pick one of the places below, add any folder, or drop a folder here.</div>
          ) : (
            <div className="overflow-hidden rounded-lg border border-border">
              {sources.map((s) => (
                <div key={s.path} className="flex h-10 items-center gap-3 border-b border-border/70 px-3 text-[13px] last:border-0">
                  {/^[A-Z]:\\?$/i.test(s.path) ? <HardDrive className="size-4 text-muted-foreground" /> : <Folder className="size-4 text-muted-foreground" />}
                  <span className="min-w-0 flex-1 truncate font-medium">{s.path}</span>
                  {!s.exists && <Pill tone="red">Not found</Pill>}
                  <span className="text-[12px] text-faint">{s.last_scan ? `${plural(s.found, 'file')} · swept ${relative(s.last_scan)}` : 'not swept yet'}</span>
                  <Tip label="Stop sweeping this place. Documents already added stay.">
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label="Remove source"
                      onClick={async () => {
                        await api.apply({ op: 'remove_source', path: s.path });
                        load();
                      }}
                    >
                      <Trash2 />
                    </Button>
                  </Tip>
                </div>
              ))}
            </div>
          )}
        </section>

        {open_.length > 0 && (
          <section>
            <SectionLabel>Suggested places</SectionLabel>
            <div className="grid grid-cols-3 gap-2">
              {open_.map((s) => {
                const Icon = KIND_ICON[s.kind];
                return (
                  <button key={s.path} onClick={() => void add(s.path)} className="group flex items-center gap-2.5 rounded-lg border border-border bg-card px-3 py-2.5 text-left hover:border-input hover:bg-hover">
                    <Icon className="size-4 shrink-0 text-muted-foreground" />
                    <div className="min-w-0 flex-1">
                      <div className="text-[13px] font-medium">{s.label}</div>
                      <div className="truncate text-[11.5px] text-faint">{s.kind === 'drive' ? 'Whole drive' : s.path}</div>
                    </div>
                    <Plus className="size-4 text-faint group-hover:text-signal" />
                  </button>
                );
              })}
            </div>
          </section>
        )}

        <section className="text-[12.5px] leading-relaxed text-muted-foreground">
          <SectionLabel>What a sweep does</SectionLabel>
          <ul className="list-disc space-y-1 pl-5">
            <li>Looks at photos (JPG, PNG, HEIC, TIFF, WebP), PDFs and Office files (DOCX, XLSX). Icons under 25 KB and files over 80 MB are skipped.</li>
            <li>Skips system, program, app-data, code, game and cache folders, and hidden folders.</li>
            <li>Reads text with OCR, then asks the local AI what each file is. Photos with almost no text are skipped without AI.</li>
            <li>Only reads. It never moves, renames or deletes your files. A copy goes into the vault only when you add it.</li>
            <li>A second sweep reads only new or changed files.</li>
          </ul>
        </section>
      </div>
    </div>
  );
}
