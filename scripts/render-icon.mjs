// Render assets/icon.svg to assets/icon.png (1024 px) for `pnpm tauri icon`.
import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';

const dir = path.join(process.env.LOCALAPPDATA ?? '', 'ms-playwright');
const c = fs.readdirSync(dir).filter((d) => /^chromium-\d+$/.test(d)).sort().at(-1);
const browser = await chromium.launch({ executablePath: path.join(dir, c, 'chrome-win64', 'chrome.exe') });
const page = await browser.newPage({ viewport: { width: 1024, height: 1024 } });
await page.setContent(`<body style="margin:0;background:transparent">${fs.readFileSync('assets/icon.svg', 'utf8')}</body>`);
await page.locator('svg').screenshot({ path: 'assets/icon.png', omitBackground: true });
await browser.close();
