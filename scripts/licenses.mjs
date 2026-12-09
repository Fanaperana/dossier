#!/usr/bin/env node
// Open-source licences shown in Settings → About → "Open-source licences".
//
//   node scripts/licenses.mjs            # writes public/licenses.json (gitignored; `pnpm build` runs this)
//
// Collects: Dossier's own licence; every Rust crate linked into the app (cargo metadata, normal
// dependencies reachable from dossier-app for this host) and into the AI helper (its own workspace;
// skipped with a note if its private dependency cannot be resolved); every npm package the UI
// ships (pnpm licenses list --prod); and the bundled components that are not packages: fonts,
// pdfium and its third-party notices, Tesseract and Leptonica, the EFF wordlist, llama.cpp, and
// the AI models' licences from models.json. Licence texts are read from each package's own
// LICENSE/COPYING/NOTICE files and stored once per distinct text. No local paths are written.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const out = path.join(root, 'public', 'licenses.json');
const MAX_TEXT = 64 * 1024;

const texts = new Map(); // hash -> text
const entries = [];
const notes = [];

function keepText(t) {
  if (!t) return null;
  const text = t.replace(/\r\n/g, '\n').trim().slice(0, MAX_TEXT);
  if (!text) return null;
  const id = createHash('sha256').update(text).digest('hex').slice(0, 16);
  texts.set(id, text);
  return id;
}

function licenceFiles(dir) {
  if (!dir || !existsSync(dir)) return [];
  let names;
  try {
    names = readdirSync(dir);
  } catch {
    return [];
  }
  return names
    .filter((n) => /^(licen[cs]e|copying|notice|copyright|unlicense|ofl)([-_.].*)?$/i.test(n))
    .map((n) => path.join(dir, n))
    .filter((p) => {
      try {
        return statSync(p).isFile();
      } catch {
        return false;
      }
    })
    .sort();
}

function textsOf(dir) {
  return licenceFiles(dir)
    .map((p) => keepText(readFileSync(p, 'utf8')))
    .filter(Boolean);
}

function add(e) {
  entries.push({ kind: e.kind, name: e.name, version: e.version ?? '', license: e.license || 'see text', url: e.url ?? '', note: e.note ?? '', texts: e.texts ?? [] });
}

function hostTriple() {
  const v = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
  return /host: (\S+)/.exec(v)?.[1];
}

/** Normal (shipped) dependencies reachable from `rootName` in a cargo workspace. */
function cargoCrates(manifest, rootName, kind) {
  const args = ['metadata', '--format-version', '1', '--locked', '--manifest-path', manifest];
  const triple = hostTriple();
  if (triple) args.push('--filter-platform', triple);
  const meta = JSON.parse(execFileSync('cargo', args, { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024, cwd: root }));
  const pkgs = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const start = meta.packages.find((p) => p.name === rootName);
  if (!start) throw new Error(`${rootName} not in ${manifest}`);
  const seen = new Set([start.id]);
  const todo = [start.id];
  while (todo.length) {
    const n = nodes.get(todo.pop());
    for (const d of n?.deps ?? []) {
      if (!d.dep_kinds.some((k) => k.kind === null)) continue; // build and dev dependencies are not shipped
      if (!seen.has(d.pkg)) {
        seen.add(d.pkg);
        todo.push(d.pkg);
      }
    }
  }
  const members = new Set(meta.workspace_members);
  let n = 0;
  for (const id of seen) {
    const p = pkgs.get(id);
    if (!p || members.has(id)) continue;
    // Proc macros run at build time only.
    if (p.targets.every((t) => t.kind.includes('proc-macro'))) continue;
    add({ kind, name: p.name, version: p.version, license: p.license ?? (p.license_file ? 'see text' : ''), url: p.repository ?? p.homepage ?? `https://crates.io/crates/${p.name}`, texts: textsOf(path.dirname(p.manifest_path)) });
    n++;
  }
  return n;
}

// Dossier itself.
const app = JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8'));
add({ kind: 'app', name: 'Dossier', version: app.version, license: 'MIT', url: 'https://github.com/Fanaperana/dossier', texts: [keepText(readFileSync(path.join(root, 'LICENSE'), 'utf8'))] });

// Rust crates in the app.
const rustApp = cargoCrates(path.join(root, 'Cargo.toml'), 'dossier-app', 'rust');

// Rust crates in the AI helper (its own workspace; needs the private llm-runtime to resolve).
let rustAi = 0;
try {
  rustAi = cargoCrates(path.join(root, 'crates', 'ai-helper', 'Cargo.toml'), 'dossier-ai', 'rust (AI helper)');
} catch (e) {
  notes.push(`The AI helper's crates could not be listed here (${String(e.message).split('\n')[0].slice(0, 160)}). They are listed in the release builds.`);
}

// npm packages in the UI bundle.
const npm = JSON.parse(execFileSync('pnpm licenses list --json --prod', { encoding: 'utf8', cwd: root, maxBuffer: 64 * 1024 * 1024, shell: true }));
let npmCount = 0;
for (const [license, list] of Object.entries(npm)) {
  for (const p of list) {
    add({ kind: 'npm', name: p.name, version: (p.versions ?? []).join(', '), license, url: p.homepage ?? `https://www.npmjs.com/package/${p.name}`, texts: (p.paths ?? []).flatMap(textsOf).filter((v, i, a) => a.indexOf(v) === i) });
    npmCount++;
  }
}

// Bundled components that are not packages.
const read = (...p) => {
  const f = path.join(root, ...p);
  return existsSync(f) ? readFileSync(f, 'utf8') : null;
};
add({ kind: 'font', name: 'Noto Sans Thai', license: 'OFL-1.1', url: 'https://fonts.google.com/noto/specimen/Noto+Sans+Thai', note: 'Embedded in merged PDF exports.', texts: [keepText(read('crates', 'core', 'assets', 'fonts', 'OFL.txt'))].filter(Boolean) });
add({ kind: 'data', name: 'EFF large wordlist (Diceware)', license: 'CC-BY-3.0', url: 'https://www.eff.org/dice', note: 'Used to suggest Diceware passphrases.', texts: [keepText(read('crates', 'core', 'assets', 'wordlists', 'NOTICE.md'))].filter(Boolean) });
const pdfiumDir = path.join(root, 'src-tauri', 'resources', 'pdfium');
const pdfiumVersion = read('src-tauri', 'resources', 'pdfium', 'VERSION.txt')?.trim().split(/\s+/)[0] ?? '';
const pdfiumNotices = existsSync(path.join(pdfiumDir, 'licenses')) ? readdirSync(path.join(pdfiumDir, 'licenses')).sort() : [];
add({ kind: 'library', name: 'pdfium', version: pdfiumVersion, license: 'BSD-3-Clause AND Apache-2.0', url: 'https://pdfium.googlesource.com/pdfium/', note: 'Renders PDF pages. Prebuilt by bblanchon/pdfium-binaries.', texts: textsOf(pdfiumDir) });
for (const f of pdfiumNotices) {
  add({ kind: 'library', name: `pdfium third party: ${f.replace(/\.(txt|md|ijg)$/, '')}`, license: 'see text', url: 'https://pdfium.googlesource.com/pdfium/+/refs/heads/main/third_party/', texts: [keepText(readFileSync(path.join(pdfiumDir, 'licenses', f), 'utf8'))] });
}
if (!pdfiumNotices.length) notes.push('pdfium is not fetched in this checkout (node scripts/fetch-pdfium.mjs), so its notices are not listed.');
add({ kind: 'library', name: 'Tesseract OCR', version: '5', license: 'Apache-2.0', url: 'https://github.com/tesseract-ocr/tesseract', note: 'Compiled into the app by tesseract-rs, with the fast English and Thai models (tessdata_fast, Apache-2.0).' });
add({ kind: 'library', name: 'Leptonica', license: 'BSD-2-Clause', url: 'http://www.leptonica.org/', note: 'Image library used by Tesseract; compiled into the app.' });
add({ kind: 'library', name: 'SQLCipher', license: 'BSD-3-Clause', url: 'https://www.zetetic.net/sqlcipher/', note: 'Encrypted SQLite, compiled into the app (rusqlite, bundled).' });
add({ kind: 'library', name: 'OpenSSL', version: '3', license: 'Apache-2.0', url: 'https://www.openssl.org/', note: 'Crypto provider of SQLCipher, compiled into the app (openssl-src).' });
add({ kind: 'library', name: 'llama.cpp', license: 'MIT', url: 'https://github.com/ggml-org/llama.cpp', note: 'Runs the built-in AI models in the dossier-ai helper.' });
const models = JSON.parse(read('crates', 'core', 'src', 'ai', 'models.json') ?? '{"models":[]}').models;
for (const m of models) {
  const repos = [...new Set(m.files.map((f) => f.repo))];
  add({ kind: 'model', name: m.name, license: m.license, url: `https://huggingface.co/${repos[0]}`, note: `Downloaded only when you choose it (Settings → Local AI). Files: ${repos.join(', ')}.` });
}

entries.sort((a, b) => (a.kind === 'app' ? -1 : b.kind === 'app' ? 1 : a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name)));
const json = { generated: new Date().toISOString().slice(0, 10), counts: { rust: rustApp, rust_ai: rustAi, npm: npmCount, total: entries.length }, notes, entries, texts: Object.fromEntries(texts) };
mkdirSync(path.dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify(json));
const kb = Math.round(Buffer.byteLength(JSON.stringify(json)) / 1024);
console.log(`licenses.json: ${entries.length} entries (${rustApp} Rust crates in the app, ${rustAi} in the AI helper, ${npmCount} npm packages), ${texts.size} distinct texts, ${kb} KB`);
for (const n of notes) console.log(`note: ${n}`);
