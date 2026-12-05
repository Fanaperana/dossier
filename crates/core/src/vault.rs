//! An unlocked vault. Dropping it locks: the keys are zeroized and the database closed.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use serde::Serialize;

use crate::blobs::BlobStore;
use crate::crypto::{KdfParams, Key};
use crate::error::{Error, Result};
use crate::keyfile::KeyFile;

pub struct Vault {
    dir: PathBuf,
    keyfile: Mutex<KeyFile>,
    dek: Key,
    conn: Mutex<Connection>,
    pub blobs: BlobStore,
}

#[derive(Clone, Debug, Serialize)]
pub struct VaultInfo {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub created_at: String,
    pub documents: i64,
    pub disk_bytes: u64,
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
        let kf = KeyFile::load(dir)?;
        let dek = kf.unlock(passphrase)?;
        Self::open_with_dek(dir, kf, dek)
    }

    pub fn unlock_with_recovery(dir: &Path, recovery_key: &str) -> Result<Vault> {
        let kf = KeyFile::load(dir)?;
        let dek = kf.unlock_with_recovery(recovery_key)?;
        Self::open_with_dek(dir, kf, dek)
    }

    /// Unlock for the app: check the secret, then refuse with [`Error::InUse`] while another PC
    /// holds a fresh in-use lease (unless `force`), before the index is opened. The caller takes
    /// the lease with [`crate::lease::Guard::acquire`] once the session is live.
    pub fn unlock_checked(dir: &Path, secret: &str, recovery: bool, force: bool) -> Result<Vault> {
        let kf = KeyFile::load(dir)?;
        let dek = if recovery { kf.unlock_with_recovery(secret)? } else { kf.unlock(secret)? };
        crate::lease::check(dir, force)?;
        Self::open_with_dek(dir, kf, dek)
    }

    fn open_with_dek(dir: &Path, keyfile: KeyFile, dek: Key) -> Result<Vault> {
        let conn = crate::db::open(dir, &dek.derive("dossier 2026 index database"))?;
        let blobs = BlobStore::new(dir, &dek);
        Ok(Vault { dir: dir.to_path_buf(), keyfile: Mutex::new(keyfile), dek, conn: Mutex::new(conn), blobs })
    }

    pub fn change_passphrase(&self, current: &str, new: &str) -> Result<()> {
        let mut kf = self.keyfile.lock().map_err(|_| Error::Locked)?;
        kf.unlock(current)?;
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

    /// Encrypted files and thumbnails plus the index (with its write-ahead log), as the vault card says.
    fn disk_usage(&self) -> u64 {
        let db = crate::db::FILE_NAME;
        let index: u64 = [db.to_string(), format!("{db}-wal"), format!("{db}-shm")].iter().filter_map(|f| std::fs::metadata(self.dir.join(f)).ok()).map(|m| m.len()).sum();
        self.blobs.disk_usage() + index
    }

    pub fn info(&self) -> Result<VaultInfo> {
        let kf = self.keyfile.lock().map_err(|_| Error::Locked)?.clone();
        let documents = self.conn()?.query_row("SELECT count(*) FROM documents", [], |r| r.get(0))?;
        Ok(VaultInfo { id: kf.id, name: kf.name, dir: self.dir.display().to_string(), created_at: kf.created_at, documents, disk_bytes: self.disk_usage(), warnings: crate::lease::conflict_warning(&self.dir).into_iter().collect() })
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
