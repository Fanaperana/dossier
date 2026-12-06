import { open, save } from '@tauri-apps/plugin-dialog';
import { ArchiveRestore, CircleAlert, FileArchive, FolderOpen, LoaderCircle, ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { api, type BackupManifest, type Workspace } from '@/lib/api';
import { bytes, day, joinPath, message, plural, relative } from '@/lib/utils';
import { Button, Field, Input } from './ui';

export function backupFileName(vault: string) {
  const d = new Date().toLocaleDateString('sv'); // the local day, as the user reads it
  return `Dossier ${vault.replace(/[\\/:*?"<>|]/g, ' ').trim()} ${d}.dossier`;
}

/** Make a backup file of the open vault. Returns a message for a toast. */
export async function createBackup(vaultName: string): Promise<string | null> {
  const path = await save({ defaultPath: backupFileName(vaultName), title: 'Save an encrypted backup', filters: [{ name: 'Dossier backup', extensions: ['dossier'] }] });
  if (!path) return null;
  const r = await api.backupExport(path);
  return `Backup saved: ${plural(r.files, 'file')}, ${bytes(r.bytes)}, in ${(r.millis / 1000).toFixed(1)} s.\n${r.path}`;
}

export function BackupCard({ vaultName, lastBackup, onDone, onError }: { vaultName: string; lastBackup: string | null; onDone(msg: string): void; onError(msg: string): void }) {
  const [busy, setBusy] = useState(false);
  const stale = !lastBackup || Date.now() - new Date(lastBackup).getTime() > 30 * 86_400_000;
  return (
    <div className="space-y-3">
      <div className="flex items-center gap-3">
        {stale ? <CircleAlert className="size-5 shrink-0 text-amber" /> : <ShieldCheck className="size-5 shrink-0 text-green" />}
        <div className="flex-1 text-[13px]">
          <div className="font-medium">{lastBackup ? `Last backup ${relative(lastBackup)}` : 'No backup yet'}</div>
          <div className="text-[12px] text-muted-foreground">{lastBackup ? day(lastBackup) : 'Make one now and keep it on a USB drive or in your cloud storage.'}</div>
        </div>
        <Button
          size="md"
          variant="primary"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            try {
              const m = await createBackup(vaultName);
              if (m) onDone(m);
            } catch (e) {
              onError(message(e));
            } finally {
              setBusy(false);
            }
          }}
        >
          {busy ? <LoaderCircle className="animate-spin" /> : <FileArchive />} Create backup…
        </Button>
      </div>
      <ol className="list-decimal space-y-1 rounded-md bg-muted px-3 py-2 pl-7 text-[12.5px] text-muted-foreground">
        <li>Create a backup: one <code className="font-mono">.dossier</code> file with every document, page, tag and setting.</li>
        <li>Copy it to the new computer (USB drive, cloud folder, network).</li>
        <li>Install Dossier there and choose <b>Restore a backup…</b> on the first screen.</li>
        <li>Open it with your passphrase or your recovery key.</li>
      </ol>
      <p className="text-[12px] text-faint">
        The backup stays encrypted: it is a copy of the vault as it is on disk, never decrypted. Without your passphrase or recovery key nobody can open it, not even you. Each file has a checksum, so a damaged copy is refused instead of
        restored half.
      </p>
    </div>
  );
}

/** Lock-screen flow: choose a backup, check it, restore it into an empty folder. */
export function RestoreBackup({ onRestored, onCancel }: { onRestored(w: Workspace): void; onCancel(): void }) {
  const [file, setFile] = useState<string | null>(null);
  const [info, setInfo] = useState<BackupManifest | null>(null);
  const [dest, setDest] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const choose = async () => {
    setError(null);
    const p = await open({ title: 'Choose a Dossier backup', filters: [{ name: 'Dossier backup', extensions: ['dossier'] }] });
    if (typeof p !== 'string') return;
    try {
      const m = await api.backupInspect(p);
      setFile(p);
      setInfo(m);
      setDest(await api.defaultVaultDir(m.vault_name));
    } catch (e) {
      setError(message(e));
    }
  };

  return (
    <div className="space-y-3">
      <div className="flex items-center gap-2">
        <ArchiveRestore className="size-4 text-signal" />
        <h2 className="font-heading text-[15px] font-bold">Restore a backup</h2>
      </div>
      <p className="text-[12.5px] text-muted-foreground">Moving to a new computer? Choose the .dossier file you made on the old one.</p>
      {!info ? (
        <Button size="md" className="h-9 w-full" onClick={() => void choose()}>
          <FileArchive /> Choose backup file…
        </Button>
      ) : (
        <>
          <div className="rounded-md border border-border bg-muted px-3 py-2 text-[12.5px]">
            <div className="font-medium">{info.vault_name}</div>
            <div className="text-muted-foreground">
              {plural(info.documents, 'document')} · {plural(info.pages, 'page')} · made {day(info.created_at)}
            </div>
            <div className="truncate text-faint" title={file ?? ''}>{file}</div>
          </div>
          <Field label="Restore into (an empty folder)">
            <div className="flex gap-1.5">
              <Input value={dest} onChange={(e) => setDest(e.target.value)} className="font-mono text-[12px]" />
              <Button
                size="md"
                aria-label="Choose folder"
                onClick={async () => {
                  const p = await open({ directory: true, title: 'Where should the vault live?' });
                  if (typeof p === 'string') setDest(joinPath(p, info.vault_name));
                }}
              >
                <FolderOpen />
              </Button>
            </div>
          </Field>
          <Button
            variant="primary"
            size="md"
            className="h-9 w-full"
            disabled={busy || !dest.trim()}
            onClick={async () => {
              setBusy(true);
              setError(null);
              try {
                onRestored(await api.backupRestore(file!, dest));
              } catch (e) {
                setError(message(e));
              } finally {
                setBusy(false);
              }
            }}
          >
            {busy ? <LoaderCircle className="animate-spin" /> : <ArchiveRestore />} Restore
          </Button>
        </>
      )}
      {error && <div className="text-[12.5px] text-red">{error}</div>}
      <button onClick={onCancel} className="text-[12px] text-muted-foreground hover:text-foreground">
        Back
      </button>
    </div>
  );
}
