/**
 * The page body editor: CodeMirror 6 with a Notion-like live preview.
 * - Markdown marks hide away from the cursor; bullets, checkboxes and rules draw as widgets.
 * - `[[file:..]]` / `[[page:..]]` links draw as chips; typing `[[` opens a picker over
 *   documents and pages; `/` opens a block menu.
 * - Pasted files and screenshots go into the vault and come back as links.
 */
import { autocompletion, completionKeymap, startCompletion, type Completion, type CompletionContext, type CompletionResult } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { HighlightStyle, syntaxHighlighting, syntaxTree } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
import { EditorState, type Extension, type Range } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin, WidgetType, drawSelection, dropCursor, keymap, placeholder as cmPlaceholder, type DecorationSet, type ViewUpdate } from '@codemirror/view';
import { tags as t } from '@lezer/highlight';
import { forwardRef, useEffect, useImperativeHandle, useRef, useState } from 'react';
import { api, type DocSummary, type PageSummary } from '@/lib/api';
import { rankGroups } from './link-rank';
import { FloatingLinkCard, LINK_RE, SVG, docDetails, pageDetails, type LinkKind } from './links';
import './editor.css';

const highlight = HighlightStyle.define([
  { tag: t.strong, fontWeight: '650' },
  { tag: t.emphasis, fontStyle: 'italic' },
  { tag: t.strikethrough, textDecoration: 'line-through', color: 'var(--faint)' },
  { tag: t.link, color: 'var(--signal)', textDecoration: 'underline' },
  { tag: t.url, color: 'var(--faint)' },
  { tag: t.monospace, fontFamily: 'var(--font-mono)', fontSize: '0.86em', color: 'var(--red)' },
  { tag: [t.processingInstruction, t.contentSeparator], color: 'var(--faint)' },
  { tag: [t.keyword, t.operatorKeyword], color: 'var(--purple)' },
  { tag: [t.string, t.special(t.string)], color: 'var(--green)' },
  { tag: [t.number, t.bool, t.null, t.atom], color: 'var(--blue)' },
  { tag: [t.comment, t.meta], color: 'var(--faint)' },
]);

/* Widgets ------------------------------------------------------------- */

class ChipWidget extends WidgetType {
  constructor(
    readonly kind: LinkKind,
    readonly id: string,
    readonly label: string,
  ) {
    super();
  }
  eq(o: ChipWidget) {
    return o.kind === this.kind && o.id === this.id && o.label === this.label;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'pg-chip';
    el.dataset.kind = this.kind;
    el.dataset.id = this.id;
    el.innerHTML = SVG[this.kind];
    const text = document.createElement('span');
    text.textContent = this.label || 'Untitled';
    el.appendChild(text);
    return el;
  }
  ignoreEvent() {
    return false;
  }
}

class BulletWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'pg-bullet';
    el.textContent = '•';
    return el;
  }
}

class CheckWidget extends WidgetType {
  constructor(
    readonly done: boolean,
    readonly pos: number,
  ) {
    super();
  }
  eq(o: CheckWidget) {
    return o.done === this.done && o.pos === this.pos;
  }
  toDOM(view: EditorView) {
    const el = document.createElement('span');
    el.className = 'pg-check';
    el.dataset.done = String(this.done);
    el.setAttribute('role', 'checkbox');
    el.setAttribute('aria-checked', String(this.done));
    el.addEventListener('mousedown', (e) => {
      e.preventDefault();
      // The marker is "[ ]" or "[x]": the letter sits one after the start.
      view.dispatch({ changes: { from: this.pos + 1, to: this.pos + 2, insert: this.done ? ' ' : 'x' } });
    });
    return el;
  }
  ignoreEvent() {
    return true;
  }
}

class RuleWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'pg-hr';
    return el;
  }
}

/* Live preview -------------------------------------------------------- */

const hidden = Decoration.replace({});
const lineDeco = (cls: string) => Decoration.line({ class: cls });

function preview(view: EditorView): DecorationSet {
  const { state } = view;
  const active = new Set<number>();
  for (const r of state.selection.ranges) {
    for (let i = state.doc.lineAt(r.from).number; i <= state.doc.lineAt(r.to).number; i++) active.add(i);
  }
  const touches = (from: number, to: number) => state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  const out: Range<Decoration>[] = [];
  // Mark decorations (styling only) stay out of the overlap check below: a ticked item's
  // strike-through mark spans the line and would otherwise drop every link chip on it.
  const marks: Range<Decoration>[] = [];
  const lineClass = new Map<number, string>();
  const addLine = (pos: number, cls: string) => {
    const l = state.doc.lineAt(pos);
    lineClass.set(l.from, `${lineClass.get(l.from) ?? ''} ${cls}`.trim());
  };
  const codeRanges: [number, number][] = [];

  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: (node) => {
        const name = node.name;
        const ln = state.doc.lineAt(node.from);
        const isActive = active.has(ln.number);
        if (/^ATXHeading[1-6]$/.test(name)) addLine(node.from, `pg-h${Math.min(3, Number(name.slice(-1)))}`);
        else if (name === 'Blockquote') {
          for (let p = node.from; p <= node.to; ) {
            const l = state.doc.lineAt(p);
            addLine(l.from, 'pg-quote');
            p = l.to + 1;
          }
        } else if (name === 'FencedCode') {
          codeRanges.push([node.from, node.to]);
          for (let p = node.from; p <= node.to; ) {
            const l = state.doc.lineAt(p);
            addLine(l.from, l.from === node.from || l.to === node.to ? 'pg-code pg-code-edge' : 'pg-code');
            p = l.to + 1;
          }
          return false;
        } else if (name === 'HorizontalRule' && !isActive) out.push(Decoration.replace({ widget: new RuleWidget() }).range(node.from, node.to));
        else if (isActive) return;
        else if (name === 'HeaderMark') out.push(hidden.range(node.from, Math.min(ln.to, node.to + 1)));
        else if (name === 'EmphasisMark' || name === 'CodeMark' || name === 'StrikethroughMark') out.push(hidden.range(node.from, node.to));
        else if (name === 'QuoteMark') out.push(hidden.range(node.from, Math.min(ln.to, node.to + 1)));
        else if (name === 'ListMark' && node.node.parent?.parent?.name === 'BulletList') {
          const task = node.node.nextSibling?.name === 'Task';
          if (task) out.push(hidden.range(node.from, Math.min(ln.to, node.to + 1)));
          else out.push(Decoration.replace({ widget: new BulletWidget() }).range(node.from, node.to));
        } else if (name === 'TaskMarker') {
          const done = /x/i.test(state.doc.sliceString(node.from, node.to));
          out.push(Decoration.replace({ widget: new CheckWidget(done, node.from) }).range(node.from, Math.min(ln.to, node.to + 1)));
          if (done) marks.push(Decoration.mark({ class: 'pg-task-done' }).range(Math.min(ln.to, node.to + 1), ln.to));
        }
      },
    });
    // Link chips, outside code blocks, when the cursor is not on them.
    for (let pos = from; pos <= to; ) {
      const l = state.doc.lineAt(pos);
      for (const m of l.text.matchAll(LINK_RE)) {
        const a = l.from + m.index!;
        const z = a + m[0].length;
        if (touches(a, z) || codeRanges.some(([c0, c1]) => a >= c0 && z <= c1)) continue;
        out.push(Decoration.replace({ widget: new ChipWidget(m[1] as LinkKind, m[2]!, m[3] ?? '') }).range(a, z));
      }
      pos = l.to + 1;
    }
  }
  for (const [pos, cls] of lineClass) out.push(lineDeco(cls).range(pos));
  out.sort((a, b) => a.from - b.from || a.value.startSide - b.value.startSide);
  // Replacing ranges must not overlap.
  const clean: Range<Decoration>[] = [];
  let last = -1;
  for (const r of out) {
    const replaces = r.from !== r.to;
    if (replaces && r.from < last) continue;
    if (replaces) last = r.to;
    clean.push(r);
  }
  return Decoration.set([...clean, ...marks], true);
}

const previewPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = preview(view);
    }
    update(u: ViewUpdate) {
      if (u.docChanged || u.viewportChanged || u.selectionSet) this.decorations = preview(u.view);
    }
  },
  { decorations: (v) => v.decorations },
);

/* Completion: [[ links and / blocks ------------------------------------ */

type Opt = Completion & { glyph?: string; svg?: LinkKind };

interface Ctx {
  typeLabel(id: string): string;
  onAskAi(): void;
}

function linkSource(getCtx: () => Ctx) {
  return async (cx: CompletionContext): Promise<CompletionResult | null> => {
    const line = cx.state.doc.lineAt(cx.pos);
    const before = line.text.slice(0, cx.pos - line.from);
    const m = /\[\[(?:(file|page):)?([^[\]\n|:]*)$/.exec(before);
    if (!m) return null;
    const kind = m[1] as LinkKind | undefined;
    const from = cx.pos - m[0].length + 2;
    let found: { docs: DocSummary[]; pages: PageSummary[] };
    try {
      found = await api.searchAll(m[2]!.trim(), 30);
    } catch {
      return null;
    }
    if (cx.aborted) return null;
    // Search also returns loosely related items (a "pass" query finds a parking permit by meaning):
    // show the ones named like the query, and the rest only when none is.
    const typeLabel = getCtx().typeLabel;
    const [docs, pages] = rankGroups<DocSummary | PageSummary>(m[2]!, [
      { items: found.docs, fields: (d) => [d.title, typeLabel((d as DocSummary).doc_type), (d as DocSummary).holder] },
      { items: found.pages, fields: (p) => [p.title] },
    ]);
    found = { docs: (docs as DocSummary[]).slice(0, 12), pages: (pages as PageSummary[]).slice(0, 12) };
    const apply = (k: LinkKind, id: string, title: string) => (view: EditorView, _c: Completion, f: number, to: number) => {
      const end = view.state.doc.sliceString(to, to + 2) === ']]' ? to + 2 : to;
      const insert = `${k}:${id}|${title.replace(/[\]|\n]/g, ' ').trim()}]]`;
      view.dispatch({ changes: { from: f, to: end, insert }, selection: { anchor: f + insert.length } });
    };
    const options: Opt[] = [];
    if (kind !== 'page') {
      const details = docDetails(found.docs, typeLabel);
      found.docs.forEach((d, i) => options.push({ label: d.title, detail: details[i], section: 'Documents', svg: 'file', apply: apply('file', d.id, d.title) }));
    }
    if (kind !== 'file') {
      const details = pageDetails(found.pages);
      found.pages.forEach((p, i) => options.push({ label: p.title, detail: details[i], section: 'Pages', glyph: p.icon || undefined, svg: p.icon ? undefined : 'page', apply: apply('page', p.id, p.title) }));
    }
    if (!options.length) options.push({ label: 'No match', detail: 'Type other words', apply: () => {} });
    return { from, options, filter: false };
  };
}

interface SlashItem {
  label: string;
  detail: string;
  glyph: string;
  insert?: string;
  then?: 'link-file' | 'link-page' | 'ai';
}

const SLASH: SlashItem[] = [
  { label: 'Heading 1', detail: '#', glyph: 'H1', insert: '# ' },
  { label: 'Heading 2', detail: '##', glyph: 'H2', insert: '## ' },
  { label: 'Heading 3', detail: '###', glyph: 'H3', insert: '### ' },
  { label: 'Bulleted list', detail: '-', glyph: '•', insert: '- ' },
  { label: 'Numbered list', detail: '1.', glyph: '1.', insert: '1. ' },
  { label: 'Checklist', detail: '- [ ]', glyph: '☐', insert: '- [ ] ' },
  { label: 'Quote', detail: '>', glyph: '❝', insert: '> ' },
  { label: 'Divider', detail: '---', glyph: '—', insert: '---\n' },
  { label: 'Code', detail: '```', glyph: '{}', insert: '```\n\n```' },
  { label: 'Table', detail: '| |', glyph: '▦', insert: '| Item | Notes |\n| --- | --- |\n|  |  |\n' },
  { label: 'Link to document', detail: '[[file:', glyph: '📎', insert: '[[file:', then: 'link-file' },
  { label: 'Link to page', detail: '[[page:', glyph: '📄', insert: '[[page:', then: 'link-page' },
  { label: 'Ask AI', detail: 'write for me', glyph: '✦', then: 'ai' },
];

function slashSource(getCtx: () => Ctx) {
  return (cx: CompletionContext): CompletionResult | null => {
    const line = cx.state.doc.lineAt(cx.pos);
    const before = line.text.slice(0, cx.pos - line.from);
    const m = /(?:^|\s)\/([\w ]{0,20})$/.exec(before);
    if (!m || /\[\[/.test(before.slice(-30))) return null;
    // The range starts after the slash so "/che" filters on "che"; apply removes the slash too.
    const from = cx.pos - m[1]!.length;
    return {
      from,
      filter: true,
      options: SLASH.map(
        (s): Opt => ({
          label: s.label,
          detail: s.detail,
          glyph: s.glyph,
          apply: (view, _c, afterSlash, to) => {
            const f = afterSlash - 1;
            if (s.then === 'ai') {
              view.dispatch({ changes: { from: f, to, insert: '' } });
              getCtx().onAskAi();
              return;
            }
            const insert = s.insert ?? '';
            // Blocks start on their own line.
            const lineStart = view.state.doc.lineAt(f).from;
            const pre = f > lineStart && s.then === undefined ? '\n' : '';
            view.dispatch({ changes: { from: f, to, insert: pre + insert }, selection: { anchor: f + pre.length + (s.label === 'Code' ? 4 : insert.length) } });
            if (s.then) setTimeout(() => startCompletion(view), 0);
          },
        }),
      ),
    };
  };
}

const optionIcon = {
  render(c: Completion) {
    const o = c as Opt;
    const el = document.createElement('span');
    el.className = 'pg-opt-icon';
    if (o.svg) el.innerHTML = SVG[o.svg];
    else el.textContent = o.glyph ?? '';
    return el;
  },
  position: 20,
};

/* React wrapper ------------------------------------------------------- */

export interface PageCodeEditorHandle {
  focus(): void;
  /** Insert at the cursor, or replace the selection. */
  insert(text: string): void;
  selection(): string;
  setValue(text: string): void;
  /** Open the [[ picker at the cursor. */
  startLink(kind?: LinkKind): void;
}

export interface PageCodeEditorProps {
  value: string;
  onChange(text: string): void;
  onSave(): void;
  onOpenLink(kind: LinkKind, id: string): void;
  onAskAi(): void;
  /** Files pasted into the editor: add them to the vault and return the link text to insert. */
  onPasteFiles(files: File[]): Promise<string>;
  typeLabel(id: string): string;
  placeholder?: string;
}

export const PageCodeEditor = forwardRef<PageCodeEditorHandle, PageCodeEditorProps>(function PageCodeEditor(props, ref) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const [hover, setHover] = useState<{ kind: LinkKind; id: string; rect: DOMRect } | null>(null);
  const hideTimer = useRef<number | null>(null);
  // Before the user has put the cursor anywhere it sits at 0: AI text then goes at the end, not above the page.
  const placed = useRef(false);

  useImperativeHandle(ref, () => ({
    focus: () => view.current?.focus(),
    insert: (text) => {
      const v = view.current;
      if (!v) return;
      const r = placed.current ? v.state.selection.main : { from: v.state.doc.length, to: v.state.doc.length };
      v.dispatch({ changes: { from: r.from, to: r.to, insert: text }, selection: { anchor: r.from + text.length }, scrollIntoView: true });
      v.focus();
    },
    selection: () => {
      const v = view.current;
      if (!v) return '';
      const r = v.state.selection.main;
      return v.state.sliceDoc(r.from, r.to);
    },
    setValue: (text) => {
      const v = view.current;
      if (v && v.state.doc.toString() !== text) v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: text } });
    },
    startLink: (kind) => {
      const v = view.current;
      if (!v) return;
      const r = v.state.selection.main;
      const insert = kind ? `[[${kind}:` : '[[';
      v.dispatch({ changes: { from: r.from, to: r.to, insert }, selection: { anchor: r.from + insert.length } });
      v.focus();
      setTimeout(() => startCompletion(v), 0);
    },
  }));

  useEffect(() => {
    if (!host.current) return;
    const ctx = (): Ctx => ({ typeLabel: (id) => latest.current.typeLabel(id), onAskAi: () => latest.current.onAskAi() });
    const extensions: Extension[] = [
      history(),
      drawSelection(),
      dropCursor(),
      EditorView.lineWrapping,
      markdown({ base: markdownLanguage, codeLanguages: languages }),
      syntaxHighlighting(highlight),
      previewPlugin,
      search({ top: true }),
      highlightSelectionMatches(),
      autocompletion({ override: [linkSource(ctx), slashSource(ctx)], icons: false, addToOptions: [optionIcon], activateOnTyping: true }),
      keymap.of([
        { key: 'Mod-s', preventDefault: true, run: () => (latest.current.onSave(), true) },
        indentWithTab,
        ...completionKeymap,
        ...searchKeymap,
        ...historyKeymap,
        ...defaultKeymap,
      ]),
      EditorView.domEventHandlers({
        focus() {
          placed.current = true;
          return false;
        },
        mousedown(e) {
          const chip = (e.target as HTMLElement).closest<HTMLElement>('.pg-chip');
          if (!chip?.dataset.id) return false;
          e.preventDefault();
          setHover(null);
          latest.current.onOpenLink(chip.dataset.kind as LinkKind, chip.dataset.id);
          return true;
        },
        mouseover(e) {
          const chip = (e.target as HTMLElement).closest<HTMLElement>('.pg-chip');
          if (!chip?.dataset.id) return false;
          if (hideTimer.current) window.clearTimeout(hideTimer.current);
          const { kind, id } = chip.dataset as { kind: LinkKind; id: string };
          setHover((h) => (h && h.id === id ? h : { kind, id, rect: chip.getBoundingClientRect() }));
          return false;
        },
        mouseout(e) {
          if (!(e.target as HTMLElement).closest('.pg-chip')) return false;
          hideTimer.current = window.setTimeout(() => setHover(null), 250);
          return false;
        },
        paste(e, v) {
          const data = e.clipboardData;
          if (!data) return false;
          const files = [...data.files].length ? [...data.files] : [...data.items].filter((i) => i.kind === 'file').map((i) => i.getAsFile()).filter((f): f is File => !!f);
          if (!files.length) return false;
          e.preventDefault();
          const at = v.state.selection.main.from;
          void latest.current.onPasteFiles(files).then((text) => {
            if (!text) return;
            const pos = Math.min(at, v.state.doc.length);
            v.dispatch({ changes: { from: pos, insert: text }, selection: { anchor: pos + text.length } });
          });
          return true;
        },
      }),
      EditorView.updateListener.of((u) => {
        if (!u.docChanged) return;
        latest.current.onChange(u.state.doc.toString());
        // "[[" typed in one go still opens the picker.
        if (u.transactions.some((tr) => tr.isUserEvent('input'))) {
          const pos = u.state.selection.main.head;
          const l = u.state.doc.lineAt(pos);
          const before = l.text.slice(0, pos - l.from);
          // "[[" link picker, and the "/" block menu at the start of a line or after a space.
          if (/\[\[[^[\]\n|]*$/.test(before) || /(?:^|\s)\/[\w ]{0,20}$/.test(before)) setTimeout(() => startCompletion(u.view), 0);
        }
      }),
      EditorView.contentAttributes.of({ 'aria-label': 'Page text', spellcheck: 'true' }),
    ];
    if (latest.current.placeholder) extensions.push(cmPlaceholder(latest.current.placeholder));
    const v = new EditorView({ parent: host.current, state: EditorState.create({ doc: latest.current.value, extensions }) });
    view.current = v;
    return () => {
      v.destroy();
      view.current = null;
    };
    // Created once; later values come through setValue.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <>
      <div ref={host} className="page-cm" />
      {hover && (
        <FloatingLinkCard
          kind={hover.kind}
          id={hover.id}
          rect={hover.rect}
          onEnter={() => hideTimer.current && window.clearTimeout(hideTimer.current)}
          onLeave={() => setHover(null)}
        />
      )}
    </>
  );
});
