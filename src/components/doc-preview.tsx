import { FileText, LoaderCircle, RotateCw, ZoomIn, ZoomOut } from 'lucide-react';
import * as pdfjs from 'pdfjs-dist';
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import { useEffect, useRef, useState } from 'react';
import { cn, message } from '@/lib/utils';
import { DocxPreview } from './docx-preview';
import { Button, Tip } from './ui';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

const WEB_IMAGES = ['jpg', 'jpeg', 'png', 'webp', 'gif', 'bmp'];
const MAX_PAGES = 30;

/** Shows a stored file. Bytes come decrypted from memory through the dossier:// protocol. */
export function DocPreview({ id, ext, text, className, src, viewSrc }: { id: string; ext: string; text?: string; className?: string; src: string; viewSrc?: string }) {
  const [zoom, setZoom] = useState(1);
  const [turn, setTurn] = useState(0);
  const [broken, setBroken] = useState(false);
  const image = WEB_IMAGES.includes(ext) || ['heic', 'heif', 'tif', 'tiff'].includes(ext);
  useEffect(() => {
    setZoom(1);
    setTurn(0);
    setBroken(false);
  }, [id]);
  if (ext === 'docx') return <DocxPreview src={src} />;
  if (!image && ext !== 'pdf') {
    return (
      <div className={cn('paper-bg p-4', className)}>
        <div className="doc-page mx-auto max-w-[680px] whitespace-pre-wrap rounded-sm p-6 font-sans text-[12.5px] leading-relaxed text-black/85">
          {text?.trim() || <span className="flex items-center gap-2 text-black/50"><FileText className="size-4" /> No preview for .{ext} files.</span>}
        </div>
      </div>
    );
  }
  return (
    <div className={cn('paper-bg relative', className)}>
      <div className="sticky top-0 z-10 flex justify-end gap-1 p-2">
        <div className="flex items-center gap-px rounded-md border border-border bg-card/90 p-0.5 shadow-xs backdrop-blur">
          <Tip label="Zoom out">
            <Button variant="ghost" size="icon-sm" aria-label="Zoom out" onClick={() => setZoom((z) => Math.max(0.5, z - 0.25))}><ZoomOut /></Button>
          </Tip>
          <span className="w-10 text-center text-[11px] tabular-nums text-muted-foreground">{Math.round(zoom * 100)}%</span>
          <Tip label="Zoom in">
            <Button variant="ghost" size="icon-sm" aria-label="Zoom in" onClick={() => setZoom((z) => Math.min(3, z + 0.25))}><ZoomIn /></Button>
          </Tip>
          {image && (
            <Tip label="Rotate">
              <Button variant="ghost" size="icon-sm" aria-label="Rotate" onClick={() => setTurn((t) => (t + 90) % 360)}><RotateCw /></Button>
            </Tip>
          )}
        </div>
      </div>
      <div className="-mt-10 px-4 pb-6 pt-2">
        {image && broken ? (
          <div className="py-10 text-center text-[13px] text-red">This image cannot be shown. The file may be damaged.</div>
        ) : image ? (
          <div className="flex justify-center overflow-auto">
            <img
              onError={() => setBroken(true)}
              src={WEB_IMAGES.includes(ext) ? src : viewSrc ?? src}
              alt="Document"
              style={{ width: `${zoom * 100}%`, transform: `rotate(${turn}deg)` }}
              className="doc-page max-w-none rounded-sm transition-transform"
            />
          </div>
        ) : (
          <PdfPages src={src} zoom={zoom} />
        )}
      </div>
    </div>
  );
}

function PdfPages({ src, zoom }: { src: string; zoom: number }) {
  const host = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<{ loading: boolean; error?: string; pages?: number }>({ loading: true });
  const [doc, setDoc] = useState<pdfjs.PDFDocumentProxy | null>(null);

  useEffect(() => {
    let live = true;
    let task: ReturnType<typeof pdfjs.getDocument> | null = null;
    setState({ loading: true });
    setDoc(null);
    (async () => {
      try {
        const res = await fetch(src);
        if (!res.ok) throw new Error(res.status === 423 ? 'The vault is locked.' : 'The file could not be read.');
        const data = new Uint8Array(await res.arrayBuffer());
        task = pdfjs.getDocument({ data });
        const loaded = await task.promise;
        if (!live) return;
        setDoc(loaded);
        setState({ loading: false, pages: loaded.numPages });
      } catch (e) {
        // pdf.js says "No password given" for a protected PDF; the preview never asks for it.
        const locked = e instanceof Error && e.name === 'PasswordException';
        if (live) setState({ loading: false, error: locked ? 'This PDF is protected with a password, so it cannot be previewed here.' : message(e) });
      }
    })();
    return () => {
      live = false;
      void task?.destroy();
    };
  }, [src]);

  useEffect(() => {
    if (!doc || !host.current) return;
    let live = true;
    const el = host.current;
    el.replaceChildren();
    (async () => {
      const width = el.clientWidth || 500;
      for (let n = 1; n <= Math.min(doc.numPages, MAX_PAGES) && live; n++) {
        const page = await doc.getPage(n);
        const base = page.getViewport({ scale: 1 });
        const scale = (width / base.width) * zoom;
        const vp = page.getViewport({ scale: scale * devicePixelRatio });
        const canvas = document.createElement('canvas');
        canvas.width = vp.width;
        canvas.height = vp.height;
        canvas.style.width = `${vp.width / devicePixelRatio}px`;
        canvas.className = 'doc-page mx-auto mb-3 block rounded-sm';
        el.appendChild(canvas);
        await page.render({ canvas, canvasContext: canvas.getContext('2d')!, viewport: vp }).promise;
      }
    })();
    return () => {
      live = false;
    };
  }, [doc, zoom]);

  if (state.error) return <div className="py-10 text-center text-[13px] text-red">{state.error}</div>;
  return (
    <>
      {state.loading && (
        <div className="flex items-center justify-center gap-2 py-16 text-[13px] text-muted-foreground">
          <LoaderCircle className="size-4 animate-spin" /> Opening…
        </div>
      )}
      <div ref={host} className="overflow-x-auto" />
      {state.pages && state.pages > MAX_PAGES && <div className="text-center text-[12px] text-faint">Showing the first {MAX_PAGES} of {state.pages} pages.</div>}
    </>
  );
}
