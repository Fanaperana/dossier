// Tour of the second wave (pages, links, hover, Ask, paste, PDF editor, DOCX, dark mode).
// Needs the dev app with --remote-debugging-port=9333 and the tmp/ui-vault from ui-tour.mjs.
//   node scripts/ui-tour-2.mjs [step...]

import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';

const root = path.resolve('.');
const shots = path.join(root, 'tmp', 'shots2');
fs.mkdirSync(shots, { recursive: true });
const steps = process.argv.slice(2).length ? process.argv.slice(2) : ['unlock', 'hover', 'related', 'page', 'ask', 'paste', 'docx', 'pdf', 'dark'];

const browser = await chromium.connectOverCDP('http://localhost:9333');
const page = browser.contexts()[0].pages().find((p) => !p.url().startsWith('devtools')) ?? browser.contexts()[0].pages()[0];
page.setDefaultTimeout(30_000);
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
const invoke = (cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const shot = async (name) => {
  await page.waitForTimeout(600);
  await page.screenshot({ path: path.join(shots, `${name}.png`) });
  console.log('shot', name);
};
const nav = async (label) => {
  await page.locator('aside[aria-label="Sidebar"] button', { hasText: new RegExp(`^${label}`) }).first().click();
  await page.waitForTimeout(700);
};
const docs = async () => invoke('docs_list', { filter: {} });

if (steps.includes('unlock')) {
  const st = await invoke('lock_state');
  if (!st.unlocked) await invoke('vault_unlock', { path: path.join(root, 'tmp', 'ui-vault'), secret: 'correct horse battery staple', recovery: false });
  await page.reload();
  await page.waitForTimeout(2000);
  // Shared tags so "related" has something to show.
  const all = await docs();
  for (const d of all.filter((d) => ['passport', 'drivers_license', 'national_id'].includes(d.doc_type))) await invoke('apply', { change: { op: 'add_tags', id: d.id, tags: ['travel'] } });
}

if (steps.includes('hover')) {
  await nav('All documents');
  await page.locator('[role=row][data-id]', { hasText: 'Thai ID' }).first().locator('span.min-w-0.truncate').first().hover();
  await page.waitForTimeout(1500);
  await shot('01-hover-table');
  await page.mouse.move(5, 5);
  await page.getByRole('button', { name: 'Cards' }).click();
  await page.waitForTimeout(800);
  await page.locator('main button').filter({ hasText: 'California' }).first().hover();
  await page.waitForTimeout(1500);
  await shot('02-hover-cards');
  await page.mouse.move(5, 5);
  await page.getByRole('button', { name: 'Table' }).click();
}

if (steps.includes('related')) {
  await nav('All documents');
  await page.locator('[role=row][data-id]', { hasText: 'US Passport - Jane Marie' }).first().click();
  await page.waitForTimeout(1200);
  await page.locator('aside button', { hasText: 'Related' }).first().click();
  await page.waitForTimeout(1000);
  await shot('03-related');
}

if (steps.includes('page')) {
  const all = await docs();
  const pass = all.find((d) => d.doc_type === 'passport' && d.expiry_date > '2030');
  const bill = all.find((d) => d.doc_type === 'utility_bill');
  const body = `## Before the trip\n\n- [x] Renew travel insurance\n- [ ] Print [[file:${pass.id}|${pass.title}]]\n- [ ] Proof of address: [[file:${bill.id}|${bill.title}]]\n\n> Visa office opens at 8:30. Bring copies.\n\n## Notes\n\nFlight on **14 January**. Hotel booking in \`Downloads\`.\n`;
  const out = await invoke('apply', { change: { op: 'save_page', page: { id: '', title: 'Japan trip 2027', icon: '✈️', body, tags: ['travel'], starred: true } } });
  await page.reload();
  await page.waitForTimeout(1500);
  await page.locator('aside[aria-label="Sidebar"] button', { hasText: 'Japan trip 2027' }).first().click();
  await page.mouse.move(700, 700);
  await page.waitForTimeout(2000);
  await shot('04-page');
  // Type a link with the [[ picker.
  await page.locator('.cm-content').click();
  await page.keyboard.press('Control+End');
  await page.keyboard.type('\nAlso bring [[thai');
  await page.waitForTimeout(1800);
  await shot('05-link-picker');
  await page.keyboard.press('Enter');
  await page.waitForTimeout(1200);
  await shot('06-link-inserted');
  await page.keyboard.type('\n/');
  await page.waitForTimeout(800);
  await shot('07-slash-menu');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Backspace');
  await page.waitForTimeout(1500);
}

if (steps.includes('ask')) {
  await nav('Ask Dossier');
  await page.getByPlaceholder('Ask about your documents…').fill('Which documents expire in the next 3 months?');
  await page.keyboard.press('Enter');
  await page.getByText('Save as page').first().waitFor({ timeout: 120_000 });
  await shot('08-ask');
}

if (steps.includes('paste')) {
  await nav('Home');
  await page.evaluate(() => {
    const dt = new DataTransfer();
    dt.setData('text/plain', 'Embassy appointment\nThursday 8 Jan 2027, 9:15, Consulate-General of Japan, 50 Fremont St, San Francisco. Bring passport, photo, flight booking and bank statement.');
    document.body.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true }));
  });
  await page.getByText(/AI pick/).first().waitFor({ timeout: 90_000 }).catch(() => {});
  await shot('09-paste-text');
  await page.keyboard.press('Escape');
}

if (steps.includes('docx')) {
  await nav('All documents');
  await page.locator('[role=row][data-id]', { hasText: 'Employment' }).first().click();
  await page.waitForTimeout(2500);
  await shot('10-docx-preview');
}

if (steps.includes('pdf')) {
  const bytes = [...fs.readFileSync(path.join(root, 'tmp', 'fixtures-form', 'visa-form.pdf'))];
  const existing = (await docs()).find((d) => d.file_name === 'visa-form.pdf');
  const id =
    existing?.id ??
    (await page.evaluate(
      async (b) => window.__TAURI_INTERNALS__.invoke('doc_import_bytes', new Uint8Array(b), { headers: { 'x-name': 'visa-form.pdf', 'x-title': 'Visitor visa application form', 'x-tags': 'travel' } }),
      bytes,
    ));
  await page.evaluate(() => window.location.reload());
  await page.waitForTimeout(1500);
  await nav('All documents');
  await page.locator('[role=row][data-id]', { hasText: 'visa' }).first().click();
  await page.waitForTimeout(1200);
  await page.getByRole('button', { name: 'Edit PDF' }).click();
  await page.waitForTimeout(3000);
  await shot('11-pdf-editor');
  const fill = page.getByRole('button', { name: /Fill from/ }).first();
  if (await fill.isVisible().catch(() => false)) {
    await fill.click();
    await page.waitForTimeout(1200);
    await shot('12-pdf-fill-picker');
    const go = page.getByRole('button', { name: /^Use [0-9]/ }).last();
    if (await go.isVisible().catch(() => false)) {
      await go.click();
      await page.waitForTimeout(25_000);
      await shot('13-pdf-filled');
    }
  }
  console.log('pdf doc', id);
}

if (steps.includes('dark')) {
  await page.locator('aside[aria-label="Sidebar"] button[aria-label="Dark mode"]').click();
  await nav('Pages');
  await shot('14-dark-pages');
  await page.locator('aside[aria-label="Sidebar"] button', { hasText: 'Japan trip 2027' }).first().click();
  await page.mouse.move(700, 700);
  await page.waitForTimeout(2000);
  await shot('15-dark-page');
  await page.locator('aside[aria-label="Sidebar"] button[aria-label="Light mode"]').click();
}

console.log(errors.length ? `console errors:\n${[...new Set(errors)].slice(0, 15).join('\n')}` : 'no console errors');
await browser.close();
