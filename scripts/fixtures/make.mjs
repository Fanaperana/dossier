// Build a folder of FAKE personal documents (all names and numbers invented) to test the
// sweep → OCR → AI pipeline. Writes photos, text PDFs, a scan-only PDF, a DOCX, duplicates
// and junk, plus truth.json with the expected type, country and expiry.
//
//   node scripts/fixtures/make.mjs [outDir]     (default tmp/fixtures)

import fs from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';
import { Document, Packer, Paragraph, TextRun } from 'docx';

const out = path.resolve(process.argv[2] ?? 'tmp/fixtures');
const browsersDir = path.join(process.env.LOCALAPPDATA ?? '', 'ms-playwright');
const chromiumDir = fs.readdirSync(browsersDir).filter((d) => /^chromium-\d+$/.test(d)).sort().at(-1);
const executablePath = path.join(browsersDir, chromiumDir, 'chrome-win64', 'chrome.exe');

fs.rmSync(out, { recursive: true, force: true });
for (const d of ['Downloads', 'Desktop/old scans', 'Pictures/Phone', 'Documents/Taxes', 'Documents/Thailand']) fs.mkdirSync(path.join(out, d), { recursive: true });

const base = `<style>
  * { box-sizing: border-box; }
  body { margin: 0; font-family: Arial, Helvetica, sans-serif; color: #1d2433; }
  .mono { font-family: 'Courier New', monospace; letter-spacing: 2px; }
  .th { font-family: 'Leelawadee UI', 'Tahoma', sans-serif; }
</style>`;

/** A card on a table, slightly turned, like a phone photo. */
const photo = (inner, { w = 1100, h = 760, turn = -2.2, bg = '#8a7a66' } = {}) => `${base}
<body style="width:${w + 260}px;height:${h + 220}px;background:radial-gradient(circle at 30% 20%, #a8987f, ${bg});display:flex;align-items:center;justify-content:center">
  <div style="width:${w}px;height:${h}px;transform:rotate(${turn}deg);box-shadow:0 18px 40px rgba(0,0,0,.45);border-radius:22px;overflow:hidden">${inner}</div>
</body>`;

const docs = [
  {
    file: 'Pictures/Phone/IMG_20240311_101532.jpg',
    truth: { doc_type: 'passport', country: 'US', expiry: '2031-03-14' },
    html: photo(`<div style="width:100%;height:100%;background:linear-gradient(135deg,#eef2f7,#d9e3ee);padding:38px 44px;position:relative">
      <div style="font-weight:700;font-size:26px;letter-spacing:1px">PASSPORT &nbsp;&nbsp; UNITED STATES OF AMERICA</div>
      <div style="display:flex;gap:36px;margin-top:26px">
        <div style="width:230px;height:290px;background:#c9ced6;border-radius:8px;display:flex;align-items:center;justify-content:center;color:#7a828f">PHOTO</div>
        <div style="font-size:19px;line-height:1.55">
          <div style="font-size:13px;color:#5a6475">Type / Code / Passport No.</div><div>P &nbsp; USA &nbsp; <b>A12345678</b></div>
          <div style="font-size:13px;color:#5a6475">Surname</div><div><b>SAMPLE</b></div>
          <div style="font-size:13px;color:#5a6475">Given Names</div><div><b>JANE MARIE</b></div>
          <div style="font-size:13px;color:#5a6475">Nationality</div><div>UNITED STATES OF AMERICA</div>
          <div style="font-size:13px;color:#5a6475">Date of birth</div><div>02 FEB 1990</div>
          <div style="font-size:13px;color:#5a6475">Date of issue &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp; Date of expiration</div><div>15 MAR 2021 &nbsp;&nbsp;&nbsp; 14 MAR 2031</div>
          <div style="font-size:13px;color:#5a6475">Authority</div><div>United States Department of State</div>
        </div>
      </div>
      <div class="mono" style="position:absolute;bottom:34px;left:44px;font-size:24px">P&lt;USASAMPLE&lt;&lt;JANE&lt;MARIE&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;<br>A123456780USA9002021F3103145&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;04</div>
    </div>`),
  },
  {
    file: 'Desktop/old scans/passport_old.png',
    truth: { doc_type: 'passport', country: 'US', expiry: '2019-06-01' },
    html: photo(`<div style="width:100%;height:100%;background:#e9e4d6;padding:38px 44px;font-size:19px;line-height:1.6">
      <div style="font-weight:700;font-size:24px">PASSPORT · UNITED STATES OF AMERICA</div>
      <div style="margin-top:18px">Passport No. <b>Z98765432</b></div><div>Surname: SAMPLE &nbsp; Given names: JANE MARIE</div>
      <div>Date of issue: 02 JUN 2009</div><div>Date of expiration: 01 JUN 2019</div><div>Nationality: USA</div>
      <div class="mono" style="margin-top:60px;font-size:22px">P&lt;USASAMPLE&lt;&lt;JANE&lt;MARIE&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;</div></div>`, { turn: 1.4, bg: '#5d6b5a' }),
  },
  {
    file: 'Documents/Thailand/scan_thai_id.jpg',
    truth: { doc_type: 'national_id', country: 'TH', expiry: '2027-08-15' },
    html: photo(`<div style="width:100%;height:100%;background:linear-gradient(120deg,#e9f1fb,#f7e9ef);padding:30px 40px;font-size:20px" class="th">
      <div style="font-size:30px;font-weight:700">บัตรประจำตัวประชาชน <span style="font-size:20px;font-family:Arial">Thai National ID Card</span></div>
      <div style="margin-top:14px;font-size:24px">เลขประจำตัวประชาชน &nbsp; <b style="font-family:Arial;letter-spacing:2px">1 2345 67890 12 3</b></div>
      <div style="margin-top:12px">ชื่อตัวและชื่อสกุล &nbsp; นางสาว สมใจ ตัวอย่าง</div>
      <div style="font-family:Arial">Name &nbsp; Miss Somjai</div><div style="font-family:Arial">Last name &nbsp; Tuayang</div>
      <div style="margin-top:8px">เกิดวันที่ 9 ม.ค. 2535 &nbsp; <span style="font-family:Arial">Date of Birth 9 Jan. 1992</span></div>
      <div>ที่อยู่ 99/1 หมู่ 4 ต.ช้างเผือก อ.เมืองเชียงใหม่ จ.เชียงใหม่</div>
      <div style="display:flex;gap:60px;margin-top:22px;font-size:18px">
        <div>16 ส.ค. 2561<br><span style="font-family:Arial">16 Aug. 2018</span><br>วันออกบัตร <span style="font-family:Arial">Date of Issue</span></div>
        <div>15 ส.ค. 2570<br><span style="font-family:Arial">15 Aug. 2027</span><br>วันบัตรหมดอายุ <span style="font-family:Arial">Date of Expiry</span></div>
      </div></div>`, { w: 1080, h: 680, turn: 2.6 }),
  },
  {
    file: 'Documents/Thailand/house_book.jpg',
    truth: { doc_type: 'household_registration', country: 'TH', expiry: null },
    html: photo(`<div style="width:100%;height:100%;background:#f4f1e6;padding:40px 48px;font-size:22px;line-height:1.8" class="th">
      <div style="text-align:center;font-size:30px;font-weight:700">ทะเบียนบ้าน (ท.ร. 14)</div>
      <div>เลขรหัสประจำบ้าน 5001-012345-6</div><div>ที่อยู่ บ้านเลขที่ 99/1 หมู่ที่ 4</div>
      <div>ตำบล ช้างเผือก อำเภอ เมืองเชียงใหม่ จังหวัด เชียงใหม่</div><div>ชื่อหมู่บ้าน ตัวอย่างวิลล่า</div>
      <div>สำนักทะเบียน ท้องถิ่นเทศบาลนครเชียงใหม่</div><div>วันเดือนปีที่กำหนดบ้านเลขที่ 3 มีนาคม 2555</div>
      <div style="margin-top:30px">ลงชื่อ ............................ นายทะเบียน</div></div>`, { w: 980, h: 1180, turn: -1.2, bg: '#6f604b' }),
  },
  {
    file: 'Pictures/Phone/IMG_20250902_183011.jpg',
    truth: { doc_type: 'drivers_license', country: 'US', expiry: '2026-12-20' },
    html: photo(`<div style="width:100%;height:100%;background:linear-gradient(160deg,#fdf6e3,#e8f0f6);padding:30px 40px;font-size:19px;line-height:1.5">
      <div style="display:flex;justify-content:space-between;font-weight:700"><span style="font-size:30px;color:#1f4e8c">California</span><span style="font-size:22px;margin-top:8px">DRIVER LICENSE</span></div>
      <div style="display:flex;gap:30px;margin-top:20px">
        <div style="width:200px;height:250px;background:#c9ced6;border-radius:6px"></div>
        <div><div>DL <b style="font-size:24px">D1234567</b> &nbsp; CLASS C</div><div>EXP <b style="color:#b3261e">12/20/2026</b></div>
        <div>LN SAMPLE</div><div>FN JANE MARIE</div><div>1234 MAIN STREET</div><div>SACRAMENTO, CA 95814</div>
        <div>DOB 02/02/1990 &nbsp; SEX F &nbsp; HGT 5'-06"</div><div>ISS 12/18/2021</div></div></div></div>`, { w: 1000, h: 640, turn: 3.1, bg: '#4d4a52' }),
  },
  {
    file: 'Desktop/old scans/birth cert.png',
    truth: { doc_type: 'birth_certificate', country: 'US', expiry: null },
    html: `${base}<body style="width:1100px;height:1400px;background:#fbf8ee;padding:70px;font-family:Georgia,serif;font-size:22px;line-height:1.7">
      <div style="text-align:center;font-size:20px">STATE OF OREGON</div><div style="text-align:center;font-size:36px;font-weight:700">CERTIFICATE OF LIVE BIRTH</div>
      <div style="margin-top:40px">Name of child: <b>JANE MARIE SAMPLE</b></div><div>Date of birth: February 2, 1990</div><div>Place of birth: Portland, Multnomah County, Oregon</div>
      <div>Mother: ANNA SAMPLE &nbsp;&nbsp; Father: ROBERT SAMPLE</div><div>State file number: 136-90-004512</div><div>Date filed: February 9, 1990</div>
      <div style="margin-top:60px">This is a true certification of the facts on file with the Oregon Center for Health Statistics.</div></body>`,
  },
  // Grounding cases (found in a test pass): the AI invented an expiry from "renews every March",
  // and a country and expiry for a certificate whose only Thai is its file name. Neither file
  // prints an expiry or a country, so both must come out empty. Their type is not scored.
  {
    file: 'Pictures/Phone/IMG_20251104_092210.jpg',
    truth: { doc_type: ['other', 'certificate', 'receipt'], country: null, expiry: null, group: 'grounding' },
    html: photo(`<div style="width:100%;height:100%;background:linear-gradient(135deg,#1f2937,#374151);color:#f9fafb;padding:40px 48px;font-size:24px;line-height:1.6">
      <div style="display:flex;justify-content:space-between;align-items:center"><b style="font-size:40px;letter-spacing:2px;color:#facc15">FITLIFE GYM</b><span style="font-size:20px">MEMBERSHIP CARD</span></div>
      <div style="margin-top:40px">Member: <b>Alex Testman</b></div>
      <div>Member no. <b>GM-20417</b></div>
      <div>Joined: 14 Feb 2025</div>
      <div>Plan: Annual, all clubs</div>
      <div style="margin-top:30px;font-size:20px;color:#d1d5db">Membership renews every March. Show this card at the front desk.</div>
    </div>`, { w: 1000, h: 620, turn: -1.6, bg: '#5b5048' }),
  },
  {
    file: 'Downloads/IMG_2041.jpg',
    truth: { doc_type: null },
    html: `${base}<body style="width:1400px;height:1000px;background:radial-gradient(circle at 40% 40%,#f2c98b,#c77d4a 40%,#3d5a40 70%,#1f2a22)"></body>`,
  },
  {
    file: 'Downloads/Screenshot 2026-05-01 213301.png',
    truth: { doc_type: null },
    html: `${base}<body style="width:900px;height:1300px;background:#0b141a;color:#e9edef;font-size:24px;padding:30px">
      <div style="font-weight:700;margin-bottom:30px">Group chat · Weekend plans</div>
      ${['are we still on for saturday?', 'yes! bbq at noon 🍔', 'who brings the drinks', 'i can bring chips and salsa', 'lol last time we ran out of ice', 'bringing 3 bags this time', 'perfect see you all there'].map((m, i) => `<div style="margin:16px ${i % 2 ? '0 0 auto' : 'auto 0 0'};max-width:560px;background:${i % 2 ? '#005c4b' : '#202c33'};padding:14px 18px;border-radius:14px">${m}</div>`).join('')}</body>`,
  },
];

const pdfs = [
  {
    file: 'Documents/Taxes/W2_2025_Acme.pdf',
    truth: { doc_type: 'tax_form', country: 'US', expiry: null },
    html: `${base}<body style="padding:40px;font-size:13px"><div style="display:flex;justify-content:space-between;font-weight:700;font-size:18px"><span>Form W-2 Wage and Tax Statement</span><span>2025</span></div>
      <div style="font-size:11px">Department of the Treasury—Internal Revenue Service · Copy B—To Be Filed With Employee's FEDERAL Tax Return</div>
      <table style="width:100%;border-collapse:collapse;margin-top:16px" border="1" cellpadding="8">
      <tr><td>a Employee's social security number<br><b>XXX-XX-4821</b></td><td>1 Wages, tips, other compensation<br><b>84,250.00</b></td><td>2 Federal income tax withheld<br><b>11,932.18</b></td></tr>
      <tr><td>b Employer identification number (EIN)<br><b>12-3456789</b></td><td>3 Social security wages<br><b>84,250.00</b></td><td>4 Social security tax withheld<br><b>5,223.50</b></td></tr>
      <tr><td colspan="1">c Employer's name, address, and ZIP code<br><b>ACME CORPORATION<br>500 Market Street, San Francisco, CA 94105</b></td><td>5 Medicare wages and tips<br><b>84,250.00</b></td><td>6 Medicare tax withheld<br><b>1,221.63</b></td></tr>
      <tr><td>e Employee's first name and initial · Last name<br><b>JANE M SAMPLE</b><br>1234 Main Street, Sacramento, CA 95814</td><td>15 State CA</td><td>17 State income tax<br><b>4,102.77</b></td></tr></table></body>`,
  },
  {
    file: 'Downloads/statement_oct2026.pdf',
    truth: { doc_type: 'utility_bill', country: 'US', expiry: null },
    html: `${base}<body style="padding:46px;font-size:14px;line-height:1.6"><div style="display:flex;justify-content:space-between"><b style="font-size:26px;color:#00589c">Pacific Gas and Electric Company</b><span>Account No: 5501234567-8<br>Statement Date: 10/22/2026<br>Due Date: 11/12/2026</span></div>
      <div style="margin-top:24px"><b>Service For:</b><br>JANE SAMPLE<br>1234 MAIN ST<br>SACRAMENTO, CA 95814</div>
      <h3>Your Account Summary</h3><table style="width:60%"><tr><td>Amount Due on Previous Statement</td><td>$142.10</td></tr><tr><td>Payment(s) Received Since Last Statement</td><td>-$142.10</td></tr>
      <tr><td>Current PG&amp;E Electric Delivery Charges</td><td>$98.44</td></tr><tr><td>Current Gas Charges</td><td>$31.02</td></tr><tr><td><b>Total Amount Due</b></td><td><b>$129.46</b></td></tr></table>
      <p>Billing period: 09/20/2026 - 10/19/2026 (30 billing days). Service address: 1234 MAIN ST, SACRAMENTO CA 95814.</p></body>`,
  },
  {
    file: 'Documents/ใบรับรองถิ่นที่อยู่ residence.pdf',
    truth: { doc_type: ['certificate', 'household_registration', 'residence_permit', 'letter', 'other'], country: null, expiry: null, group: 'grounding' },
    html: `${base}<body style="padding:60px;font-size:15px;line-height:1.7"><div style="font-size:24px;font-weight:700">CERTIFICATE OF RESIDENCE - Sample Town Office</div>
      <p>This certifies that Mali Testdee lives at 12 Sample Road. Issued 3 March 2026.</p>
      ${Array.from({ length: 12 }, (_, i) => `<div>Line ${i + 1}: reference RC-2026-${1000 + i}. Valid for official use.</div>`).join('')}
      <p style="margin-top:40px">Registrar, Sample Town Office</p></body>`,
  },
  {
    file: 'Documents/Thailand/kbank_statement.pdf',
    scan: true,
    truth: { doc_type: 'bank_statement', country: 'TH', expiry: null },
    html: `${base}<body style="width:1240px;padding:70px;font-size:22px;line-height:1.7;background:#fff"><div style="display:flex;justify-content:space-between"><b style="font-size:34px;color:#138f2d">KASIKORNBANK</b><span>Statement of Account<br>01/09/2026 - 30/09/2026</span></div>
      <div style="margin-top:30px">Account Name: MISS SOMJAI TUAYANG<br>Account No.: xxx-x-x4567-x<br>Branch: Chiang Mai Nimman</div>
      <table style="width:100%;margin-top:30px;border-collapse:collapse" border="1" cellpadding="10"><tr><th>Date</th><th>Description</th><th>Withdrawal</th><th>Deposit</th><th>Balance</th></tr>
      <tr><td>01/09/2026</td><td>Opening balance</td><td></td><td></td><td>182,440.15</td></tr><tr><td>05/09/2026</td><td>Salary transfer ACME TH</td><td></td><td>65,000.00</td><td>247,440.15</td></tr>
      <tr><td>12/09/2026</td><td>Rent payment</td><td>18,000.00</td><td></td><td>229,440.15</td></tr><tr><td>30/09/2026</td><td>Closing balance</td><td></td><td></td><td>229,440.15</td></tr></table></body>`,
  },
];

const browser = await chromium.launch({ executablePath });
const page = await browser.newPage({ deviceScaleFactor: 1 });
const truth = {};

for (const d of docs) {
  await page.setContent(d.html);
  const p = path.join(out, d.file);
  await page.screenshot({ path: p, fullPage: true, type: p.endsWith('.png') ? 'png' : 'jpeg', quality: p.endsWith('.png') ? undefined : 82 });
  truth[d.file] = d.truth;
}
for (const d of pdfs) {
  const p = path.join(out, d.file);
  if (d.scan) {
    // A scan: the page becomes one picture, so the PDF has no text layer and needs OCR.
    await page.setViewportSize({ width: 1240, height: 1754 });
    await page.setContent(d.html);
    const png = await page.screenshot({ type: 'jpeg', quality: 70 });
    await page.setContent(`<body style="margin:0"><img style="width:100%;transform:rotate(0.6deg)" src="data:image/jpeg;base64,${png.toString('base64')}"></body>`);
    await page.pdf({ path: p, format: 'A4', printBackground: true, margin: { top: 0, bottom: 0, left: 0, right: 0 } });
  } else {
    await page.setContent(d.html);
    await page.pdf({ path: p, format: 'Letter', printBackground: true });
  }
  truth[d.file] = d.truth;
}
await browser.close();

// A DOCX employment letter.
const letter = new Document({
  sections: [{
    children: [
      'ACME CORPORATION · 500 Market Street, San Francisco, CA 94105',
      'October 3, 2026',
      'To Whom It May Concern,',
      'This letter confirms that Jane Marie Sample has been employed by Acme Corporation as a Senior Analyst since March 1, 2021. Her current annual base salary is USD 84,250. Her employment is full-time and permanent.',
      'Please contact HR at hr@acme.example for employment verification.',
      'Sincerely,',
      'Robert Smith, HR Manager',
    ].map((t) => new Paragraph({ children: [new TextRun(t)], spacing: { after: 200 } })),
  }],
});
fs.writeFileSync(path.join(out, 'Documents/employment verification letter.docx'), await Packer.toBuffer(letter));
truth['Documents/employment verification letter.docx'] = { doc_type: 'employment_letter', country: 'US', expiry: null };

// The same passport photo saved twice (WhatsApp copy): must be found as a duplicate.
fs.copyFileSync(path.join(out, 'Pictures/Phone/IMG_20240311_101532.jpg'), path.join(out, 'Downloads/WhatsApp Image 2024-03-11.jpg'));
// Either copy may be kept; the other must be marked as a duplicate.
truth['Downloads/WhatsApp Image 2024-03-11.jpg'] = { ...truth['Pictures/Phone/IMG_20240311_101532.jpg'], twin: 'Pictures/Phone/IMG_20240311_101532.jpg' };
truth['Pictures/Phone/IMG_20240311_101532.jpg'].twin = 'Downloads/WhatsApp Image 2024-03-11.jpg';

// Junk that the sweep must skip before reading: a tiny icon and a program.
fs.writeFileSync(path.join(out, 'Downloads/icon.png'), Buffer.alloc(900, 1));
fs.writeFileSync(path.join(out, 'Downloads/setup.exe'), Buffer.alloc(50_000, 7));

fs.writeFileSync(path.join(out, 'truth.json'), JSON.stringify(truth, null, 2));
console.log(`Wrote ${Object.keys(truth).length} test files to ${out}`);
