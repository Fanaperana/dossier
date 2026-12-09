//! `vault.json`: the only plaintext file in a vault. It holds the vault name, the KDF parameters
//! and the data key wrapped twice (passphrase and recovery key). It holds no document data.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::crypto::{self, KdfParams, Key, Sealed};
use crate::error::{Error, Result};

pub const FILE_NAME: &str = "vault.json";
const WRAP_AAD: &[u8] = b"dossier/dek/v1";

/// The `vault.json` format this app writes and reads. Raise it only for a change an older app
/// must not misread (it then refuses the vault instead of damaging it).
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeyFile {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub kdf: KdfParams,
    pub wrapped: Sealed,
    pub recovery_kdf: KdfParams,
    pub recovery: Sealed,
}

/// What `create` returns: the key file, the unlocked data key, and the recovery key to show once.
pub struct NewVault {
    pub keyfile: KeyFile,
    pub dek: Key,
    pub recovery_key: String,
}

impl KeyFile {
    pub fn create(name: &str, passphrase: &str, kdf: KdfParams, recovery_kdf: KdfParams) -> Result<NewVault> {
        check_passphrase(passphrase)?;
        let dek = Key::random();
        let recovery_key = crypto::new_recovery_key();
        let wrapped = crypto::seal(&kdf.derive(passphrase.as_bytes())?, &dek.0, WRAP_AAD);
        let rk = crypto::normalize_recovery_key(&recovery_key);
        let recovery = crypto::seal(&recovery_kdf.derive(rk.as_bytes())?, &dek.0, WRAP_AAD);
        let keyfile = KeyFile {
            format: FORMAT,
            id: uuid::Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            created_at: crate::now(),
            kdf,
            wrapped,
            recovery_kdf,
            recovery,
        };
        Ok(NewVault { keyfile, dek, recovery_key })
    }

    pub fn unlock(&self, passphrase: &str) -> Result<Key> {
        unwrap_dek(&self.kdf.derive(passphrase.as_bytes())?, &self.wrapped)
    }

    pub fn unlock_with_recovery(&self, recovery_key: &str) -> Result<Key> {
        let rk = crypto::normalize_recovery_key(recovery_key);
        unwrap_dek(&self.recovery_kdf.derive(rk.as_bytes())?, &self.recovery)
    }

    /// Wrap the same data key under a new passphrase. Documents are not re-encrypted.
    pub fn set_passphrase(&mut self, dek: &Key, passphrase: &str, kdf: KdfParams) -> Result<()> {
        check_passphrase(passphrase)?;
        self.wrapped = crypto::seal(&kdf.derive(passphrase.as_bytes())?, &dek.0, WRAP_AAD);
        self.kdf = kdf;
        Ok(())
    }

    /// The same vault (id, name, date) with a new data key wrapped by `passphrase` and by a new
    /// recovery key, which is returned to show once. Used by data-key rotation (`rotate.rs`).
    pub fn rewrap(&self, dek: &Key, passphrase: &str, kdf: KdfParams, recovery_kdf: KdfParams) -> Result<(KeyFile, String)> {
        check_passphrase(passphrase)?;
        let recovery_key = crypto::new_recovery_key();
        let rk = crypto::normalize_recovery_key(&recovery_key);
        let kf = KeyFile {
            wrapped: crypto::seal(&kdf.derive(passphrase.as_bytes())?, &dek.0, WRAP_AAD),
            recovery: crypto::seal(&recovery_kdf.derive(rk.as_bytes())?, &dek.0, WRAP_AAD),
            kdf,
            recovery_kdf,
            ..self.clone()
        };
        Ok((kf, recovery_key))
    }

    pub fn load(dir: &Path) -> Result<Self> {
        let p = dir.join(FILE_NAME);
        let text = std::fs::read_to_string(&p).map_err(|_| Error::NotFound(format!("no vault at {}", dir.display())))?;
        check_format_of(&text)?;
        let kf: KeyFile = serde_json::from_str(&text).map_err(|e| Error::Corrupt(format!("vault.json: {e}")))?;
        Ok(kf)
    }

    /// Write atomically: a temp file, then rename, so a crash never leaves a half key file.
    pub fn save(&self, dir: &Path) -> Result<()> {
        let tmp = dir.join(format!("{FILE_NAME}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, dir.join(FILE_NAME))?;
        Ok(())
    }
}

/// Refuse a `vault.json` written by a newer app before anything else touches the folder (the
/// rotation journal, the index). Reads only the `format` field, so a newer layout still gets
/// this clear message instead of a parse error.
pub fn check_format(dir: &Path) -> Result<()> {
    match std::fs::read_to_string(dir.join(FILE_NAME)) {
        Ok(text) => check_format_of(&text),
        Err(_) => Err(Error::NotFound(format!("no vault at {}", dir.display()))),
    }
}

fn check_format_of(text: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Head {
        format: u32,
    }
    let head: Head = serde_json::from_str(text).map_err(|e| Error::Corrupt(format!("vault.json: {e}")))?;
    if head.format > FORMAT {
        return Err(newer("vault file", u64::from(head.format), u64::from(FORMAT)));
    }
    if head.format == 0 {
        return Err(Error::Corrupt("vault.json: format 0".into()));
    }
    Ok(())
}

/// The message for a vault from a newer Dossier.
pub(crate) fn newer(what: &str, found: u64, max: u64) -> Error {
    Error::NewerFormat(format!(
        "This vault was made by a newer version of Dossier ({what} format {found}; this app reads up to {max}). Update Dossier to open it. The vault was not changed."
    ))
}

fn unwrap_dek(kek: &Key, sealed: &Sealed) -> Result<Key> {
    let raw = crypto::open(kek, sealed, WRAP_AAD)?;
    let arr: [u8; crypto::KEY_LEN] = raw.as_slice().try_into().map_err(|_| Error::Corrupt("data key length".into()))?;
    Ok(Key(arr))
}

fn check_passphrase(p: &str) -> Result<()> {
    if p.chars().count() < 8 {
        return Err(Error::Invalid("the passphrase must have 8 or more characters".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_paths() {
        let nv = KeyFile::create("Personal", "correct horse", KdfParams::new_fast(), KdfParams::new_fast()).unwrap();
        assert_eq!(nv.keyfile.unlock("correct horse").unwrap().0, nv.dek.0);
        assert!(matches!(nv.keyfile.unlock("wrong pass"), Err(Error::BadKey)));
        let typed = nv.recovery_key.to_lowercase().replace('-', " ");
        assert_eq!(nv.keyfile.unlock_with_recovery(&typed).unwrap().0, nv.dek.0);
    }

    #[test]
    fn a_newer_format_is_refused_with_a_clear_message() {
        let d = tempfile::tempdir().unwrap();
        let nv = KeyFile::create("P", "first pass", KdfParams::new_fast(), KdfParams::new_fast()).unwrap();
        nv.keyfile.save(d.path()).unwrap();
        assert!(check_format(d.path()).is_ok() && KeyFile::load(d.path()).is_ok());
        let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join(FILE_NAME)).unwrap()).unwrap();
        v["format"] = serde_json::json!(FORMAT + 1);
        v["a_field_from_the_future"] = serde_json::json!({"x": 1});
        let before = serde_json::to_vec(&v).unwrap();
        std::fs::write(d.path().join(FILE_NAME), &before).unwrap();
        for err in [check_format(d.path()).unwrap_err(), KeyFile::load(d.path()).unwrap_err()] {
            assert!(matches!(err, Error::NewerFormat(_)), "{err}");
            assert!(err.to_string().contains("newer version of Dossier") && err.to_string().contains("not changed"), "{err}");
        }
        assert_eq!(std::fs::read(d.path().join(FILE_NAME)).unwrap(), before, "untouched");
    }

    #[test]
    fn change_passphrase_keeps_dek() {
        let mut nv = KeyFile::create("P", "first pass", KdfParams::new_fast(), KdfParams::new_fast()).unwrap();
        nv.keyfile.set_passphrase(&nv.dek, "second pass", KdfParams::new_fast()).unwrap();
        assert!(nv.keyfile.unlock("first pass").is_err());
        assert_eq!(nv.keyfile.unlock("second pass").unwrap().0, nv.dek.0);
    }
}
