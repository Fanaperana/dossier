import {
  Award, Baby, BookOpen, BookUser, BriefcaseBusiness, Car, CarFront, CircleCheck, CircleDashed, CalendarClock, CalendarX2, File, FilePen, FileSpreadsheet, Gavel,
  GraduationCap, HandCoins, HardHat, HeartHandshake, House, HousePlus, IdCard, Image, KeyRound, Landmark, Mail, Map, PenLine, PlugZap, Receipt, ReceiptText,
  Scale, ScrollText, ShieldCheck, Split, Stamp, Stethoscope, Syringe, Umbrella, type LucideIcon,
} from 'lucide-react';
import type { Status } from './api';

/** Icons for the type ids in crates/core/src/doctypes.rs (the core sends Lucide names). */
const ICONS: Record<string, LucideIcon> = {
  'book-user': BookUser, 'id-card': IdCard, 'car-front': CarFront, 'house-plus': HousePlus, stamp: Stamp, baby: Baby, 'heart-handshake': HeartHandshake,
  split: Split, 'shield-check': ShieldCheck, house: House, 'pen-line': PenLine, landmark: Landmark, 'file-spreadsheet': FileSpreadsheet,
  'receipt-text': ReceiptText, 'briefcase-business': BriefcaseBusiness, 'hard-hat': HardHat, 'book-open': BookOpen, 'plug-zap': PlugZap,
  'key-round': KeyRound, map: Map, car: Car, umbrella: Umbrella, 'hand-coins': HandCoins, receipt: Receipt, 'graduation-cap': GraduationCap,
  'scroll-text': ScrollText, award: Award, stethoscope: Stethoscope, syringe: Syringe, 'file-signature': FilePen, gavel: Gavel, scale: Scale,
  image: Image, mail: Mail, file: File,
};

export function iconByName(name: string | undefined): LucideIcon {
  return (name && ICONS[name]) || File;
}

export type Tone = 'gray' | 'green' | 'amber' | 'red' | 'blue' | 'purple' | 'pink' | 'teal' | 'signal';

/** One colour per type group, so a long table is easy to scan. */
export const GROUP_TONE: Record<string, Tone> = {
  Identity: 'blue',
  Tax: 'purple',
  Income: 'green',
  Finance: 'teal',
  Address: 'amber',
  Property: 'pink',
  Education: 'signal',
  Health: 'red',
  Legal: 'gray',
  Other: 'gray',
};

export const STATUS: Record<Status, { label: string; tone: Tone; icon: LucideIcon }> = {
  valid: { label: 'Valid', tone: 'green', icon: CircleCheck },
  expiring: { label: 'Expiring', tone: 'amber', icon: CalendarClock },
  expired: { label: 'Expired', tone: 'red', icon: CalendarX2 },
  no_expiry: { label: 'No expiry', tone: 'gray', icon: CircleDashed },
};
