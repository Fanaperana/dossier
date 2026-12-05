/** Notion-like page editor: CodeMirror + Markdoc, [[file:]] / [[page:]] links, tags, AI writing. */
export function PageEditor({ id }: { id: string }) {
  return <div className="p-8 text-[13px] text-muted-foreground">Page {id}</div>;
}

/** All pages, newest first, optionally by tag. */
export function PagesList({ tag }: { tag?: string }) {
  return <div className="p-8 text-[13px] text-muted-foreground">Pages {tag}</div>;
}
