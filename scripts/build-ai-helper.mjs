// Build the built-in AI helper (`dossier-ai`, crates/ai-helper) and place it where Tauri bundles
// it as a sidecar: src-tauri/binaries/dossier-ai-<target-triple>[.exe] (tauri.sidecar.conf.json).
//
//   node scripts/build-ai-helper.mjs            Vulkan on Windows and Linux, Metal on macOS
//   node scripts/build-ai-helper.mjs --cuda     NVIDIA CUDA (needs the CUDA toolkit)
//   node scripts/build-ai-helper.mjs --cpu      no GPU code (smallest, slowest)
//   node scripts/build-ai-helper.mjs --target aarch64-apple-darwin
//
// The helper is its own Cargo workspace (llama.cpp and candle stay out of the main build). Its
// build output goes to target/ai (CARGO_TARGET_DIR overrides it). A cold llama.cpp build takes
// 10-25 minutes; later builds reuse it.
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const flag = (f) => args.includes(f);
const opt = (f) => {
  const i = args.indexOf(f);
  return i >= 0 ? args[i + 1] : undefined;
};

const host = /host: (\S+)/.exec(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }))?.[1];
const target = opt('--target') ?? host;
if (!target) throw new Error('could not read the target triple from rustc -vV');

const chosen = ['cuda', 'vulkan', 'metal', 'cpu'].filter((f) => flag(`--${f}`));
if (chosen.length > 1) throw new Error(`choose one of --cuda, --vulkan, --metal, --cpu (got ${chosen.join(', ')})`);
const feature = chosen[0] ?? (target.includes('apple') ? 'metal' : 'vulkan');

const targetDir = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : join(root, 'target', 'ai');
const cargoArgs = ['build', '--release', '--manifest-path', join(root, 'crates', 'ai-helper', 'Cargo.toml')];
if (feature !== 'cpu') cargoArgs.push('--features', feature);
if (opt('--target')) cargoArgs.push('--target', target);

console.log(`dossier-ai: building for ${target} with ${feature} (cargo ${cargoArgs.join(' ')})`);
execFileSync('cargo', cargoArgs, { cwd: root, stdio: 'inherit', env: { ...process.env, CARGO_TARGET_DIR: targetDir } });

const exe = target.includes('windows') ? '.exe' : '';
const built = join(targetDir, ...(opt('--target') ? [target] : []), 'release', `dossier-ai${exe}`);
if (!existsSync(built)) throw new Error(`build finished but ${built} is missing`);
const outDir = join(root, 'src-tauri', 'binaries');
mkdirSync(outDir, { recursive: true });
const out = join(outDir, `dossier-ai-${target}${exe}`);
copyFileSync(built, out);
console.log(`dossier-ai: ${out} (${(statSync(out).size / 1e6).toFixed(1)} MB, ${feature})`);
