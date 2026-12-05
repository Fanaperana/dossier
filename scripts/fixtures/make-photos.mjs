// Turn the FAKE fixtures (scripts/fixtures/make.mjs) into phone-photo versions: each document
// image or first PDF page is laid on a table, photographed (rendered in Chromium) and degraded in
// one realistic way per folder. Deterministic: the same input gives the same files.
//
//   node scripts/fixtures/make.mjs
//   node scripts/fixtures/make-photos.mjs [fixturesDir] [outDir]   (default tmp/fixtures, tmp/fixtures-photos)
//   cargo run --release -p dossier-core --example sweep_bench -- tmp/fixtures-photos --by-folder
//
// Writes <outDir>/<degradation>/<degradation>-<name>.jpg and truth.json (same fields as the source).

import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';

const src = path.resolve(process.argv[2] ?? 'tmp/fixtures');
const out = path.resolve(process.argv[3] ?? 'tmp/fixtures-photos');
const browsersDir = path.join(process.env.LOCALAPPDATA ?? '', 'ms-playwright');
const chromiumDir = fs.readdirSync(browsersDir).filter((d) => /^chromium-\d+$/.test(d)).sort().at(-1);
const executablePath = path.join(browsersDir, chromiumDir, 'chrome-win64', 'chrome.exe');
const pdfjsDir = path.resolve('node_modules/pdfjs-dist/build');

/** One realistic problem per folder (plus `clean` as the baseline and `mixed` as a bad day). */
const VARIANTS = {
  clean: {},
  tilt: { tilt: [11, -9, 6] }, // perspective: rotateX, rotateY, rotateZ in degrees
  rot90: { rotate: 90 }, // pixels sideways, no EXIF tag (the phone got it wrong)
  rot180: { rotate: 180 },
  exif90: { rotate: 270, exif: 6 }, // pixels sideways with EXIF orientation 6 (most phones)
  blur: { blur: 2.4 },
  motion: { motion: 16 },
  glare: { glare: true },
  fold: { fold: true },
  jpeg35: { quality: 0.35 },
  lowlight: { dark: true, noise: 14 },
  phone4000: { scale: 2.5, quality: 0.85, noise: 3 }, // 4000x3000, like a 12 MP phone camera
  mixed: { tilt: [6, -5, -4], glare: true, dark: true, noise: 8, quality: 0.5 },
};

const truth = JSON.parse(fs.readFileSync(path.join(src, 'truth.json'), 'utf8'));
// Documents only: junk would only test the skip filter again, and the twin is the same image.
const seen = new Set();
const sources = Object.entries(truth).filter(([f, t]) => {
  const keep = t.doc_type && !seen.has(f) && /\.(jpe?g|png|pdf)$/i.test(f);
  if (t.twin) seen.add(t.twin);
  return keep;
});

fs.rmSync(out, { recursive: true, force: true });
const browser = await chromium.launch({ executablePath });

/** Serve pdf.js and the fixtures from a fake origin so module imports work. */
async function routed(page) {
  await page.route('http://fx/**', async (route) => {
    const u = decodeURIComponent(new URL(route.request().url()).pathname);
    if (u === '/index.html') return route.fulfill({ body: '<html><body></body></html>', contentType: 'text/html' });
    const file = u.startsWith('/pdfjs/') ? path.join(pdfjsDir, u.slice(7)) : path.join(src, u.slice(1));
    const type = file.endsWith('.mjs') ? 'text/javascript' : file.endsWith('.pdf') ? 'application/pdf' : 'application/octet-stream';
    await route.fulfill({ body: fs.readFileSync(file), contentType: type, headers: { 'access-control-allow-origin': '*' } });
  });
  await page.goto('http://fx/index.html');
}

/** The source as a PNG data URL (first page for a PDF, rendered at about 200 dpi). */
async function sourceImage(page, rel) {
  if (!rel.toLowerCase().endsWith('.pdf')) {
    const b = fs.readFileSync(path.join(src, rel));
    return `data:image/${rel.toLowerCase().endsWith('.png') ? 'png' : 'jpeg'};base64,${b.toString('base64')}`;
  }
  return page.evaluate(async (url) => {
    const pdfjs = await import('http://fx/pdfjs/pdf.mjs');
    pdfjs.GlobalWorkerOptions.workerSrc = 'http://fx/pdfjs/pdf.worker.mjs';
    const doc = await pdfjs.getDocument({ url }).promise;
    const p = await doc.getPage(1);
    const vp = p.getViewport({ scale: 1700 / p.getViewport({ scale: 1 }).width });
    const c = document.createElement('canvas');
    c.width = vp.width;
    c.height = vp.height;
    const ctx = c.getContext('2d');
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, c.width, c.height);
    await p.render({ canvasContext: ctx, canvas: c, viewport: vp }).promise;
    return c.toDataURL('image/png');
  }, `http://fx/${rel.split('/').map(encodeURIComponent).join('/')}`);
}

/** Lay the document on a table and photograph it with the variant's optics. */
function scene(img, w, h, v, portrait) {
  const [rx, ry, rz] = v.tilt ?? [0, 0, 1.5];
  const docW = portrait ? Math.round(w * 0.78) : Math.round(w * 0.8);
  const filter = [v.blur ? `blur(${v.blur}px)` : '', v.dark ? 'brightness(0.42) contrast(0.8) sepia(0.25)' : ''].join(' ');
  const glare = v.glare
    ? '<div style="position:absolute;left:30%;top:22%;width:46%;height:40%;border-radius:50%;background:radial-gradient(ellipse at center, rgba(255,255,255,.97) 0%, rgba(255,255,255,.85) 30%, rgba(255,255,255,.35) 60%, rgba(255,255,255,0) 75%);mix-blend-mode:screen"></div>'
    : '';
  const fold = v.fold
    ? '<div style="position:absolute;left:0;right:0;top:47%;height:9%;background:linear-gradient(180deg, rgba(0,0,0,0) 0%, rgba(0,0,0,.08) 40%, rgba(0,0,0,.55) 50%, rgba(255,255,255,.35) 54%, rgba(0,0,0,.12) 70%, rgba(0,0,0,0) 100%)"></div>' +
      '<div style="position:absolute;top:0;bottom:0;left:58%;width:2px;background:rgba(0,0,0,.35);box-shadow:0 0 8px rgba(0,0,0,.4)"></div>'
    : '';
  return `<html><body style="margin:0;width:${w}px;height:${h}px;overflow:hidden;background:radial-gradient(circle at 35% 30%, #9c8b72, #5b4c3a);display:flex;align-items:center;justify-content:center;perspective:1500px">
    <div style="filter:${filter || 'none'};transform:rotateX(${rx}deg) rotateY(${ry}deg) rotateZ(${rz}deg);position:relative;box-shadow:0 22px 50px rgba(0,0,0,.5)">
      <img src="${img}" style="display:block;width:${docW}px;max-height:${Math.round(h * 0.9)}px;object-fit:contain">
      ${fold}${glare}
    </div></body></html>`;
}

/** Pixel-level steps the browser cannot do in CSS: rotation, motion blur, noise, JPEG quality. */
async function finish(page, pngB64, v) {
  return page.evaluate(
    async ({ pngB64, v }) => {
      const img = new Image();
      img.src = `data:image/png;base64,${pngB64}`;
      await img.decode();
      const rot = v.rotate ?? 0;
      const side = rot === 90 || rot === 270;
      const c = document.createElement('canvas');
      c.width = side ? img.height : img.width;
      c.height = side ? img.width : img.height;
      const ctx = c.getContext('2d');
      ctx.translate(c.width / 2, c.height / 2);
      ctx.rotate((rot * Math.PI) / 180);
      const draw = () => ctx.drawImage(img, -img.width / 2, -img.height / 2);
      if (v.motion) {
        const n = 9;
        for (let i = 0; i < n; i++) {
          ctx.globalAlpha = 1 / (i + 1);
          ctx.save();
          ctx.translate((i / (n - 1) - 0.5) * v.motion, (i / (n - 1) - 0.5) * v.motion * 0.3);
          draw();
          ctx.restore();
        }
        ctx.globalAlpha = 1;
      } else draw();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      if (v.noise) {
        // Seeded so the files are the same every run.
        let s = 12345;
        const rnd = () => ((s = (s * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
        const d = ctx.getImageData(0, 0, c.width, c.height);
        for (let i = 0; i < d.data.length; i += 4) {
          const g = Math.sqrt(-2 * Math.log(rnd() + 1e-9)) * Math.cos(2 * Math.PI * rnd()) * v.noise;
          d.data[i] += g;
          d.data[i + 1] += g * 0.9;
          d.data[i + 2] += g * 1.1;
        }
        ctx.putImageData(d, 0, 0);
      }
      return c.toDataURL('image/jpeg', v.quality ?? 0.9).split(',')[1];
    },
    { pngB64, v },
  );
}

/** Insert a minimal EXIF APP1 segment with one Orientation tag after the JPEG SOI marker. */
function withExifOrientation(jpeg, orientation) {
  const tiff = Buffer.from([
    0x4d, 0x4d, 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08, // big-endian TIFF header, IFD at 8
    0x00, 0x01, // one entry
    0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, orientation, 0x00, 0x00, // Orientation SHORT
    0x00, 0x00, 0x00, 0x00, // no next IFD
  ]);
  const body = Buffer.concat([Buffer.from('Exif\0\0', 'latin1'), tiff]);
  const len = Buffer.alloc(2);
  len.writeUInt16BE(body.length + 2);
  return Buffer.concat([jpeg.subarray(0, 2), Buffer.from([0xff, 0xe1]), len, body, jpeg.subarray(2)]);
}

const prep = await browser.newPage();
await routed(prep);
const images = [];
for (const [rel, t] of sources) {
  const dataUrl = await sourceImage(prep, rel);
  const dims = await prep.evaluate(async (u) => {
    const i = new Image();
    i.src = u;
    await i.decode();
    return [i.width, i.height];
  }, dataUrl);
  images.push({ rel, t, dataUrl, portrait: dims[1] > dims[0] });
}

const outTruth = {};
let n = 0;
for (const [name, v] of Object.entries(VARIANTS)) {
  fs.mkdirSync(path.join(out, name), { recursive: true });
  const page = await browser.newPage({ deviceScaleFactor: v.scale ?? 1 });
  for (const { rel, t, dataUrl, portrait } of images) {
    const [w, h] = portrait ? [1200, 1600] : [1600, 1200];
    await page.setViewportSize({ width: w, height: h });
    await page.setContent(scene(dataUrl, w, h, v, portrait));
    await page.waitForLoadState('load');
    const png = (await page.screenshot({ type: 'png' })).toString('base64');
    let jpeg = Buffer.from(await finish(page, png, v), 'base64');
    if (v.exif) jpeg = withExifOrientation(jpeg, v.exif);
    const file = `${name}/${name}-${path.basename(rel).replace(/\.(png|pdf|jpe?g)$/i, '')}.jpg`;
    fs.writeFileSync(path.join(out, file), jpeg);
    outTruth[file] = { doc_type: t.doc_type, country: t.country, expiry: t.expiry };
    n++;
  }
  await page.close();
}
fs.writeFileSync(path.join(out, 'truth.json'), JSON.stringify(outTruth, null, 2));
await browser.close();
console.log(`Wrote ${n} photos (${Object.keys(VARIANTS).length} kinds x ${images.length} documents) to ${out}`);
