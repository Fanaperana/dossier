// Word files: a formatted preview (mammoth turns .docx into HTML) and "Open as page".

import mammoth from 'mammoth';
import { FileText, LoaderCircle } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, fileUrl } from '@/lib/api';
import { message } from '@/lib/utils';
import './editor/editor.css';

async function fetchBytes(src: string) {
  const res = await fetch(src);
  if (!res.ok) throw new Error(res.status === 423 ? 'The vault is locked.' : 'The file could not be read.');
  return res.arrayBuffer();
}

/** Keep the document's structure, drop anything active: scripts, styles, frames, events, odd links. */
function sanitize(html: string) {
  const doc = new DOMParser().parseFromString(`<div>${html}</div>`, 'text/html');
  doc.querySelectorAll('script, style, iframe, object, embed, link, meta, form, input, button').forEach((n) => n.remove());
  doc.querySelectorAll('*').forEach((el) => {
    for (const a of [...el.attributes]) {
      const n = a.name.toLowerCase();
      if (n.startsWith('on') || n === 'style' || n === 'srcset') el.removeAttribute(a.name);
      if (n === 'href' && !/^(https?:|mailto:|#)/i.test(a.value)) el.removeAttribute(a.name);
      if (n === 'src' && !/^data:image\//i.test(a.value)) el.removeAttribute(a.name);
    }
    if (el.tagName === 'A') {
      el.setAttribute('target', '_blank');
      el.setAttribute('rel', 'noreferrer noopener');
    }
  });
  return doc.body.firstElementChild?.innerHTML ?? '';
}

/** A Word file on a white page, as it would print. */
export function DocxPreview({ src }: { src: string }) {
  const [state, setState] = useState<{ html?: string; error?: string }>({});
  useEffect(() => {
    let live = true;
    setState({});
    (async () => {
      try {
        const out = await mammoth.convertToHtml({ arrayBuffer: await fetchBytes(src) });
        if (live) setState({ html: sanitize(out.value) });
      } catch (e) {
        if (live) setState({ error: message(e) });
      }
    })();
    return () => {
      live = false;
    };
  }, [src]);
  return (
    <div className="paper-bg p-4">
      <div className="doc-page mx-auto min-h-40 max-w-[720px] rounded-sm px-10 py-8">
        {state.error ? (
          <div className="flex items-center gap-2 text-[13px] text-[#b42318]"><FileText className="size-4" /> {state.error}</div>
        ) : state.html === undefined ? (
          <div className="flex items-center gap-2 text-[13px] text-black/50"><LoaderCircle className="size-4 animate-spin" /> Opening…</div>
        ) : state.html.trim() ? (
          <div className="docx-paper" dangerouslySetInnerHTML={{ __html: state.html }} />
        ) : (
          <div className="text-[13px] text-black/50">This Word file has no text.</div>
        )}
      </div>
    </div>
  );
}

/** Simple HTML (from mammoth) to Markdown: headings, paragraphs, bold/italic, lists, tables, links. */
export function htmlToMarkdown(html: string): string {
  const root = new DOMParser().parseFromString(`<div>${sanitize(html)}</div>`, 'text/html').body.firstElementChild;
  if (!root) return '';
  const inline = (n: Node): string => {
    if (n.nodeType === Node.TEXT_NODE) return (n.textContent ?? '').replace(/\s+/g, ' ');
    if (!(n instanceof HTMLElement)) return '';
    const inner = [...n.childNodes].map(inline).join('');
    switch (n.tagName) {
      case 'STRONG':
      case 'B':
        return inner.trim() ? `**${inner.trim()}**` : '';
      case 'EM':
      case 'I':
        return inner.trim() ? `*${inner.trim()}*` : '';
      case 'A':
        return n.getAttribute('href') ? `[${inner}](${n.getAttribute('href')})` : inner;
      case 'BR':
        return '\n';
      case 'IMG':
        return '';
      default:
        return inner;
    }
  };
  const block = (n: Element, depth = 0): string[] => {
    const tag = n.tagName;
    if (/^H[1-6]$/.test(tag)) return [`${'#'.repeat(Math.min(3, Number(tag[1])))} ${inline(n).trim()}`, ''];
    if (tag === 'P') {
      const t = inline(n).trim();
      return t ? [t, ''] : [];
    }
    if (tag === 'UL' || tag === 'OL') {
      const out: string[] = [];
      [...n.children].forEach((li, i) => {
        const nested = [...li.children].filter((c) => c.tagName === 'UL' || c.tagName === 'OL');
        const text = [...li.childNodes].filter((c) => !(c instanceof HTMLElement && (c.tagName === 'UL' || c.tagName === 'OL'))).map(inline).join('').trim();
        out.push(`${'  '.repeat(depth)}${tag === 'OL' ? `${i + 1}.` : '-'} ${text}`);
        nested.forEach((c) => out.push(...block(c, depth + 1).filter(Boolean)));
      });
      return depth ? out : [...out, ''];
    }
    if (tag === 'TABLE') {
      const rows = [...n.querySelectorAll('tr')].map((tr) => [...tr.children].map((c) => inline(c).trim().replace(/\|/g, '/')));
      if (!rows.length) return [];
      const w = Math.max(...rows.map((r) => r.length));
      const line = (r: string[]) => `| ${Array.from({ length: w }, (_, i) => r[i] ?? '').join(' | ')} |`;
      return [line(rows[0]!), `| ${Array(w).fill('---').join(' | ')} |`, ...rows.slice(1).map(line), ''];
    }
    if (tag === 'BLOCKQUOTE') return [...inline(n).trim().split('\n').map((l) => `> ${l}`), ''];
    return [...n.children].flatMap((c) => block(c, depth));
  };
  return [...root.children].flatMap((c) => block(c)).join('\n').replace(/\n{3,}/g, '\n\n').trim();
}

/** Turn a Word document in the vault into a page that links back to it. Returns the page id. */
export async function openDocxAsPage(docId: string, title: string, tags: string[]): Promise<string> {
  const out = await mammoth.convertToHtml({ arrayBuffer: await fetchBytes(fileUrl(docId, 'file')) });
  const body = `Converted from [[file:${docId}|${title.replace(/[\]|\n]/g, ' ')}]]\n\n${htmlToMarkdown(out.value)}\n`;
  const res = await api.apply({ op: 'save_page', page: { id: '', title, icon: '📄', body, tags, starred: false } });
  return String(res.id);
}
