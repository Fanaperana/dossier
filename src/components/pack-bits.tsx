import {
  Baby, BriefcaseBusiness, CalendarClock, CarFront, CircleCheck, CircleDashed, CircleDot, CircleX, FileText, Globe, GraduationCap, HeartPulse, House, IdCard, Landmark,
  Package, Plane, ReceiptText, Scale, ShieldCheck, Stamp, TriangleAlert, type LucideIcon,
} from 'lucide-react';
import type { ItemCheck, Pack, PackItem } from '@/lib/api';
import type { Tone } from '@/lib/meta';
import { cn } from '@/lib/utils';

/* Shared by the pack view (packs.tsx) and the pack editor (pack-editor.tsx). */

export const ITEM_STATE: Record<ItemCheck['state'], { label: string; tone: Tone; icon: LucideIcon }> = {
  ok: { label: 'Ready', tone: 'green', icon: CircleCheck },
  missing: { label: 'Missing', tone: 'gray', icon: CircleDashed },
  partial: { label: 'Not enough', tone: 'amber', icon: CircleDot },
  expired: { label: 'Expired', tone: 'red', icon: CircleX },
  too_old: { label: 'Too old', tone: 'amber', icon: CalendarClock },
  expires_soon: { label: 'Expires too soon', tone: 'amber', icon: TriangleAlert },
  needs_date: { label: 'Needs a date', tone: 'amber', icon: CalendarClock },
};

/** The Lucide icons a pack can use (stored by name; anything else is shown as an emoji). */
export const PACK_ICONS: Record<string, LucideIcon> = {
  package: Package, plane: Plane, house: House, landmark: Landmark, 'receipt-text': ReceiptText, 'car-front': CarFront, stamp: Stamp,
  'briefcase-business': BriefcaseBusiness, 'graduation-cap': GraduationCap, 'heart-pulse': HeartPulse, 'shield-check': ShieldCheck,
  'id-card': IdCard, baby: Baby, scale: Scale, globe: Globe, 'file-text': FileText,
};

export const PACK_EMOJI = ['✈️', '🏠', '🏦', '🧾', '🚗', '🛂', '🪪', '💼', '🎓', '🩺', '👪', '🐶', '🧳', '💳', '📦', '⭐'];

export const PACK_TONES: Tone[] = ['gray', 'blue', 'green', 'teal', 'amber', 'red', 'pink', 'purple', 'signal'];

export const softBg: Record<Tone, string> = {
  gray: 'bg-gray-soft text-muted-foreground',
  green: 'bg-green-soft text-green',
  amber: 'bg-amber-soft text-amber',
  red: 'bg-red-soft text-red',
  blue: 'bg-blue-soft text-blue',
  purple: 'bg-purple-soft text-purple',
  pink: 'bg-pink-soft text-pink',
  teal: 'bg-teal-soft text-teal',
  signal: 'bg-signal-soft text-signal',
};

export const solidBg: Record<Tone, string> = {
  gray: 'bg-muted-foreground',
  green: 'bg-green',
  amber: 'bg-amber',
  red: 'bg-red',
  blue: 'bg-blue',
  purple: 'bg-purple',
  pink: 'bg-pink',
  teal: 'bg-teal',
  signal: 'bg-signal',
};

export function packTone(p: Pick<Pack, 'tone'>): Tone {
  return (PACK_TONES as string[]).includes(p.tone) ? (p.tone as Tone) : 'gray';
}

/** A pack's icon on its tinted square. */
export function PackIcon({ pack, size = 'sm', className }: { pack: Pick<Pack, 'icon' | 'tone'>; size?: 'sm' | 'md' | 'lg'; className?: string }) {
  const Icon = PACK_ICONS[pack.icon || 'package'];
  const box = size === 'lg' ? 'size-10 rounded-lg text-[22px] [&_svg]:size-5' : size === 'md' ? 'size-7 rounded-md text-[15px] [&_svg]:size-4' : 'size-5 rounded text-[12px] [&_svg]:size-3.5';
  return (
    <span className={cn('inline-flex shrink-0 items-center justify-center leading-none', box, softBg[packTone(pack)], className)} aria-hidden>
      {Icon ? <Icon /> : pack.icon}
    </span>
  );
}

/* Days in plain words ----------------------------------------------- */

export type Unit = 'days' | 'weeks' | 'months' | 'years';
export const UNIT_DAYS: Record<Unit, number> = { days: 1, weeks: 7, months: 30, years: 365 };

/** The largest whole unit for a number of days: 180 → 6 months, 365 → 1 year, 45 → 45 days. */
export function splitDays(days: number): { n: number; unit: Unit } {
  for (const unit of ['years', 'months', 'weeks'] as Unit[]) if (days > 0 && days % UNIT_DAYS[unit] === 0) return { n: days / UNIT_DAYS[unit], unit };
  return { n: days, unit: 'days' };
}

/** "valid 6+ months", "not expired", or null. */
export function validText(days: number | null) {
  if (days == null) return null;
  if (days === 0) return 'not expired';
  const { n, unit } = splitDays(days);
  return `valid ${n}+ ${n === 1 ? unit.slice(0, -1) : unit}`;
}

/** "issued in the last 3 months", or null. */
export function issuedText(days: number | null) {
  if (days == null) return null;
  const { n, unit } = splitDays(days);
  return `issued in the last ${n === 1 ? unit.slice(0, -1) : `${n} ${unit}`}`;
}

/** One line in plain words: "Passport or National ID · valid 6+ months · optional". */
export function itemSummary(it: PackItem, typeLabel: (id: string) => string, countryName?: (code: string) => string) {
  const what = it.types.length
    ? it.types.length > 3
      ? `${it.types.slice(0, 3).map(typeLabel).join(', ')} or ${it.types.length - 3} more`
      : it.types.map(typeLabel).join(' or ')
    : it.proves
      ? `Anything that proves ${it.proves}`
      : 'No type chosen';
  return [
    it.count > 1 ? `${it.count} × ${what}` : what,
    validText(it.min_valid_days),
    issuedText(it.max_age_days),
    it.country ? `from ${countryName?.(it.country) ?? it.country}` : null,
    it.tags_any.length ? `tagged ${it.tags_any.map((t) => `#${t}`).join(' or ')}` : null,
    it.words_any.length ? `mentions ${it.words_any.map((w) => `“${w}”`).join(' or ')}` : null,
    it.optional ? 'optional' : null,
  ]
    .filter(Boolean)
    .join(' · ');
}

/* New items --------------------------------------------------------- */

export function blankItem(patch: Partial<PackItem> = {}): PackItem {
  return { id: '', label: '', types: [], proves: null, tags_any: [], words_any: [], country: null, min_valid_days: null, max_age_days: null, optional: false, note: '', count: 1, ...patch };
}

export const TEMPLATES: { name: string; icon: LucideIcon; item: Partial<PackItem> }[] = [
  { name: 'Photo ID', icon: IdCard, item: { label: 'Photo ID', types: ['passport', 'national_id', 'drivers_license', 'residence_permit'], min_valid_days: 0 } },
  { name: 'Proof of address', icon: House, item: { label: 'Proof of address (last 3 months)', proves: 'address', max_age_days: 90 } },
  { name: 'Bank statements', icon: Landmark, item: { label: '3 latest bank statements', types: ['bank_statement', 'bank_book'], max_age_days: 90, count: 3 } },
  { name: 'Payslips', icon: ReceiptText, item: { label: '3 latest payslips', types: ['payslip'], max_age_days: 90, count: 3 } },
  { name: 'Tax return', icon: FileText, item: { label: "Last year's tax return", types: ['tax_return'], max_age_days: 450 } },
  { name: 'Insurance', icon: ShieldCheck, item: { label: 'Insurance', types: ['insurance'], min_valid_days: 0 } },
];

/** A unique item id, so picks and keys stay apart (the core fixes duplicates too). */
export function newItemId(items: PackItem[]) {
  let n = items.length + 1;
  while (items.some((i) => i.id === `item-${n}`)) n++;
  return `item-${n}`;
}

export const PROVES: { id: string; label: string }[] = [
  { id: 'identity', label: 'Identity' },
  { id: 'address', label: 'Address' },
  { id: 'income', label: 'Income' },
  { id: 'status', label: 'Status' },
  { id: 'education', label: 'Education' },
  { id: 'ownership', label: 'Ownership' },
  { id: 'nationality', label: 'Nationality' },
];
