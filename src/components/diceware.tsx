import { Check, Copy, Dices, Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import { Button, Tip } from '@/components/ui';
import { api } from '@/lib/api';
import { useToast } from '@/lib/toast';
import { cn, message } from '@/lib/utils';

/** Bits of entropy per Diceware word: log2(7776), the EFF large wordlist. */
const BITS_PER_WORD = Math.log2(7776);

const CHOICES = [
  { words: 4, note: 'Good' },
  { words: 6, note: 'Strong' },
  { words: 8, note: 'Strongest' },
] as const;

/** Entropy of a passphrase that is exactly `words` Diceware words, rounded to whole bits. */
export const dicewareBits = (words: number) => Math.round(words * BITS_PER_WORD);

/**
 * Roll a Diceware passphrase: 4, 6 or 8 words drawn by the core from the EFF large wordlist with
 * the OS random generator. `onRoll` receives the words; the caller fills both passphrase fields.
 * The words are shown so they can be written down; they are never stored.
 */
export function DicewarePicker({ value, onRoll }: { value: string; onRoll(passphrase: string): void }) {
  const toast = useToast();
  const [words, setWords] = useState<number>(6);
  const [rolled, setRolled] = useState<string | null>(null);
  const [show, setShow] = useState(true);
  const [busy, setBusy] = useState(false);
  const current = rolled !== null && rolled === value ? rolled : null;

  const roll = async (n = words) => {
    setBusy(true);
    try {
      const p = await api.generatePassphrase(n);
      setRolled(p);
      setShow(true);
      onRoll(p);
    } catch (e) {
      toast(message(e), 'error');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-2 rounded-md border border-border bg-muted/40 p-2">
      <div className="flex items-center gap-2">
        <Tip label="Roll random words (Diceware)">
          <Button type="button" variant="default" size="md" onClick={() => void roll()} disabled={busy} aria-label="Roll a Diceware passphrase">
            <Dices className={cn(busy && 'animate-spin')} /> Roll words
          </Button>
        </Tip>
        <div className="flex rounded-md border border-input bg-card p-0.5" role="radiogroup" aria-label="Number of words">
          {CHOICES.map((c) => (
            <button
              key={c.words}
              type="button"
              role="radio"
              aria-checked={words === c.words}
              title={`${c.words} words · about ${dicewareBits(c.words)} bits · ${c.note}`}
              onClick={() => {
                setWords(c.words);
                if (current) void roll(c.words);
              }}
              className={cn('h-6 rounded px-2 text-[12px] font-medium tabular-nums text-muted-foreground hover:text-foreground', words === c.words && 'bg-signal-soft text-signal')}
            >
              {c.words}
            </button>
          ))}
        </div>
        <span className="text-[11.5px] tabular-nums text-faint">words · ≈{dicewareBits(words)} bits</span>
      </div>
      {current && (
        <div className="space-y-1.5">
          <div className="flex items-start gap-1">
            {/* Two columns read top to bottom like a written list: 1-2 / 3-4 / ... with numbers in a fixed column. */}
            <ol className={cn('grid flex-1 grid-cols-2 gap-1 font-mono text-[13px]', !show && 'blur-[5px] select-none')}>
              {current.split(' ').map((w, i) => (
                <li key={i} className="flex h-7 min-w-0 items-center gap-2 rounded-md border border-input bg-card px-2">
                  <span className="w-3.5 shrink-0 text-right text-[10.5px] tabular-nums text-faint">{i + 1}</span>
                  <span className="truncate">{w}</span>
                </li>
              ))}
            </ol>
            <Tip label={show ? 'Hide' : 'Show'}>
              <Button type="button" variant="ghost" size="icon" onClick={() => setShow(!show)} aria-label={show ? 'Hide the words' : 'Show the words'}>
                {show ? <EyeOff /> : <Eye />}
              </Button>
            </Tip>
            <CopyOnce text={current} />
          </div>
          <p className="text-[11.5px] leading-snug text-muted-foreground">
            {current.split(' ').length} random words from 7,776 · about {dicewareBits(current.split(' ').length)} bits. Write them on paper in this order, with spaces. Dossier does not keep them.
          </p>
        </div>
      )}
    </div>
  );
}

/** Copy with a short-lived clipboard: cleared after 60 s if it still holds the words. */
function CopyOnce({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  return (
    <Tip label="Copy (the clipboard is cleared after 60 s)">
      <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label="Copy the words"
        onClick={async () => {
          await navigator.clipboard.writeText(text);
          setDone(true);
          setTimeout(() => setDone(false), 1500);
          setTimeout(() => {
            void navigator.clipboard.readText().then(
              (t) => (t === text ? navigator.clipboard.writeText('') : undefined),
              () => {},
            );
          }, 60_000);
        }}
      >
        {done ? <Check /> : <Copy />}
      </Button>
    </Tip>
  );
}
