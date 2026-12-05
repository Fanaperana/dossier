// A FAKE fillable visa application form (AcroForm) to test "Fill from my vault".
//   node scripts/fixtures/make-form.mjs [out]   (default tmp/fixtures-form/visa-form.pdf)
import fs from 'node:fs';
import path from 'node:path';
import { PDFDocument, StandardFonts, rgb } from 'pdf-lib';

const out = path.resolve(process.argv[2] ?? 'tmp/fixtures-form/visa-form.pdf');
fs.mkdirSync(path.dirname(out), { recursive: true });
const doc = await PDFDocument.create();
const page = doc.addPage([595, 842]);
const font = await doc.embedFont(StandardFonts.Helvetica);
const bold = await doc.embedFont(StandardFonts.HelveticaBold);
page.drawText('APPLICATION FOR A VISITOR VISA (SAMPLE FORM)', { x: 50, y: 790, size: 15, font: bold });
page.drawText('Fill in every field in English. Dates as DD/MM/YYYY.', { x: 50, y: 770, size: 9, font, color: rgb(0.35, 0.35, 0.35) });
const form = doc.getForm();
const rows = [
  ['surname', 'Surname'],
  ['given_names', 'Given names'],
  ['date_of_birth', 'Date of birth (DD/MM/YYYY)'],
  ['nationality', 'Nationality'],
  ['passport_number', 'Passport number'],
  ['passport_expiry', 'Passport expiry date (DD/MM/YYYY)'],
  ['home_address', 'Home address'],
  ['employer', 'Current employer'],
  ['phone', 'Phone number'],
];
let y = 730;
for (const [name, label] of rows) {
  page.drawText(label, { x: 50, y: y + 6, size: 10, font });
  const f = form.createTextField(name);
  f.addToPage(page, { x: 250, y, width: 290, height: 20 });
  y -= 36;
}
page.drawText('Purpose of travel', { x: 50, y: y + 6, size: 10, font });
const dd = form.createDropdown('purpose');
dd.addOptions(['Tourism', 'Business', 'Study', 'Family visit']);
dd.addToPage(page, { x: 250, y, width: 160, height: 20 });
y -= 36;
page.drawText('I hold a valid passport', { x: 50, y: y + 4, size: 10, font });
form.createCheckBox('valid_passport').addToPage(page, { x: 250, y, width: 14, height: 14 });
fs.writeFileSync(out, await doc.save());
console.log('wrote', out);
