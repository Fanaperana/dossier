import { open } from '@tauri-apps/plugin-dialog';
import { ArchiveRestore, ArrowLeft, Check, TriangleAlert, ChevronRight, FolderOpen, KeyRound, LoaderCircle, Lock, Plus, ShieldCheck, FolderLock } from 'lucide-react';
import { useEffect, useState, type FormEvent, type ReactNode } from 'react';
import { RestoreBackup } from '@/components/backup';
import { DicewarePicker } from '@/components/diceware';
import { RecoveryKeyBox } from '@/components/secret';
import { Button, Field, Input } from '@/components/ui';
import { api, type VaultInfo, type Workspace } from '@/lib/api';
import { useToast } from '@/lib/toast';
import { cn, joinPath, message, relative, shortPath } from '@/lib/utils';

function Shell({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-full items-center justify-center bg-sidebar">
      <div className="w-[420px] max-w-[calc(100vw-32px)]">
        <div className="mb-6 flex items-center justify-center gap-2.5">
          <span className="flex size-9 items-center justify-center rounded-lg bg-signal text-white dark:text-black">
            <FolderLock className="size-5" />
          </span>
          <span className="font-heading text-[22px] font-bold">Dossier</span>
        </div>
        <div className="rounded-xl border border-border bg-card p-5 shadow-sm">{children}</div>
        <p className="mt-4 text-center text-[11.5px] text-faint">Encrypted on this PC. No account, no cloud.</p>
      </div>
    </div>
  );
}

/** A rough strength hint: length and character classes. Not a guarantee. */
function strength(p: string) {
  const classes = [/[a-z]/, /[A-Z]/, /\d/, /[^A-Za-z0-9]/].filter((r) => r.test(p)).length;
  const words = p.trim().split(/\s+/).length;
  const score = Math.min(4, Math.floor(p.length / 5) + classes - 1 + (words >= 4 ? 1 : 0));
  return Math.max(0, score);
}

/** `switching`: opened from "Switch or create vault…": always list the vaults, with the open,
 *  create and restore choices, instead of only the last vault's passphrase box. */
export function LockScreen({ onUnlocked, switching = false }: { onUnlocked(info: VaultInfo): void; switching?: boolean }) {
  const [workspaces, setWorkspaces] = useState<Workspace[] | null>(null);
  const [mode, setMode] = useState<'unlock' | 'create' | 'restore'>('unlock');
  const [chosen, setChosen] = useState<Workspace | null>(null);

  const load = () =>
    void api.workspaces().then((w) => {
      setWorkspaces(w);
      const existing = w.filter((x) => x.exists);
      if (!existing.length) setMode('create');
      setChosen((c) => c ?? existing[0] ?? null);
    });
  useEffect(load, []);

  if (!workspaces) return <Shell><LoaderCircle className="mx-auto size-5 animate-spin text-faint" /></Shell>;
  if (mode === 'restore') {
    return (
      <Shell>
        <RestoreBackup
          onCancel={() => setMode(workspaces.some((w) => w.exists) ? 'unlock' : 'create')}
          onRestored={(w) => {
            setChosen({ ...w, exists: true });
            setMode('unlock');
            load();
          }}
        />
      </Shell>
    );
  }
  if (mode === 'create') return <CreateVault canGoBack={workspaces.some((w) => w.exists)} onBack={() => setMode('unlock')} onUnlocked={onUnlocked} onRestore={() => setMode('restore')} />;
  return (
    <Shell>
      <Unlock workspaces={workspaces.filter((w) => w.exists)} switching={switching} chosen={chosen} onChoose={setChosen} onUnlocked={onUnlocked} onCreate={() => setMode('create')} onRestore={() => setMode('restore')} onReload={load} />
    </Shell>
  );
}

function Unlock({ workspaces, switching, chosen, onChoose, onUnlocked, onCreate, onRestore, onReload }: { workspaces: Workspace[]; switching: boolean; chosen: Workspace | null; onChoose(w: Workspace): void; onUnlocked(i: VaultInfo): void; onCreate(): void; onRestore(): void; onReload(): void }) {
  const [secret, setSecret] = useState('');
  const [recovery, setRecovery] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Another PC holds the vault (its in-use marker is fresh): offer "Open anyway".
  const [inUse, setInUse] = useState(false);
  const [recovered, setRecovered] = useState<{ info: VaultInfo; key: string } | null>(null);
  const toast = useToast();

  const submit = async (e: FormEvent | null, force = false) => {
    e?.preventDefault();
    if (!chosen) return;
    setBusy(true);
    setError(null);
    try {
      const info = await api.unlock(chosen.path, secret, recovery, force);
      setInUse(false);
      for (const w of info.warnings ?? []) toast(w, 'error');
      // Opened with the recovery key: the passphrase is probably forgotten. Offer a new one now.
      if (recovery) setRecovered({ info, key: secret });
      else onUnlocked(info);
    } catch (err) {
      const msg = message(err);
      setError(msg);
      const busyElsewhere = msg.startsWith('This vault is open on another PC');
      setInUse(busyElsewhere);
      if (!busyElsewhere) setSecret('');
    } finally {
      setBusy(false);
    }
  };

  if (recovered) return <NewPassphrase recoveryKey={recovered.key} onDone={() => onUnlocked(recovered.info)} />;
  const hints = folderHints(workspaces);
  const newest = newestOfSameName(workspaces);
  return (
    <form onSubmit={submit} className="space-y-4">
      {switching && <div className="text-[12.5px] text-muted-foreground">Choose a vault and unlock it, or open, create or restore another one below.</div>}
      {workspaces.length > 1 || switching ? (
        <div className="space-y-1">
          {workspaces.map((w) => (
            <button
              type="button"
              key={w.path}
              onClick={() => onChoose(w)}
              className={cn('flex w-full items-center gap-2.5 rounded-md border px-3 py-2 text-left', chosen?.path === w.path ? 'border-signal bg-signal-soft' : 'border-border hover:bg-hover')}
            >
              <Lock className="size-4 shrink-0 text-muted-foreground" />
              <div className="min-w-0 flex-1">
                <div className="flex min-w-0 items-center gap-1.5 text-[13px] font-medium">
                  <span className="truncate">{w.name}</span>
                  {/* Two vaults with the same name: the folder that differs, and which was opened last. */}
                  {hints.get(w.path) && (
                    <span title={w.path} className="shrink-0 truncate rounded bg-muted px-1.5 font-mono text-[11px] font-normal text-muted-foreground">
                      in {hints.get(w.path)}
                    </span>
                  )}
                  {newest.has(w.path) && <span className="shrink-0 text-[11px] font-normal text-signal">last opened</span>}
                </div>
                <div className="truncate text-[11.5px] text-faint">{shortPath(w.path, 2)} · opened {relative(w.last_opened)}</div>
              </div>
              {chosen?.path === w.path && <Check className="size-4 text-signal" />}
            </button>
          ))}
        </div>
      ) : (
        chosen && (
          <div className="text-center">
            <div className="font-heading text-[15px] font-bold">{chosen.name}</div>
            <div className="text-[12px] text-faint">{shortPath(chosen.path, 3)}</div>
          </div>
        )
      )}
      <Field label={recovery ? 'Recovery key' : 'Passphrase'}>
        <Input
          type={recovery ? 'text' : 'password'}
          autoFocus
          value={secret}
          onChange={(e) => setSecret(e.target.value)}
          placeholder={recovery ? 'XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX' : ''}
          className={cn('h-9', recovery && 'font-mono uppercase')}
        />
      </Field>
      {error && <div className="text-[12.5px] text-red">{error}</div>}
      {inUse && (
        <div className="space-y-2 rounded-md border border-border bg-hover p-2.5 text-[12.5px] text-muted-foreground">
          <p>Opening a vault on two PCs at once can damage its index when your sync app copies one PC's changes over the other's.</p>
          <Button className="w-full" disabled={busy} onClick={() => submit(null, true)}>
            <TriangleAlert /> Open anyway
          </Button>
        </div>
      )}
      <Button type="submit" variant="primary" size="md" className="h-9 w-full" disabled={!secret || busy || !chosen}>
        {busy ? <LoaderCircle className="animate-spin" /> : <ShieldCheck />} Unlock
      </Button>
      <div className="flex items-center justify-between text-[12px]">
        <button type="button" onClick={() => (setRecovery(!recovery), setSecret(''), setError(null))} className="flex items-center gap-1 text-muted-foreground hover:text-foreground">
          <KeyRound className="size-3.5" /> {recovery ? 'Use the passphrase' : 'Forgot it? Use the recovery key'}
        </button>
      </div>
      <div className="flex gap-2 border-t border-border pt-3">
        <Button
          className="flex-1"
          onClick={async () => {
            const p = await open({ directory: true, title: 'Open a vault folder (it has vault.json)' });
            if (typeof p !== 'string') return;
            try {
              await api.workspaceAdd(p);
              onReload();
            } catch (err) {
              setError(message(err));
            }
          }}
        >
          <FolderOpen /> Open a vault…
        </Button>
        <Button className="flex-1" onClick={onCreate}>
          <Plus /> New vault
        </Button>
      </div>
      <Button className="w-full" onClick={onRestore}>
        <ArchiveRestore /> Restore a backup…
      </Button>
    </form>
  );
}

/** Right after a recovery-key unlock: set a new passphrase, with the recovery key as the current secret. */
function NewPassphrase({ recoveryKey, onDone }: { recoveryKey: string; onDone(): void }) {
  const [pw, setPw] = useState('');
  const [again, setAgain] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const toast = useToast();
  return (
    <form
      className="space-y-3"
      onSubmit={async (e) => {
        e.preventDefault();
        if (pw !== again) return setError('The passphrases are not the same.');
        setBusy(true);
        setError(null);
        try {
          await api.changePassphrase(recoveryKey, pw);
          toast('New passphrase set. Your recovery key still works.');
          onDone();
        } catch (err) {
          setError(message(err));
        } finally {
          setBusy(false);
        }
      }}
    >
      <div>
        <h2 className="font-heading text-[15px] font-bold">Set a new passphrase</h2>
        <p className="mt-1 text-[12.5px] text-muted-foreground">You opened the vault with the recovery key. Choose a new passphrase so you can open it next time without the key.</p>
      </div>
      <Field label="New passphrase" hint="8 characters or more. Type your own, or roll random words below: 6 words are very strong.">
        <Input type="password" autoFocus value={pw} onChange={(e) => setPw(e.target.value)} className="h-9" />
      </Field>
      <DicewarePicker
        value={pw}
        onRoll={(p) => {
          setPw(p);
          setAgain(p);
        }}
      />
      <Field label="New passphrase again">
        <Input type="password" value={again} onChange={(e) => setAgain(e.target.value)} className="h-9" />
      </Field>
      {error && <div className="text-[12.5px] text-red">{error}</div>}
      <Button type="submit" variant="primary" size="md" className="h-9 w-full" disabled={busy || pw.length < 8 || !again}>
        {busy ? <LoaderCircle className="animate-spin" /> : <ShieldCheck />} Set passphrase
      </Button>
      <Button className="w-full" disabled={busy} onClick={onDone}>
        Not now
      </Button>
    </form>
  );
}

function CreateVault({ canGoBack, onBack, onUnlocked, onRestore }: { canGoBack: boolean; onBack(): void; onUnlocked(i: VaultInfo): void; onRestore(): void }) {
  const [name, setName] = useState('Personal');
  const [path, setPath] = useState('');
  const [pathTouched, setPathTouched] = useState(false);
  const [pw, setPw] = useState('');
  const [again, setAgain] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [created, setCreated] = useState<{ info: VaultInfo; key: string } | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    if (!pathTouched) void api.defaultVaultDir(name || 'Personal').then(setPath);
  }, [name, pathTouched]);

  const s = strength(pw);
  if (created) {
    return (
      <Shell>
        <div className="space-y-4">
          <div>
            <h2 className="font-heading text-[15px] font-bold">Your recovery key</h2>
            <p className="mt-1 text-[12.5px] text-muted-foreground">If you forget your passphrase, this key is the only way back in. Nobody else can reset it. Write it on paper and keep it somewhere safe.</p>
          </div>
          <RecoveryKeyBox value={created.key} />
          <label className="flex items-start gap-2 text-[13px]">
            <input type="checkbox" checked={saved} onChange={(e) => setSaved(e.target.checked)} className="mt-0.5 size-4 accent-[var(--signal)]" />I wrote it down or printed it. I understand it is shown only now.
          </label>
          <Button variant="primary" size="md" className="h-9 w-full" disabled={!saved} onClick={() => onUnlocked(created.info)}>
            Open my vault <ChevronRight />
          </Button>
        </div>
      </Shell>
    );
  }

  return (
    <Shell>
      <form
        className="space-y-3"
        onSubmit={async (e) => {
          e.preventDefault();
          if (pw !== again) return setError('The passphrases are not the same.');
          setBusy(true);
          setError(null);
          try {
            const r = await api.create(path, name, pw);
            setCreated({ info: r.info, key: r.recovery_key });
          } catch (err) {
            setError(message(err));
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="flex items-center gap-2">
          {canGoBack && (
            <Button variant="ghost" size="icon-sm" aria-label="Back" onClick={onBack}>
              <ArrowLeft />
            </Button>
          )}
          <h2 className="font-heading text-[15px] font-bold">Create a vault</h2>
          <button type="button" onClick={onRestore} className="ml-auto flex items-center gap-1 text-[12px] text-signal hover:underline">
            <ArchiveRestore className="size-3.5" /> Moving from another PC?
          </button>
        </div>
        <p className="text-[12.5px] text-muted-foreground">One vault per area of life works well: Personal, Family, Business.</p>
        <Field label="Name">
          <Input value={name} onChange={(e) => setName(e.target.value)} autoFocus />
        </Field>
        <Field label="Folder" hint="Encrypted files go here. A synced folder (OneDrive) works as an off-site backup.">
          <div className="flex gap-1.5">
            <Input value={path} onChange={(e) => (setPath(e.target.value), setPathTouched(true))} className="font-mono text-[12px]" />
            <Button
              size="md"
              aria-label="Choose folder"
              onClick={async () => {
                const p = await open({ directory: true, title: 'Choose where the vault lives' });
                if (typeof p === 'string') {
                  setPath(joinPath(p, name || 'Dossier'));
                  setPathTouched(true);
                }
              }}
            >
              <FolderOpen />
            </Button>
          </div>
        </Field>
        <Field label="Passphrase" hint="8 characters or more. Type your own, or roll random words below: 6 words are very strong.">
          <Input type="password" value={pw} onChange={(e) => setPw(e.target.value)} className="h-9" />
        </Field>
        <DicewarePicker
          value={pw}
          onRoll={(p) => {
            setPw(p);
            setAgain(p);
          }}
        />
        {pw && (
          <div className="flex items-center gap-2">
            <div className="flex flex-1 gap-1">
              {[0, 1, 2, 3].map((i) => (
                <span key={i} className={cn('h-1 flex-1 rounded-full', i < s ? (s >= 3 ? 'bg-green' : s >= 2 ? 'bg-amber' : 'bg-red') : 'bg-gray-soft')} />
              ))}
            </div>
            <span className="w-14 text-right text-[11.5px] text-faint">{['Weak', 'Weak', 'Fair', 'Good', 'Strong'][s]}</span>
          </div>
        )}
        <Field label="Passphrase again">
          <Input type="password" value={again} onChange={(e) => setAgain(e.target.value)} className="h-9" />
        </Field>
        {error && <div className="text-[12.5px] text-red">{error}</div>}
        <Button type="submit" variant="primary" size="md" className="h-9 w-full" disabled={busy || pw.length < 8 || !again || !name.trim() || !path.trim()}>
          {busy ? <LoaderCircle className="animate-spin" /> : <ShieldCheck />} Create encrypted vault
        </Button>
      </form>
    </Shell>
  );
}

/**
 * For vaults that share a name: the nearest folder in their paths (from the vault folder up)
 * that differs between them, e.g. "Documents" and "l-restored" for two "Personal" vaults.
 */
function folderHints(ws: Workspace[]) {
  const out = new Map<string, string>();
  const groups = new Map<string, Workspace[]>();
  for (const w of ws) groups.set(w.name.trim().toLowerCase(), [...(groups.get(w.name.trim().toLowerCase()) ?? []), w]);
  for (const g of groups.values()) {
    if (g.length < 2) continue;
    const segs = g.map((w) => w.path.split(/[\\/]/).filter(Boolean).reverse());
    const depth = Math.max(...segs.map((x) => x.length));
    let found = false;
    for (let d = 0; d < depth && !found; d++) {
      const vals = segs.map((x) => x[d] ?? x.at(-1)!);
      if (new Set(vals.map((v) => v.toLowerCase())).size !== g.length) continue;
      g.forEach((w, i) => out.set(w.path, vals[i]!));
      found = true;
    }
    if (!found) g.forEach((w) => out.set(w.path, shortPath(w.path, 2)));
  }
  return out;
}

/** Paths of the most recently opened vault of each repeated name. */
function newestOfSameName(ws: Workspace[]) {
  const out = new Set<string>();
  const by = new Map<string, Workspace[]>();
  for (const w of ws) by.set(w.name.trim().toLowerCase(), [...(by.get(w.name.trim().toLowerCase()) ?? []), w]);
  for (const g of by.values()) {
    const opened = g.filter((w) => w.last_opened).sort((a, b) => b.last_opened!.localeCompare(a.last_opened!));
    if (g.length > 1 && opened[0]) out.add(opened[0].path);
  }
  return out;
}
