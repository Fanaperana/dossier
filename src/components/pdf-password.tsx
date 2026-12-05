import { invoke } from '@tauri-apps/api/core';
import { KeyRound } from 'lucide-react';
import { useState } from 'react';
import { useToast } from '@/lib/toast';
import { message } from '@/lib/utils';
import { Button, Dialog, Input } from './ui';

/** The core's reason text for a PDF that opens only with a password (`Error::NeedsPassword`). */
export const needsPassword = (reason?: string | null) => !!reason && reason.includes('protected with a password');

/**
 * "Enter password…" for a protected PDF in the Inbox (`kind: 'inbox'`) or the vault (`kind: 'doc'`).
 * The password goes to the core once, is kept in memory only while the file is read, and is never saved.
 */
export function PdfPasswordButton({ kind, id, onDone }: { kind: 'inbox' | 'doc'; id: string; onDone?(): void }) {
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [pw, setPw] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    if (!pw) return;
    setBusy(true);
    setError(null);
    try {
      await invoke(kind === 'inbox' ? 'inbox_unlock_pdf' : 'doc_unlock_pdf', { id, password: pw });
      setOpen(false);
      toast(kind === 'inbox' ? 'Reading the PDF. It moves to To review when it is read.' : 'Read again. The AI fills in the details in a moment.');
      onDone?.();
    } catch (e) {
      setError(message(e));
    } finally {
      setPw('');
      setBusy(false);
    }
  };

  return (
    <>
      <Button size="sm" onClick={() => (setError(null), setOpen(true))}>
        <KeyRound /> Enter password…
      </Button>
      <Dialog open={open} onOpenChange={(v) => (setOpen(v), v || setPw(''))} title="Open a protected PDF" description="The password is used only to read this file now. It is not saved; the vault keeps the original, still protected, file." width={420}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
          className="space-y-3"
        >
          <Input type="password" autoFocus autoComplete="off" placeholder="PDF password" value={pw} onChange={(e) => setPw(e.target.value)} aria-label="PDF password" />
          {error && <div className="text-[12.5px] text-red">{error}</div>}
          <div className="flex justify-end gap-2">
            <Button type="button" variant="ghost" size="md" onClick={() => setOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" variant="primary" size="md" disabled={busy || !pw}>
              Open
            </Button>
          </div>
        </form>
      </Dialog>
    </>
  );
}
