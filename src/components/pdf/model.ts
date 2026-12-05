// Editor state for the PDF editor. Everything is plain data so undo/redo is a stack of snapshots.
//
// Coordinates: every page has an unrotated size (W x H points, from its MediaBox) and a
// rotation (0/90/180/270, clockwise, like the PDF /Rotate key). Annotations live in the
// unrotated page space with a top-left origin, in points. The page and its overlay are
// rotated together on screen, so what you see is what the saved PDF shows. Text and images
// get a counter-rotation (`rot`) when they are placed on a rotated page, so they read upright.

import { useCallback, useRef, useState } from 'react';

export type Rotation = 0 | 90 | 180 | 270;

export type PageSource =
  | { kind: 'pdf'; srcId: string; index: number }
  | { kind: 'blank' }
  | { kind: 'image'; assetId: string };

export interface PageItem {
  key: string;
  src: PageSource;
  rotation: Rotation;
  /** Unrotated size in points. */
  width: number;
  height: number;
  /** MediaBox origin (most PDFs: 0, 0). */
  ox: number;
  oy: number;
}

export type AnnotKind = 'text' | 'highlight' | 'rect' | 'ink' | 'image' | 'redact';

export interface Annotation {
  id: string;
  pageKey: string;
  kind: AnnotKind;
  /** Top-left anchor and size in unrotated page points (for ink: the bounding box). */
  x: number;
  y: number;
  w: number;
  h: number;
  /** Clockwise rotation around the anchor (text and images only). */
  rot: Rotation;
  color: string;
  /** text */
  text?: string;
  fontSize?: number;
  /** Text font; Thai and other non-Latin text always uses the embedded Thai/Latin font. */
  font?: FontFamily;
  border?: boolean;
  /** ink: points in page space */
  points?: [number, number][];
  strokeWidth?: number;
  /** image */
  assetId?: string;
}

export interface Asset {
  bytes: Uint8Array;
  mime: 'image/png' | 'image/jpeg';
  /** Pixel size, for the default placement aspect. */
  w: number;
  h: number;
}

export interface EditorState {
  pages: PageItem[];
  annots: Annotation[];
  form: Record<string, string>;
  /** Font for filled-in form values (default sans). */
  formFont?: FontFamily;
}

/** The three PDF base fonts. Mono (Courier) gives the typed look of a paper government form. */
export type FontFamily = 'sans' | 'serif' | 'mono';

export const FONTS: { id: FontFamily; label: string; css: string }[] = [
  { id: 'sans', label: 'Sans', css: 'Helvetica, Arial, "Leelawadee UI", sans-serif' },
  { id: 'serif', label: 'Serif', css: '"Times New Roman", Times, "Leelawadee UI", serif' },
  { id: 'mono', label: 'Mono', css: '"Courier New", Courier, "Leelawadee UI", monospace' },
];

/** The on-screen CSS font that matches what the saved PDF uses. */
export const fontCss = (f: FontFamily | undefined) => (FONTS.find((x) => x.id === f) ?? FONTS[0]!).css;

export type Tool = 'select' | 'text' | 'date' | 'highlight' | 'rect' | 'ink' | 'redact' | 'signature' | 'image';

export const uid = () => Math.random().toString(36).slice(2, 10) + Date.now().toString(36).slice(-4);

/** Size on screen after rotation. */
export function displaySize(p: PageItem) {
  return p.rotation % 180 === 0 ? { w: p.width, h: p.height } : { w: p.height, h: p.width };
}

/**
 * Convert a point given in the page box on screen (top-left origin, in points, after rotation)
 * into unrotated page space.
 */
export function toPage(p: PageItem, dx: number, dy: number): [number, number] {
  const { width: W, height: H } = p;
  switch (p.rotation) {
    case 90:
      return [dy, H - dx];
    case 180:
      return [W - dx, H - dy];
    case 270:
      return [W - dy, dx];
    default:
      return [dx, dy];
  }
}

/** Rotate a vector clockwise (y down) by a multiple of 90 degrees. */
export function rotVec([x, y]: [number, number], deg: number): [number, number] {
  switch (((deg % 360) + 360) % 360) {
    case 90:
      return [-y, x];
    case 180:
      return [-x, -y];
    case 270:
      return [y, -x];
    default:
      return [x, y];
  }
}

/** Box (in page space) covered by an annotation, for hit tests and selection frames. */
export function annotBounds(a: Annotation) {
  if (!a.rot) return { x: a.x, y: a.y, w: a.w, h: a.h };
  const corners = [
    [0, 0],
    [a.w, 0],
    [0, a.h],
    [a.w, a.h],
  ].map(([cx, cy]) => {
    const [vx, vy] = rotVec([cx!, cy!], a.rot);
    return [a.x + vx, a.y + vy];
  });
  const xs = corners.map((c) => c[0]!);
  const ys = corners.map((c) => c[1]!);
  return { x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) };
}

/**
 * Resize an ink drawing to a new box size: every stroke point scales from the top-left corner,
 * so the saved file (which draws `points`) matches the box. A flat side (a straight line) stays flat.
 */
export function scaleInk(a: Annotation, w: number, h: number): Annotation {
  const sx = a.w > 0 ? w / a.w : 1;
  const sy = a.h > 0 ? h / a.h : 1;
  const points = (a.points ?? []).map(([x, y]) => [a.x + (x - a.x) * sx, a.y + (y - a.y) * sy] as [number, number]);
  return { ...a, points, w: a.w > 0 ? w : 0, h: a.h > 0 ? h : 0 };
}

/** Counter-rotation so new text and images read upright on a rotated page. */
export function uprightFor(p: PageItem): Rotation {
  return ((360 - p.rotation) % 360) as Rotation;
}

export const COLORS = ['#111827', '#c2410c', '#1d4ed8', '#15803d', '#7e22ce', '#b91c1c'];
export const HIGHLIGHT = '#facc15';

/** Undo/redo over snapshots. `checkpoint` before a drag, `replace` while it moves. */
export function useHistory(initial: EditorState) {
  const [state, setState] = useState(initial);
  const past = useRef<EditorState[]>([]);
  const future = useRef<EditorState[]>([]);
  const [, force] = useState(0);
  const cur = useRef(initial);
  cur.current = state;

  const commit = useCallback((next: EditorState) => {
    past.current.push(cur.current);
    if (past.current.length > 200) past.current.shift();
    future.current = [];
    setState(next);
    force((n) => n + 1);
  }, []);
  const checkpoint = useCallback(() => {
    past.current.push(cur.current);
    future.current = [];
    force((n) => n + 1);
  }, []);
  const replace = useCallback((next: EditorState) => setState(next), []);
  const undo = useCallback(() => {
    const prev = past.current.pop();
    if (!prev) return;
    future.current.push(cur.current);
    setState(prev);
    force((n) => n + 1);
  }, []);
  const redo = useCallback(() => {
    const next = future.current.pop();
    if (!next) return;
    past.current.push(cur.current);
    setState(next);
    force((n) => n + 1);
  }, []);
  const reset = useCallback((s: EditorState) => {
    past.current = [];
    future.current = [];
    setState(s);
    force((n) => n + 1);
  }, []);
  return { state, commit, checkpoint, replace, undo, redo, reset, canUndo: past.current.length > 0, canRedo: future.current.length > 0, dirty: past.current.length > 0 };
}

export function hexToRgb01(hex: string): [number, number, number] {
  const h = hex.replace('#', '');
  const n = parseInt(h.length === 3 ? h.split('').map((c) => c + c).join('') : h, 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

export function todayText() {
  return new Date().toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
}
