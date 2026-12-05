// Showing a secret once (a recovery key, an access token) and letting the user keep it.
//
// Copy goes through the system clipboard, which may keep it (Windows clipboard history and cloud
// sync, Universal Clipboard on a Mac, a clipboard manager on Linux). So Copy says so, and 60 s later the clipboard is cleared
// if it still holds the secret. Print goes through the print queue, which can keep a spool file
// until the page prints: the button says so too.

import { Check, Copy, Printer } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui';
import { cn, platform } from '@/lib/utils';

export const CLEAR_AFTER_MS = 60_000;

/** Where the system may keep what was copied, worded for this platform. */
export const CLIPBOARD_KEEPS = {
  windows: 'Windows may keep what you copy in clipboard history (Win+V) and, if clipboard sync is on, in the cloud.',
  mac: 'macOS may pass what you copy to your other Apple devices (Universal Clipboard), and a clipboard manager may keep it.',
  linux: 'A clipboard manager, if you use one, may keep what you copy.',
}[platform];

export const COPY_WARNING = `Copied. ${CLIPBOARD_KEEPS} Dossier clears the clipboard in 60 s if it still holds it; paste it now.`;

/** Copy `text`, then clear the clipboard after 60 s if it still holds `text` (not if the user copied something else). */
export async function copySecret(text: string) {
  await navigator.clipboard.writeText(text);
  window.setTimeout(() => {
    void navigator.clipboard
      .readText()
      .then((now) => (now === text ? navigator.clipboard.writeText('') : undefined))
      .catch(() => {});
  }, CLEAR_AFTER_MS);
}

/** A Copy button for a secret, with the clipboard warning shown under it once used. */
export function CopySecretButton({ text, className, small }: { text: string; className?: string; small?: boolean }) {
  const [done, setDone] = useState(false);
  const copy = () => void copySecret(text).then(() => setDone(true));
  return small ? (
    <button onClick={copy} className={cn('flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-hover hover:text-foreground', className)}>
      {done ? <Check className="size-3.5 text-green" /> : <Copy className="size-3.5" />} {done ? 'Copied' : 'Copy'}
    </button>
  ) : (
    <Button className={className} onClick={copy}>
      {done ? <Check className="text-green" /> : <Copy />} {done ? 'Copied' : 'Copy'}
    </Button>
  );
}

/** The recovery key box with Copy and Print, and what each of them does. */
export function RecoveryKeyBox({ value }: { value: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="space-y-2">
      <div className="rounded-lg border-2 border-dashed border-signal/50 bg-signal-soft px-3 py-4 text-center font-mono text-[15px] font-bold tracking-wider">{value}</div>
      <div className="flex gap-2">
        <span className="flex-1" onClickCapture={() => setCopied(true)}>
          <CopySecretButton text={value} className="w-full" />
        </span>
        <Button className="flex-1" onClick={() => window.print()}>
          <Printer /> Print
        </Button>
      </div>
      <p className="text-[11.5px] text-faint">
        {copied ? `${COPY_WARNING} ` : 'Writing it on paper is safest. '}
        Print sends it to your printer; the system can keep a copy in the print queue until the page prints.
      </p>
    </div>
  );
}
