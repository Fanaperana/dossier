import { ArrowUp, ChevronRight, FilePlus2, LoaderCircle, NotebookText, Sparkles, TriangleAlert } from 'lucide-react';
import { Fragment, useEffect, useRef, useState, type ReactNode } from 'react';
import { DocHover, PageHover } from '@/components/hover-preview';
import { Button, Pill, toneText } from '@/components/ui';
import { api, fileUrl, type Answer } from '@/lib/api';
import { linkText } from '@/lib/clipboard';
import { GROUP_TONE, STATUS, iconByName } from '@/lib/meta';
import { useApp } from '@/lib/store';
import { useToast } from '@/lib/toast';
import { cn, message } from '@/lib/utils';

const EXAMPLES = [
  'When does my passport expire?',
  'Find my newest proof of address',
  'Am I ready for a visa application?',
  'Which documents expire in the next 6 months?',
  'What is my Thai ID number?',
];

interface Turn {
  q: string;
  a?: Answer;
  error?: string;
  ms?: number;
}

/** Bold, inline code and line structure: enough for short assistant answers. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).map((part, i) =>
    part.startsWith('**') ? (
      <strong key={i} className="font-semibold">{part.slice(2, -2)}</strong>
    ) : part.startsWith('`') ? (
      <code key={i} className="rounded bg-code px-1 font-mono text-[12px]">{part.slice(1, -1)}</code>
    ) : (
      <Fragment key={i}>{part}</Fragment>
    ),
  );
}

export function MiniMarkdown({ text }: { text: string }) {
  const lines = text.split('\n');
  return (
    <div className="space-y-1.5 text-[13.5px] leading-relaxed">
      {lines.map((l, i) => {
        const t = l.trim();
        if (!t) return null;
        if (t.startsWith('>'))
          return (
            <div key={i} role="note" className="flex gap-2 rounded-md border border-amber/40 bg-amber-soft px-2.5 py-1.5 text-[13px]">
              <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-amber" />
              <span>{inline(t.replace(/^>\s?/, ''))}</span>
            </div>
          );
        if (/^#{1,4}\s/.test(t)) return <div key={i} className="pt-1 font-heading text-[13.5px] font-bold">{inline(t.replace(/^#+\s/, ''))}</div>;
        if (/^[-*]\s/.test(t) || /^\d+\.\s/.test(t))
          return (
            <div key={i} className="flex gap-2 pl-1">
              <span className="text-faint">{/^\d/.test(t) ? t.match(/^\d+/)![0] + '.' : '•'}</span>
              <span>{inline(t.replace(/^([-*]|\d+\.)\s/, ''))}</span>
            </div>
          );
        return <p key={i}>{inline(t)}</p>;
      })}
    </div>
  );
}

export function AskPage({ initial }: { initial?: string }) {
  const { go, type, refresh } = useApp();
  const toast = useToast();
  const [q, setQ] = useState('');
  const [turns, setTurns] = useState<Turn[]>([]);
  const [busy, setBusy] = useState(false);
  const end = useRef<HTMLDivElement>(null);
  const asked = useRef(false);

  const ask = async (question: string) => {
    if (!question.trim() || busy) return;
    setBusy(true);
    setTurns((t) => [...t, { q: question }]);
    const start = performance.now();
    try {
      const a = await api.ask(question);
      setTurns((t) => t.map((x, i) => (i === t.length - 1 ? { ...x, a, ms: performance.now() - start } : x)));
      // Clear the box only when the answer came back; on an error the question stays to retry.
      setQ((cur) => (cur === question ? '' : cur));
    } catch (e) {
      setTurns((t) => t.map((x, i) => (i === t.length - 1 ? { ...x, error: message(e) } : x)));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (initial && !asked.current) {
      asked.current = true;
      void ask(initial);
    }
  });
  useEffect(() => {
    end.current?.scrollIntoView({ behavior: 'smooth', block: 'end' });
  }, [turns]);

  const saveAsPage = async (t: Turn) => {
    if (!t.a) return;
    const links = t.a.docs.map((d) => `- ${linkText('file', d.id, d.title)}`).join('\n');
    const body = `${t.a.answer}\n\n## Documents\n${links || '- none'}\n`;
    const out = await api.apply({ op: 'save_page', page: { id: '', title: t.q.slice(0, 80), icon: '✨', body, tags: [], starred: false } });
    refresh();
    toast('Saved as a page.');
    go({ name: 'page', id: String(out.id) });
  };

  return (
    <div className="flex h-full flex-col">
      <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border px-6">
        <Sparkles className="size-4 text-purple" />
        <h1 className="font-heading text-[14px] font-bold">Ask Dossier</h1>
        <span className="text-[12px] text-faint">The local AI searches your vault for you. Nothing leaves this PC.</span>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-[760px] space-y-6 px-8 py-6">
          {turns.length === 0 && (
            <div className="pt-10 text-center">
              <Sparkles className="mx-auto size-8 text-purple" strokeWidth={1.5} />
              <div className="mt-3 font-heading text-[18px] font-bold">What do you need?</div>
              <div className="mt-1 text-[13px] text-muted-foreground">Ask in your own words. The AI looks through your documents, pages and packs.</div>
              <div className="mt-5 flex flex-wrap justify-center gap-2">
                {EXAMPLES.map((e) => (
                  <button key={e} onClick={() => void ask(e)} className="rounded-full border border-border bg-card px-3 py-1.5 text-[12.5px] text-muted-foreground hover:border-input hover:bg-hover hover:text-foreground">
                    {e}
                  </button>
                ))}
              </div>
            </div>
          )}
          {turns.map((t, i) => (
            <div key={i} className="space-y-3">
              <div className="flex justify-end">
                <div className="max-w-[80%] rounded-lg bg-signal-soft px-3 py-2 text-[13.5px]">{t.q}</div>
              </div>
              {!t.a && !t.error && (
                <div className="flex items-center gap-2 text-[13px] text-muted-foreground">
                  <LoaderCircle className="size-4 animate-spin text-purple" /> Looking through your vault…
                </div>
              )}
              {t.error && <div className="text-[13px] text-red">{t.error}</div>}
              {t.a && (
                <div className="space-y-3">
                  <MiniMarkdown text={t.a.answer} />
                  {t.a.docs.length > 0 && (
                    <div className="grid grid-cols-2 gap-2">
                      {t.a.docs.map((d) => {
                        const dt = type(d.doc_type);
                        const Icon = iconByName(dt?.icon);
                        const s = STATUS[d.status];
                        return (
                          <DocHover key={d.id} id={d.id} doc={d}>
                            <button onClick={() => go({ name: 'docs', filter: {}, title: 'All documents', peek: d.id })} className="flex items-center gap-2.5 rounded-lg border border-border bg-card p-2 text-left hover:bg-hover">
                              <div className="paper-bg flex size-10 shrink-0 items-center justify-center overflow-hidden rounded">
                                {d.has_thumb ? <img src={fileUrl(d.id, 'thumb')} alt="" className="h-full w-full object-cover" /> : <Icon className={cn('size-5', toneText[GROUP_TONE[dt?.group ?? 'Other'] ?? 'gray'])} />}
                              </div>
                              <div className="min-w-0 flex-1">
                                <div className="truncate text-[12.5px] font-medium">{d.title}</div>
                                <div className="flex items-center gap-1 text-[11.5px] text-faint">
                                  {dt?.label}
                                  {d.expiry_date && <s.icon className={cn('size-3', toneText[s.tone])} />}
                                </div>
                              </div>
                            </button>
                          </DocHover>
                        );
                      })}
                    </div>
                  )}
                  {t.a.pages.length > 0 && (
                    <div className="flex flex-wrap gap-1.5">
                      {t.a.pages.map((p) => (
                        <PageHover key={p.id} id={p.id}>
                          <button onClick={() => go({ name: 'page', id: p.id })} className="flex h-7 items-center gap-1.5 rounded-md border border-border bg-card px-2 text-[12.5px] hover:bg-hover">
                            <NotebookText className="size-3.5 text-faint" /> {p.title}
                          </button>
                        </PageHover>
                      ))}
                    </div>
                  )}
                  <div className="flex items-center gap-2">
                    <details className="group flex-1 text-[12px] text-faint">
                      <summary className="flex cursor-pointer list-none items-center gap-1 hover:text-muted-foreground">
                        <ChevronRight className="size-3 transition group-open:rotate-90" />
                        {t.a.steps.length} {t.a.steps.length === 1 ? 'search' : 'searches'}
                        {t.ms ? ` · ${(t.ms / 1000).toFixed(1)} s` : ''}
                      </summary>
                      <div className="mt-1 space-y-0.5 pl-4 font-mono text-[11.5px]">
                        {t.a.steps.map((s, j) => (
                          <div key={j}>{s}</div>
                        ))}
                      </div>
                    </details>
                    <Button size="sm" variant="ghost" onClick={() => void saveAsPage(t)}>
                      <FilePlus2 className="size-3.5" /> Save as page
                    </Button>
                  </div>
                </div>
              )}
            </div>
          ))}
          <div ref={end} />
        </div>
      </div>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void ask(q);
        }}
        className="shrink-0 border-t border-border p-4"
      >
        <div className="relative mx-auto max-w-[760px]">
          <input
            autoFocus
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Ask about your documents…"
            className="h-11 w-full rounded-lg border border-input bg-card pl-3 pr-12 text-[14px] shadow-xs outline-none placeholder:text-faint focus:border-ring focus:ring-2 focus:ring-ring/25"
          />
          <button type="submit" disabled={!q.trim() || busy} aria-label="Ask" className="absolute right-1.5 top-1.5 flex size-8 items-center justify-center rounded-md bg-signal text-white disabled:opacity-40 dark:text-black">
            {busy ? <LoaderCircle className="size-4 animate-spin" /> : <ArrowUp className="size-4" />}
          </button>
        </div>
        <div className="mx-auto mt-1.5 max-w-[760px] text-[11.5px] text-faint">
          <Pill className="mr-1">local</Pill> Answers come from your vault. Check important numbers in the document itself.
        </div>
      </form>
    </div>
  );
}
