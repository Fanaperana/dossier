import Markdoc, { type Config, type RenderableTreeNode } from '@markdoc/markdoc';
import React, { memo, type ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { LINK_RE, LinkChip, type LinkKind } from './links';
import './editor.css';

function Link({ href, children }: { href: string; children: ReactNode }) {
  const safe = /^(https?:|mailto:)/i.test(href);
  return safe ? (
    <a href={href} target="_blank" rel="noreferrer noopener">
      {children}
    </a>
  ) : (
    <span>{children}</span>
  );
}

const config: Config = {
  nodes: {
    link: { render: 'Link', attributes: { href: { type: String } } },
  },
};

/** Markdoc splits text at brackets; join neighbouring strings so [[links]] are whole again. */
function joinStrings(children: RenderableTreeNode[]): RenderableTreeNode[] {
  const out: RenderableTreeNode[] = [];
  for (const c of children) {
    const prev = out[out.length - 1];
    if (typeof c === 'string' && typeof prev === 'string') out[out.length - 1] = prev + c;
    else out.push(c);
  }
  return out;
}

function splitLinks(text: string): RenderableTreeNode[] {
  const out: RenderableTreeNode[] = [];
  let last = 0;
  for (const m of text.matchAll(LINK_RE)) {
    if (m.index! > last) out.push(text.slice(last, m.index));
    out.push(new Markdoc.Tag('Chip', { kind: m[1], id: m[2], label: m[3] ?? '' }, []));
    last = m.index! + m[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/** Links become chips; "[ ]"/"[x]" at the start of a list item become checkboxes. */
function enrich(node: RenderableTreeNode): RenderableTreeNode | RenderableTreeNode[] {
  if (typeof node === 'string') return /\[\[(file|page):/.test(node) ? splitLinks(node) : node;
  if (!Markdoc.Tag.isTag(node)) return node;
  if (node.name === 'pre' || node.name === 'code' || node.name === 'Link') return node;
  let children = joinStrings(node.children);
  let attributes = node.attributes;
  if (node.name === 'li') {
    const first = children[0];
    const m = typeof first === 'string' ? /^\[( |x|X)\]\s?/.exec(first) : null;
    if (m && typeof first === 'string') {
      children = [new Markdoc.Tag('Check', { done: m[1] !== ' ' }, []), first.slice(m[0].length), ...children.slice(1)];
      attributes = { ...attributes, class: 'pg-task' };
    }
  }
  return new Markdoc.Tag(node.name, attributes, children.flatMap((c) => enrich(c)));
}

/** Render a page body with Markdoc. Raw HTML is not rendered. */
export const MarkdocView = memo(function MarkdocView({ source, onOpen, className }: { source: string; onOpen(kind: LinkKind, id: string): void; className?: string }) {
  if (!source.trim()) return <p className="text-faint">This page is empty.</p>;
  const tree = enrich(Markdoc.transform(Markdoc.parse(source), config));
  const components = {
    Link,
    Chip: ({ kind, id, label }: { kind: LinkKind; id: string; label: string }) => <LinkChip kind={kind} id={id} label={label} onOpen={onOpen} />,
    Check: ({ done }: { done: boolean }) => <span className="pg-check" data-done={String(done)} aria-checked={done} role="checkbox" />,
  };
  return <div className={cn('page-prose', className)}>{Markdoc.renderers.react(tree as RenderableTreeNode, React, { components })}</div>;
});
