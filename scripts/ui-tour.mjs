// Drive the running dev app (WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333)
// through the main flows and save screenshots to tmp/shots. Uses a throwaway vault in tmp/.
//
//   node scripts/ui-tour.mjs [step...]   steps: create, unlock, sweep, import, pages, dark

import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';

const root = path.resolve('.');
const shots = path.join(root, 'tmp', 'shots');
fs.mkdirSync(shots, { recursive: true });
const vaultDir = path.join(root, 'tmp', 'ui-vault');
const fixtures = path.join(root, 'tmp', 'fixtures');
const steps = process.argv.slice(2).length ? process.argv.slice(2) : ['create', 'sweep', 'import', 'pages', 'dark'];

const browser = await chromium.connectOverCDP('http://localhost:9333');
const page = browser.contexts()[0].pages().find((p) => !p.url().startsWith('devtools')) ?? browser.contexts()[0].pages()[0];
page.setDefaultTimeout(20_000);
const invoke = (cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const shot = async (name) => {
  await page.waitForTimeout(500);
  await page.screenshot({ path: path.join(shots, `${name}.png`) });
  console.log('shot', name);
};
const nav = async (label) => {
  await page.locator('aside[aria-label="Sidebar"] button', { hasText: new RegExp(`^${label}`) }).first().click();
  await page.waitForTimeout(400);
};

if (steps.includes('unlock')) {
  const st = await invoke('lock_state');
  if (!st.unlocked) await invoke('vault_unlock', { path: vaultDir, secret: 'correct horse battery staple', recovery: false });
  await page.reload();
  await page.waitForTimeout(1500);
}

if (steps.includes('create')) {
  fs.rmSync(vaultDir, { recursive: true, force: true });
  await page.reload();
  await page.waitForTimeout(1200);
  if (await page.getByText('New vault').isVisible().catch(() => false)) await page.getByText('New vault').click();
  await shot('01-create');
  const inputs = page.locator('form input');
  await inputs.nth(0).fill('Personal');
  await inputs.nth(1).fill(vaultDir);
  await inputs.nth(2).fill('correct horse battery staple');
  await inputs.nth(3).fill('correct horse battery staple');
  await shot('02-create-filled');
  await page.getByRole('button', { name: /Create encrypted vault/ }).click();
  await page.getByText('Your recovery key').waitFor();
  await shot('03-recovery-key');
  await page.locator('input[type=checkbox]').check();
  await page.getByRole('button', { name: /Open my vault/ }).click();
  await page.waitForTimeout(800);
  await shot('04-home-empty');
}

if (steps.includes('sweep')) {
  await invoke('apply', { change: { op: 'add_source', path: fixtures } });
  await nav('Sources');
  await invoke('sweep_now');
  await page.waitForTimeout(2500);
  await shot('05-sources-sweeping');
  // Wait until the worker is idle and nothing is queued.
  for (let i = 0; i < 240; i++) {
    const c = await invoke('inbox_counts');
    const p = await invoke('jobs_progress');
    if (c.queued === 0 && p?.phase === 'idle' && c.pending > 0) break;
    await page.waitForTimeout(1000);
  }
  await nav('Inbox');
  await page.waitForTimeout(800);
  await page.locator('[role=row][data-id]').first().click();
  await page.waitForTimeout(1500);
  await shot('06-inbox');
}

if (steps.includes('import')) {
  await nav('Inbox');
  const pending = await invoke('inbox_list', { state: 'pending' });
  await invoke('inbox_bulk', { ids: pending.map((c) => c.id), action: 'import' });
  // Let the worker build search vectors.
  await page.waitForTimeout(8000);
  await nav('Home');
  await page.waitForTimeout(1500);
  await shot('07-home');
}

if (steps.includes('pages')) {
  await nav('All documents');
  await page.waitForTimeout(800);
  await shot('08-documents');
  await page.locator('[role=row][data-id]', { hasText: 'Thai' }).first().click();
  await page.waitForTimeout(2500);
  await shot('09-document-peek');
  const search = page.getByPlaceholder(/Search words/);
  await search.fill('proof of address');
  await page.waitForTimeout(1500);
  await shot('10-search-proof-of-address');
  await search.fill('');
  await page.getByRole('button', { name: 'Cards' }).click();
  await page.waitForTimeout(1500);
  await shot('11-cards');
  await page.getByRole('button', { name: 'Table' }).click();
  await nav('Packs');
  await page.waitForTimeout(1200);
  await shot('12-packs');
  await nav('Delegation');
  await shot('13-delegation');
  await nav('Sources');
  await shot('14-sources');
  await nav('Settings');
  await page.waitForTimeout(1500);
  await shot('15-settings');
  await nav('Activity');
  await shot('16-activity');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('passport');
  await page.waitForTimeout(1200);
  await shot('17-palette');
  await page.keyboard.press('Escape');
}

if (steps.includes('dark')) {
  await page.evaluate(() => {
    localStorage.setItem('dossier-theme', 'dark');
    document.documentElement.classList.add('dark');
  });
  await nav('All documents');
  await page.locator('[role=row][data-id]', { hasText: 'Passport' }).first().click();
  await page.waitForTimeout(2500);
  await shot('18-dark-documents');
  await nav('Home');
  await shot('19-dark-home');
  await page.evaluate(() => {
    localStorage.setItem('dossier-theme', 'system');
    document.documentElement.classList.remove('dark');
  });
}

await browser.close();
