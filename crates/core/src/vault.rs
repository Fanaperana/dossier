//! An unlocked vault. Dropping it locks: the keys are zeroized and the database closed.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use serde::Serialize;

use crate::blobs::BlobStore;
use crate::crypto::{KdfParams, Key};
use crate::error::{Error, Result};
use crate::keyfile::KeyFile;

/// The context of the index (SQLCipher) key, derived from the data key.
pub(crate) const DB_KEY_CONTEXT: &str = "dossier 2026 index database";

pub struct Vault {
    dir: PathBuf,
    keyfile: Mutex<KeyFile>,
    dek: Key,
    conn: Mutex<Connection>,
    pub blobs: BlobStore,
    /// Found when the vault opened (a restore that could not be checked), shown with `info`.
    open_warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct VaultInfo {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub created_at: String,
    pub documents: i64,
    pub disk_bytes: u64,
    /// `vault.json` format and index schema version (`keyfile::FORMAT`, `db::SCHEMA_VERSION`).
    pub format: u32,
    pub schema: i64,
    /// Problems with the vault folder to show the user (sync conflict copies of the index).
    pub warnings: Vec<String>,
}

impl Vault {
    /// Create a new vault in an empty (or new) folder. Returns the vault and the recovery key,
    /// which the caller must show to the user once.
    pub fn create(dir: &Path, name: &str, passphrase: &str) -> Result<(Vault, String)> {
        Self::create_with(dir, name, passphrase, KdfParams::new_default(), KdfParams::new_default())
    }

    pub(crate) fn create_with(dir: &Path, name: &str, passphrase: &str, kdf: KdfParams, rkdf: KdfParams) -> Result<(Vault, String)> {
        if name.trim().is_empty() {
            return Err(Error::Invalid("the vault needs a name".into()));
        }
        if dir.join(crate::keyfile::FILE_NAME).exists() {
            return Err(Error::Invalid(format!("a vault already exists in {}", dir.display())));
        }
        std::fs::create_dir_all(dir)?;
        let nv = KeyFile::create(name, passphrase, kdf, rkdf)?;
        nv.keyfile.save(dir)?;
        let vault = Self::open_with_dek(dir, nv.keyfile, nv.dek)?;
        crate::packs::seed_builtin(&vault)?;
        Ok((vault, nv.recovery_key))
    }

    pub fn unlock(dir: &Path, passphrase: &str) -> Result<Vault> {
        crate::keyfile::check_format(dir)?;
        crate::rotate::recover(dir)?;
        let kf = KeyFile::load(dir)?;
        let dek = kf.unlock(passphrase)?;
        Self::open_with_dek(dir, kf, dek)
    }

    pub fn unlock_with_recovery(dir: &Path, recovery_key: &str) -> Result<Vault> {
        crate::keyfile::check_format(dir)?;
        crate::rotate::recover(dir)?;
        let kf = KeyFile::load(dir)?;
        let dek = kf.unlock_with_recovery(recovery_key)?;
        Self::open_with_dek(dir, kf, dek)
    }

    /// Unlock for the app: check the secret, then refuse with [`Error::InUse`] while another PC
    /// holds a fresh in-use lease (unless `force`), before the index is opened. The caller takes
    /// the lease with [`crate::lease::Guard::acquire`] once the session is live.
    pub fn unlock_checked(dir: &Path, secret: &str, recovery: bool, force: bool) -> Result<Vault> {
        // A vault from a newer Dossier is refused before anything in the folder is touched.
        crate::keyfile::check_format(dir)?;
        // Finish or undo a data-key rotation that was cut off (`rotate.rs`).
        crate::rotate::recover(dir)?;
        let kf = KeyFile::load(dir)?;
        let dek = if recovery { kf.unlock_with_recovery(secret)? } else { kf.unlock(secret)? };
        crate::lease::check(dir, force)?;
        Self::open_with_dek(dir, kf, dek)
    }

    fn open_with_dek(dir: &Path, keyfile: KeyFile, dek: Key) -> Result<Vault> {
        // First unlock after a restore: the backup's file list must carry this key's MAC.
        let open_warnings = crate::backup::check_restored(dir, &dek)?.into_iter().collect();
        let conn = crate::db::open(dir, &dek.derive(DB_KEY_CONTEXT))?;
        let blobs = BlobStore::new(dir, &dek);
        Ok(Vault { dir: dir.to_path_buf(), keyfile: Mutex::new(keyfile), dek, conn: Mutex::new(conn), blobs, open_warnings })
    }

    /// Set a new passphrase. `current` is the passphrase or the recovery key (after a recovery
    /// unlock the user does not know the passphrase). The data key stays the same: an old copy
    /// of `vault.json` still opens with the old passphrase; `rotate` replaces the key itself.
    pub fn change_passphrase(&self, current: &str, new: &str) -> Result<()> {
        let mut kf = self.keyfile.lock().map_err(|_| Error::Locked)?;
        if crate::rotate::unwrap_either(&kf, current)?.0 != self.dek.0 {
            return Err(Error::BadKey);
        }
        kf.set_passphrase(&self.dek, new, KdfParams::new_default())?;
        kf.save(&self.dir)?;
        drop(kf);
        crate::change::audit(&*self.conn()?, &crate::change::Actor::User, "passphrase.change", None, None)
    }

    pub fn conn(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| Error::Corrupt("the index lock was poisoned".into()))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn id(&self) -> String {
        self.keyfile.lock().map(|k| k.id.clone()).unwrap_or_default()
    }

    pub fn name(&self) -> String {
        self.keyfile.lock().map(|k| k.name.clone()).unwrap_or_default()
    }

    /// A key for hashing delegation tokens, bound to this vault.
    pub(crate) fn token_key(&self) -> Key {
        self.dek.derive("dossier 2026 delegation tokens")
    }

    /// A key for the backup manifest's MAC, bound to this vault's data key.
    pub(crate) fn manifest_key(&self) -> Key {
        manifest_key(&self.dek)
    }

    /// Encrypted files and thumbnails plus the index (with its write-ahead log), as the vault card says.
    fn disk_usage(&self) -> u64 {
        let db = crate::db::FILE_NAME;
        let index: u64 = [db.to_string(), format!("{db}-wal"), format!("{db}-shm")].iter().filter_map(|f| std::fs::metadata(self.dir.join(f)).ok()).map(|m| m.len()).sum();
        self.blobs.disk_usage() + index
    }

    pub fn info(&self) -> Result<VaultInfo> {
        let kf = self.keyfile.lock().map_err(|_| Error::Locked)?.clone();
        let (documents, schema) = {
            let c = self.conn()?;
            (c.query_row("SELECT count(*) FROM documents", [], |r| r.get(0))?, crate::db::schema_version(&c)?)
        };
        Ok(VaultInfo { id: kf.id, name: kf.name, dir: self.dir.display().to_string(), created_at: kf.created_at, documents, disk_bytes: self.disk_usage(), format: kf.format, schema, warnings: self.open_warnings.iter().cloned().chain(crate::lease::conflict_warning(&self.dir)).collect() })
    }
}

pub(crate) fn manifest_key(dek: &Key) -> Key {
    dek.derive("dossier 2026 backup manifest")
}

/// Refuse a path inside a system folder (Windows, Program Files, ProgramData, the Startup
/// folders). A file Dossier writes there could run at sign-in or replace a system file; a
/// folder there is no place for personal documents. Defense in depth: paths come from dialogs.
pub fn check_user_path(path: &Path) -> Result<()> {
    if is_system_path(path, &system_dirs()) {
        return Err(Error::Denied(format!("{} is a system folder; choose a folder of your own", path.display())));
    }
    Ok(())
}

fn system_dirs() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut out: Vec<PathBuf> = ["SystemRoot", "windir", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"].iter().filter_map(|k| env(k)).collect();
    if let Some(a) = env("APPDATA") {
        out.push(a.join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    }
    if let Some(p) = env("ProgramData") {
        out.push(p.join(r"Microsoft\Windows\Start Menu\Programs\StartUp"));
    }
    if !cfg!(windows) {
        out.extend(["/etc", "/bin", "/sbin", "/usr", "/boot", "/System", "/Library"].map(PathBuf::from));
    }
    out
}

/// Is `path` (resolved through `..` and links as far as it exists) inside one of `dirs`?
fn is_system_path(path: &Path, dirs: &[PathBuf]) -> bool {
    let resolved = resolve(path);
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_start_matches(r"\\?\").trim_end_matches('\\').to_lowercase();
    let p = norm(&resolved);
    dirs.iter().map(|d| norm(&resolve(d))).filter(|d| !d.is_empty()).any(|d| p == d || p.starts_with(&format!("{d}\\")))
}

/// The canonical form of the longest existing ancestor, with the rest appended. A `..` after a
/// folder that does not exist cancels that folder (Linux and macOS cannot canonicalize through a
/// missing folder; Windows resolves `..` by name).
fn resolve(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut rest = Vec::new();
    let mut skip = 0;
    let mut cur = path.to_path_buf();
    loop {
        if let Ok(c) = cur.canonicalize() {
            return rest.iter().rev().fold(c, |p, part| p.join(part));
        }
        let Some(parent) = cur.parent().map(Path::to_path_buf) else { return path.to_path_buf() };
        match cur.components().next_back() {
            Some(Component::Normal(_)) if skip > 0 => skip -= 1,
            Some(Component::Normal(name)) => rest.push(name.to_os_string()),
            Some(Component::ParentDir) => skip += 1,
            Some(Component::CurDir) => {}
            _ => return path.to_path_buf(),
        }
        cur = parent;
    }
}

/// Read the name of a vault without unlocking it (for the lock screen and workspace list).
pub fn peek_name(dir: &Path) -> Result<String> {
    Ok(KeyFile::load(dir)?.name)
}

#[cfg(test)]
pub(crate) fn test_vault() -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().expect("tempdir");
    let (v, _) = Vault::create_with(dir.path(), "Test", "test passphrase", KdfParams::new_fast(), KdfParams::new_fast()).expect("create vault");
    (dir, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_checked_refuses_a_vault_open_on_another_pc() {
        let (dir, v) = test_vault();
        drop(v);
        let lease = crate::lease::Lease { machine: "another machine".into(), pid: 1, heartbeat: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - 130 };
        std::fs::write(dir.path().join(crate::lease::FILE_NAME), serde_json::to_vec(&lease).unwrap()).unwrap();
        // A wrong passphrase is still reported as such; the lease is only checked after the secret.
        assert!(matches!(Vault::unlock_checked(dir.path(), "nope", false, false), Err(Error::BadKey)));
        let err = Vault::unlock_checked(dir.path(), "test passphrase", false, false).err().expect("refused");
        assert!(matches!(err, Error::InUse(_)), "{err}");
        assert!(err.to_string().starts_with("This vault is open on another PC (last seen 2 min ago)."));
        let v = Vault::unlock_checked(dir.path(), "test passphrase", false, true).expect("open anyway");
        assert!(v.info().unwrap().warnings.is_empty());
        std::fs::write(dir.path().join("index-DESKTOP-AB12.db"), b"x").unwrap();
        assert!(v.info().unwrap().warnings[0].contains("index-DESKTOP-AB12.db"));
    }

    /// After a recovery-key unlock the user does not know the passphrase: the recovery key
    /// counts as "current" for setting a new one. A wrong secret is still refused.
    #[test]
    fn recovery_key_can_set_a_new_passphrase() {
        let dir = tempfile::tempdir().unwrap();
        let (v, rk) = Vault::create_with(dir.path(), "Personal", "forgotten passphrase", KdfParams::new_fast(), KdfParams::new_fast()).unwrap();
        drop(v);
        let v = Vault::unlock_with_recovery(dir.path(), &rk).unwrap();
        assert!(v.change_passphrase("not the key", "brand new passphrase").is_err());
        v.change_passphrase(&rk.to_lowercase(), "brand new passphrase").expect("the recovery key counts as current");
        drop(v);
        assert!(Vault::unlock(dir.path(), "brand new passphrase").is_ok());
        assert!(Vault::unlock(dir.path(), "forgotten passphrase").is_err());
        assert!(Vault::unlock_with_recovery(dir.path(), &rk).is_ok(), "the recovery key still works");
    }

    /// A vault last opened by a newer Dossier (a higher index schema) is refused by this one
    /// with a clear message, and nothing in the folder changes.
    #[test]
    fn a_newer_index_is_refused_and_left_alone() {
        let (dir, v) = test_vault();
        assert_eq!(v.info().unwrap().schema, crate::db::SCHEMA_VERSION as i64);
        v.conn().unwrap().execute_batch(&format!("PRAGMA user_version = {}", crate::db::SCHEMA_VERSION + 1)).unwrap();
        drop(v);
        let snapshot = || {
            let mut files: Vec<(String, Vec<u8>)> = walkdir::WalkDir::new(dir.path()).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()).map(|e| (e.path().display().to_string(), std::fs::read(e.path()).unwrap())).collect();
            files.sort();
            files
        };
        let before = snapshot();
        for err in [Vault::unlock(dir.path(), "test passphrase").err().unwrap(), Vault::unlock_checked(dir.path(), "test passphrase", false, false).err().unwrap()] {
            assert!(matches!(err, Error::NewerFormat(_)), "{err}");
            assert!(err.to_string().contains("newer version of Dossier"), "{err}");
        }
        assert_eq!(before, snapshot(), "the refused vault was changed");
    }

    #[test]
    fn system_folders_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let sys = d.path().join("Windows");
        std::fs::create_dir_all(sys.join("System32")).unwrap();
        let dirs = vec![sys.clone()];
        assert!(is_system_path(&sys, &dirs));
        assert!(is_system_path(&sys.join("System32").join("new.dll"), &dirs), "a file that does not exist yet");
        assert!(is_system_path(&d.path().join("x").join("..").join("Windows").join("a.txt"), &dirs), "through ..");
        assert!(!is_system_path(&d.path().join("WindowsOld").join("a.txt"), &dirs), "only whole folder names");
        assert!(!is_system_path(&d.path().join("Documents").join("a.pdf"), &dirs));
        if cfg!(windows) && std::env::var_os("SystemRoot").is_some() {
            let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
            assert!(check_user_path(&root.join("System32").join("evil.dll")).is_err());
            if let Some(a) = std::env::var_os("APPDATA") {
                let startup = PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup\run.cmd");
                assert!(check_user_path(&startup).is_err());
            }
            assert!(check_user_path(d.path()).is_ok());
            // The commands that take a path: add a source, write a backup.
            let (_vd, v) = test_vault();
            let add = crate::change::Change::AddSource { path: root.join("System32").display().to_string() };
            assert!(matches!(crate::change::apply(&v, &crate::change::Actor::User, add), Err(Error::Denied(_))));
            assert!(matches!(crate::backup::export(&v, &root.join("evil.dossier")), Err(Error::Denied(_))));
        }
    }

    #[test]
    fn create_lock_unlock_and_no_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let (v, rk) = Vault::create_with(dir.path(), "Personal", "long passphrase", KdfParams::new_fast(), KdfParams::new_fast()).unwrap();
        crate::docs::insert_for_test(&v, "Passport JOHNSECRETDOE", "passport");
        drop(v);
        assert!(matches!(Vault::unlock(dir.path(), "bad passphrase"), Err(Error::BadKey)));
        let v = Vault::unlock(dir.path(), "long passphrase").unwrap();
        assert_eq!(v.info().unwrap().documents, 1);
        drop(v);
        let v = Vault::unlock_with_recovery(dir.path(), &rk).unwrap();
        assert_eq!(v.name(), "Personal");
        drop(v);
        for e in walkdir::WalkDir::new(dir.path()).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
            let bytes = std::fs::read(e.path()).unwrap();
            assert!(!bytes.windows(13).any(|w| w == b"JOHNSECRETDOE"), "plaintext found in {}", e.path().display());
        }
    }
}
