// Download the pinned pdfium build (bblanchon/pdfium-binaries) for this OS into
// src-tauri/resources/pdfium/ and check its SHA-256. Dossier renders PDF pages with it on every OS.
//
//   node scripts/fetch-pdfium.mjs            (this OS and CPU)
//   node scripts/fetch-pdfium.mjs mac-univ   (one asset by name, e.g. for a universal macOS build)
//
// The folder is gitignored. `tauri build` bundles it (see src-tauri/tauri.<os>.conf.json); dev runs
// and tests find it there too, or in DOSSIER_PDFIUM_DIR.

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RELEASE = 'chromium/8193';
/** SHA-256 of each release asset (from the GitHub release, checked again after download). */
const SHA256 = {
  'win-x64': '7af887b8d1644395b5b2f536c67e58c8901e6cd5d3ae78b6d1aa94e6cb92017f',
  'win-arm64': 'dc7a249524db527c22bf31158e9ff02374396ed2da6783d85dae7073e92d198e',
  'mac-arm64': 'c300f2e27aa33b08d68ca0170491a0d99197eea932f63b817d57745d0ab22ca0',
  'mac-x64': '01d8ffa1fb48a26ce0a397a10f2e2190be2dafeac66342521e57c9752a4e7cf0',
  'mac-univ': 'e40e96682bb8bd022dcde0847a7dda10520ad10c69cf9c664c0db16377d95b61',
  'linux-x64': '36c4e0662cd8189e43a67632dc39ed895ff80d68d51213058f17cc2d186845d3',
  'linux-arm64': 'b1277515589da87eff56325f56cbd2cf1c7e5a0cf9ab5ef82af46f3690d36792',
};
/** The library inside each archive and the name Dossier loads. */
const LIBRARY = { win: ['bin/pdfium.dll', 'pdfium.dll'], mac: ['lib/libpdfium.dylib', 'libpdfium.dylib'], linux: ['lib/libpdfium.so', 'libpdfium.so'] };

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dest = path.join(root, 'src-tauri', 'resources', 'pdfium');

function assetForThisMachine() {
  const osName = { win32: 'win', darwin: 'mac', linux: 'linux' }[process.platform];
  const cpu = { x64: 'x64', arm64: 'arm64' }[process.arch];
  if (!osName || !cpu) throw new Error(`no pdfium build for ${process.platform}-${process.arch}`);
  return `${osName}-${cpu}`;
}

const asset = process.argv[2] ?? assetForThisMachine();
const want = SHA256[asset];
if (!want) throw new Error(`unknown asset ${asset}; one of ${Object.keys(SHA256).join(', ')}`);
const [inside, name] = LIBRARY[asset.split('-')[0]];

const stamp = path.join(dest, 'VERSION.txt');
const stampText = `${RELEASE} ${asset} ${want}\n`;
if (fs.existsSync(stamp) && fs.readFileSync(stamp, 'utf8') === stampText && fs.existsSync(path.join(dest, name))) {
  console.log(`pdfium ${RELEASE} ${asset} already in ${path.relative(root, dest)}`);
  process.exit(0);
}

const url = `https://github.com/bblanchon/pdfium-binaries/releases/download/${encodeURIComponent(RELEASE)}/pdfium-${asset}.tgz`;
console.log(`downloading ${url}`);
const res = await fetch(url);
if (!res.ok) throw new Error(`download failed: HTTP ${res.status}`);
const bytes = Buffer.from(await res.arrayBuffer());
const got = createHash('sha256').update(bytes).digest('hex');
if (got !== want) throw new Error(`SHA-256 mismatch for pdfium-${asset}.tgz: got ${got}, want ${want}`);

// Unpack in a fresh temporary folder, then copy only the library and its licences.
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'pdfium-'));
try {
  const tgz = path.join(tmp, 'pdfium.tgz');
  fs.writeFileSync(tgz, bytes);
  const out = path.join(tmp, 'x');
  fs.mkdirSync(out);
  // bsdtar ships with Windows 10+, macOS and Linux. Relative paths: GNU tar reads "C:" as a host.
  execFileSync('tar', ['-xzf', 'pdfium.tgz', '-C', 'x'], { cwd: tmp, stdio: 'inherit' });
  fs.rmSync(dest, { recursive: true, force: true });
  fs.mkdirSync(dest, { recursive: true });
  fs.copyFileSync(path.join(out, inside), path.join(dest, name));
  fs.copyFileSync(path.join(out, 'LICENSE'), path.join(dest, 'LICENSE'));
  if (fs.existsSync(path.join(out, 'licenses'))) fs.cpSync(path.join(out, 'licenses'), path.join(dest, 'licenses'), { recursive: true });
  fs.writeFileSync(stamp, stampText);
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
const size = fs.statSync(path.join(dest, name)).size;
console.log(`pdfium ${RELEASE} ${asset}: ${name} (${(size / 1e6).toFixed(1)} MB) in ${path.relative(root, dest)}`);
