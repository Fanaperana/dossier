// Details for the [[ link picker that tell apart documents or pages with the same title.

import type { DocSummary, PageSummary } from '@/lib/api';
import { relative } from '@/lib/utils';

const norm = (t: string) => t.trim().toLowerCase();

/**
 * Add to each detail whatever tells apart items that share a title: the first of `keys` whose
 * values differ inside the group, then the next, until every detail in the group is unique.
 * The short id is the last resort, so two items never look the same.
 */
function disambiguate<T extends { id: string; title: string }>(items: T[], base: (x: T) => string, keys: ((x: T) => string | null)[]): string[] {
  const out = items.map(base);
  const groups = new Map<string, number[]>();
  items.forEach((x, i) => groups.set(norm(x.title), [...(groups.get(norm(x.title)) ?? []), i]));
  for (const idx of groups.values()) {
    if (idx.length < 2) continue;
    for (const key of [...keys, (x: T) => `#${x.id.slice(0, 6)}`]) {
      const vals = idx.map((i) => key(items[i]!));
      if (new Set(vals).size < 2) continue;
      idx.forEach((i, j) => vals[j] && (out[i] = `${out[i]} · ${vals[j]}`));
      if (new Set(idx.map((i) => out[i])).size === idx.length) break;
    }
  }
  return out;
}

/**
 * Picker details for documents: the type, and for documents with the same title also the
 * holder, country, the end of the number or the expiry year, or a short id.
 */
export function docDetails(docs: DocSummary[], typeLabel: (id: string) => string): string[] {
  return disambiguate(docs, (d) => typeLabel(d.doc_type), [
    (d) => d.holder,
    (d) => d.country,
    (d) => (d.doc_number ? `…${d.doc_number.slice(-4)}` : null),
    (d) => (d.expiry_date ? `until ${d.expiry_date.slice(0, 4)}` : null),
    (d) => d.file_name,
  ]);
}

/** Picker details for pages: "Page", and for pages with the same title when each was edited. */
export function pageDetails(pages: PageSummary[]): string[] {
  return disambiguate(pages, () => 'Page', [(p) => `edited ${relative(p.updated_at)}`]);
}
