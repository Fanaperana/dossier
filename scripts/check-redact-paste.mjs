// Check two security/clipboard claims in the running app (see ui-tour-2.mjs for setup):
// 1. A redacted PDF page holds none of the hidden text after save, and the old file is a version.
// 2. Pasting a screenshot (an image on the clipboard) adds a document to the vault.
import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';

const root = path.resolve('.');
const browser = await chromium.connectOverCDP('http://localhost:9333');
const page = browser.contexts()[0].pages()[0];
page.setDefaultTimeout(30_000);
const invoke = (c, a) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
await page.waitForFunction(() => !!window.__TAURI_INTERNALS__, null, { timeout: 120_000 });
const st = await invoke('lock_state');
if (!st.unlocked) await invoke('vault_unlock', { path: path.join(root, 'tmp', 'ui-vault'), secret: 'correct horse battery staple', recovery: false });
await page.reload();
await page.waitForTimeout(2000);

// 1. Redaction on the W-2 (a text PDF): cover the whole top half, save, read the text back.
const docs = await invoke('docs_list', { filter: {} });
const w2 = docs.find((d) => d.doc_type === 'tax_form');
const before = (await invoke('doc_get', { id: w2.id })).text;
const secret = before.match(/\d{2,3},\d{3}\.\d{2}/)?.[0] ?? 'ACME';
console.log('W-2 text before has', JSON.stringify(secret), ':', before.includes(secret));
await page.locator('aside[aria-label="Sidebar"] button', { hasText: /^All documents/ }).first().click();
await page.waitForTimeout(800);
await page.locator('[role=row][data-id]', { hasText: 'W-2' }).first().click();
await page.waitForTimeout(1200);
await page.getByRole('button', { name: 'Edit PDF' }).click();
await page.waitForTimeout(3500);
await page.getByRole('button', { name: /^Redact/ }).first().click();
await page.locator('[data-page]').first().scrollIntoViewIfNeeded();
const box = await page.locator('[data-page]').first().boundingBox();
console.log('page box', Math.round(box.x), Math.round(box.y), Math.round(box.width), Math.round(box.height));
await page.mouse.move(box.x + 5, box.y + 5);
await page.mouse.down();
await page.mouse.move(box.x + box.width - 5, box.y + box.height * 0.6, { steps: 8 });
await page.mouse.up();
await page.waitForTimeout(500);
await page.screenshot({ path: 'tmp/shots2/17-redact-drawn.png' });
await page.keyboard.press('Control+s');
await page.waitForTimeout(8000);
const after = await invoke('doc_get', { id: w2.id });
const versions = await invoke('doc_versions', { id: w2.id });
console.log('after save: text has secret:', after.text.includes(secret), '| text length', after.text.length, '| versions', versions.length, versions[0]?.note ?? '');

// 2. Paste a screenshot (PNG) outside a text field.
await page.locator('[aria-label="Back"]').first().click().catch(() => {});
await page.waitForTimeout(1500);
await page.locator('aside[aria-label="Sidebar"] button', { hasText: /^Home/ }).first().click();
// A new image (not already in the vault): the app icon.
const png = [...fs.readFileSync(path.join(root, 'assets', 'icon.png'))];
const n0 = (await invoke('docs_list', { filter: {} })).length;
await page.evaluate((bytes) => {
  const dt = new DataTransfer();
  dt.items.add(new File([new Uint8Array(bytes)], 'image.png', { type: 'image/png' }));
  document.body.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true }));
}, png);
await page.getByRole('button', { name: /Add to vault/ }).click();
await page.waitForTimeout(4000);
const all = await invoke('docs_list', { filter: {} });
console.log('paste: documents', n0, '->', all.length, '| newest:', all[0]?.file_name);
await page.screenshot({ path: 'tmp/shots2/16-after-paste.png' });
await browser.close();
