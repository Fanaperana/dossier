//! Backup and restore: one `.dossier` file to move a vault to another PC.
//!
//! The file is a zip of the vault folder as it is on disk: `vault.json` (the data key wrapped
//! by the passphrase and the recovery key), `index.db` (SQLCipher) and `blobs/` (each file
//! encrypted). Nothing is decrypted to make it, so the backup is as safe as the vault: opening
//! it needs the passphrase or the recovery key. `manifest.json` holds a BLAKE3 hash of every
//! entry, so a damaged backup is refused on restore. Plain hashes do not stop someone who edits
//! the file on purpose (they can fix the hashes), so the manifest also carries a MAC keyed by
//! the vault's data key: the first unlock after a restore checks it and refuses a backup that
//! was changed after it was made (an older `vault.json` slipped in, files mixed from two
//! backups). The MAC needs the data key, so it is checked at unlock, not at restore.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::vault::Vault;

pub const EXTENSION: &str = "dossier";
const MANIFEST: &str = "manifest.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub app_version: String,
    pub vault_id: String,
    pub vault_name: String,
    pub created_at: String,
    pub documents: i64,
    pub pages: i64,
    /// Entry path -> BLAKE3 hex of its bytes.
    pub files: BTreeMap<String, String>,
    /// Keyed BLAKE3 (key from the data key) of this manifest without `mac`. Missing in backups
    /// made by older versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
}

/// Next to a restored vault until its first unlock: the manifest whose MAC that unlock checks.
pub const RESTORED: &str = "restored-manifest.json";

fn manifest_mac(key: &crate::crypto::Key, m: &Manifest) -> Result<String> {
    let bare = Manifest { mac: None, ..m.clone() };
    Ok(blake3::keyed_hash(&key.0, &serde_json::to_vec(&bare)?).to_hex().to_string())
}

/// First unlock after a restore: check the backup's manifest against the data key. A bad MAC
/// refuses the unlock (and keeps refusing); a backup without a MAC (older version) opens with a
/// warning. Once checked, the manifest copy is removed.
pub(crate) fn check_restored(dir: &Path, dek: &crate::crypto::Key) -> Result<Option<String>> {
    let path = dir.join(RESTORED);
    let Ok(bytes) = std::fs::read(&path) else { return Ok(None) };
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|e| Error::Corrupt(format!("{RESTORED}: {e}")))?;
    let warning = match &m.mac {
        Some(mac) if constant_eq(mac.as_bytes(), manifest_mac(&crate::vault::manifest_key(dek), &m)?.as_bytes()) => None,
        Some(_) => {
            return Err(Error::Corrupt(
                "this vault was restored from a backup that was changed after it was made (its file list does not match its key). Do not use it: restore from another copy of the backup.".into(),
            ));
        }
        None => Some("This vault was restored from a backup made by an older Dossier, which has no tamper check. If you did not make that backup yourself, restore from a newer one.".to_string()),
    };
    std::fs::remove_file(&path)?;
    Ok(warning)
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Clone, Debug, Serialize)]
pub struct BackupReport {
    pub path: String,
    pub files: usize,
    pub bytes: u64,
    pub millis: u128,
}

fn zip_err(e: impl std::fmt::Display) -> Error {
    Error::Corrupt(format!("backup file: {e}"))
}

/// Write a backup of an unlocked vault. Writes are paused while the index is copied.
pub fn export(vault: &Vault, out: &Path) -> Result<BackupReport> {
    crate::vault::check_user_path(out)?;
    let start = Instant::now();
    let tmp = out.with_extension("dossier.tmp");
    let file = std::fs::File::create(&tmp)?;
    let mut z = zip::ZipWriter::new(file);
    // Encrypted data does not compress: store it as it is.
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
    let mut files = BTreeMap::new();
    let mut add = |z: &mut zip::ZipWriter<std::fs::File>, name: &str, bytes: &[u8]| -> Result<()> {
        z.start_file(name, opts).map_err(zip_err)?;
        z.write_all(bytes)?;
        files.insert(name.to_string(), blake3::hash(bytes).to_hex().to_string());
        Ok(())
    };
    let dir = vault.dir().to_path_buf();
    let (documents, pages) = {
        // Hold the index lock: no change can land between the checkpoint and the copy.
        let conn = vault.conn()?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        let docs: i64 = conn.query_row("SELECT count(*) FROM documents", [], |r| r.get(0))?;
        let pages: i64 = conn.query_row("SELECT count(*) FROM pages", [], |r| r.get(0))?;
        add(&mut z, crate::keyfile::FILE_NAME, &std::fs::read(dir.join(crate::keyfile::FILE_NAME))?)?;
        add(&mut z, crate::db::FILE_NAME, &std::fs::read(dir.join(crate::db::FILE_NAME))?)?;
        (docs, pages)
    };
    // Blobs never change once written (their name is their content), so no lock is needed.
    let blobs = dir.join("blobs");
    if blobs.is_dir() {
        for e in walkdir::WalkDir::new(&blobs).sort_by_file_name().into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
            if e.path().extension().is_some_and(|x| x == "tmp") {
                continue;
            }
            let rel = e.path().strip_prefix(&dir).map_err(|_| Error::Corrupt("blob path".into()))?;
            let name = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            add(&mut z, &name, &std::fs::read(e.path())?)?;
        }
    }
    let mut manifest = Manifest {
        format: 1,
        app_version: env!("CARGO_PKG_VERSION").into(),
        vault_id: vault.id(),
        vault_name: vault.name(),
        created_at: crate::now(),
        documents,
        pages,
        files: files.clone(),
        mac: None,
    };
    manifest.mac = Some(manifest_mac(&vault.manifest_key(), &manifest)?);
    z.start_file(MANIFEST, opts).map_err(zip_err)?;
    z.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    z.finish().map_err(zip_err)?;
    std::fs::rename(&tmp, out)?;
    let bytes = std::fs::metadata(out)?.len();
    let conn = vault.conn()?;
    crate::db::set_setting(&conn, "last_backup", &manifest.created_at)?;
    crate::change::audit(&conn, &crate::change::Actor::User, "backup.export", Some(&out.display().to_string()), Some(&format!("{} files", files.len())))?;
    Ok(BackupReport { path: out.display().to_string(), files: files.len(), bytes, millis: start.elapsed().as_millis() })
}

/// Does the file start like a backup this app wrote? Every backup begins with a zip entry
/// named `vault.json` (see `export`), so a cut-off copy still has that first header.
fn starts_like_backup(path: &Path) -> bool {
    let mut head = [0u8; 30 + 10];
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    if f.read_exact(&mut head).is_err() {
        return false;
    }
    let name_len = u16::from_le_bytes([head[26], head[27]]) as usize;
    head.starts_with(b"PK\x03\x04") && name_len == crate::keyfile::FILE_NAME.len() && &head[30..] == crate::keyfile::FILE_NAME.as_bytes()
}

/// The error for a file that cannot be read as a backup: "damaged" when it starts like one
/// (a copy that did not finish, a cut download), else "not a backup".
fn unreadable(path: &Path) -> Error {
    if starts_like_backup(path) {
        Error::Corrupt("this Dossier backup file is incomplete or damaged (it may not have finished copying). Use another copy of the backup.".into())
    } else {
        Error::Invalid("this is not a Dossier backup file".into())
    }
}

fn open(path: &Path) -> Result<zip::ZipArchive<std::fs::File>> {
    let f = std::fs::File::open(path).map_err(|_| Error::NotFound(format!("{}", path.display())))?;
    zip::ZipArchive::new(f).map_err(|_| unreadable(path))
}

/// What a backup holds, without the passphrase (names and counts only, no document data).
pub fn inspect(path: &Path) -> Result<Manifest> {
    let mut z = open(path)?;
    let mut s = String::new();
    z.by_name(MANIFEST).map_err(|_| unreadable(path))?.take(MAX_MANIFEST + 1).read_to_string(&mut s).map_err(|_| unreadable(path))?;
    if s.len() as u64 > MAX_MANIFEST {
        return Err(Error::Corrupt("backup manifest is too large".into()));
    }
    let m: Manifest = serde_json::from_str(&s).map_err(|e| Error::Corrupt(format!("backup manifest: {e}")))?;
    if m.format != 1 {
        return Err(Error::Invalid(format!("backup format {} is newer than this app", m.format)));
    }
    Ok(m)
}

/// A manifest line is about 130 bytes, so 16 MB holds over 100,000 files (1 MB would cap a
/// vault at about 8,000 blobs). Read limits stop a deflate bomb before it fills memory.
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
/// No vault file is larger than this; the zip reader also stops at an entry's declared size.
const MAX_ENTRY: u64 = 2 * 1024 * 1024 * 1024;

/// Read at most `limit` bytes; more than that is an error, never an allocation.
fn read_limited(r: impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    r.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "entry is too large"));
    }
    Ok(bytes)
}

/// Only the vault's own files may come out of a backup (no `..`, no other paths).
fn allowed(name: &str) -> bool {
    dossier_pure::backup::entry_allowed(name)
}

/// Restore into an empty (or new) folder and check every file against the manifest.
/// The vault stays locked: open it with its passphrase or recovery key afterwards.
/// Where a restore writes before the final rename: a sibling of the target folder.
pub fn staging_dir(dest: &Path) -> PathBuf {
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "vault".into());
    dest.with_file_name(format!("{name}.restoring"))
}

/// Restore into an empty (or new) folder and check every file against the manifest.
///
/// All or nothing, even if the power is cut: files are written to a staging folder next to
/// the target and moved into place with one rename at the end. A stale staging folder from
/// an earlier crash is removed first. (Model-checked: `formal/models/src/backup.rs`.)
/// The vault stays locked: open it with its passphrase or recovery key afterwards.
pub fn restore(path: &Path, dest: &Path) -> Result<Manifest> {
    let manifest = inspect(path)?;
    if dest.join(crate::keyfile::FILE_NAME).exists() {
        return Err(Error::Invalid(format!("a vault already exists in {}", dest.display())));
    }
    if dest.is_dir() && std::fs::read_dir(dest)?.next().is_some() {
        return Err(Error::Invalid(format!("{} is not empty; choose an empty folder", dest.display())));
    }
    let stage = staging_dir(dest);
    if stage.exists() {
        std::fs::remove_dir_all(&stage)?;
    }
    std::fs::create_dir_all(&stage)?;
    let result = (|| -> Result<()> {
        let mut z = open(path)?;
        for (name, want) in &manifest.files {
            if !allowed(name) {
                return Err(Error::Corrupt(format!("unexpected file {name} in the backup")));
            }
            let entry = z.by_name(name).map_err(|_| Error::Corrupt(format!("{name} is missing from the backup")))?;
            let limit = entry.size().min(MAX_ENTRY);
            let bytes = read_limited(entry, limit).map_err(|_| Error::Corrupt(format!("{name} is damaged in the backup")))?;
            if &blake3::hash(&bytes).to_hex().to_string() != want {
                return Err(Error::Corrupt(format!("{name} is damaged in the backup")));
            }
            let target: PathBuf = name.split('/').fold(stage.clone(), |p, part| p.join(part));
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(target, bytes)?;
        }
        // For the first unlock, which checks the manifest's MAC with the data key.
        std::fs::write(stage.join(RESTORED), serde_json::to_vec(&manifest)?)?;
        // An empty target folder the user chose is replaced by the staged one.
        if dest.is_dir() {
            std::fs::remove_dir(dest)?;
        }
        std::fs::rename(&stage, dest)?;
        Ok(())
    })();
    if let Err(e) = result {
        // Only the staging folder is ours to remove; the target was never touched.
        let _ = std::fs::remove_dir_all(&stage);
        return Err(e);
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};

    #[test]
    fn export_restore_unlock_and_reject_tampering() {
        let (_d, v) = crate::vault::test_vault();
        let id = crate::docs::insert_for_test(&v, "Passport of JANESECRET", "passport");
        apply(&v, &Actor::User, Change::SavePage { page: crate::pages::PageInput { title: "Trip".into(), body: format!("[[file:{id}|pass]]"), ..Default::default() } }).unwrap();
        let out = tempfile::tempdir().unwrap();
        let file = out.path().join("Test.dossier");
        let r = export(&v, &file).unwrap();
        assert!(r.files >= 3);
        // The backup holds no readable document text.
        assert!(!std::fs::read(&file).unwrap().windows(10).any(|w| w == b"JANESECRET"));
        let m = inspect(&file).unwrap();
        assert_eq!((m.documents, m.pages, m.vault_name.as_str()), (1, 1, "Test"));

        // Restore on the "new PC" and unlock with the same passphrase.
        let dest = out.path().join("restored");
        restore(&file, &dest).unwrap();
        let v2 = Vault::unlock(&dest, "test passphrase").unwrap();
        assert_eq!(crate::docs::get(&v2, &id).unwrap().text, "Passport of JANESECRET");
        assert_eq!(crate::pages::list(&v2, None).unwrap().len(), 1);
        assert!(Vault::unlock(&dest, "wrong passphrase").is_err());
        assert!(restore(&file, &dest).is_err(), "never restores over a vault");

        // Flip one byte of a blob: restore refuses and leaves nothing behind.
        let mut bytes = std::fs::read(&file).unwrap();
        let blob = m.files.keys().find(|k| k.starts_with("blobs/")).unwrap().clone();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
        let start = z.by_name(&blob).unwrap().data_start().unwrap() as usize;
        bytes[start + 40] ^= 0xFF;
        let bad = out.path().join("bad.dossier");
        std::fs::write(&bad, bytes).unwrap();
        let dest2 = out.path().join("restored2");
        assert!(matches!(restore(&bad, &dest2), Err(Error::Corrupt(_))));
        assert!(!dest2.exists() && !staging_dir(&dest2).exists());
    }

    /// Rewrite a backup with `vault.json` replaced and the manifest's plain hash updated to
    /// match: what someone without the data key can do to a backup file.
    fn swap_keyfile(file: &Path, keyfile: &[u8], out: &Path) {
        let mut src = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
        let mut m: serde_json::Value = serde_json::from_reader(src.by_name(MANIFEST).unwrap()).unwrap();
        m["files"][crate::keyfile::FILE_NAME] = serde_json::json!(blake3::hash(keyfile).to_hex().to_string());
        let mut z = zip::ZipWriter::new(std::fs::File::create(out).unwrap());
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for i in 0..src.len() {
            let mut e = src.by_index(i).unwrap();
            let name = e.name().unwrap().to_string();
            let mut bytes = Vec::new();
            e.read_to_end(&mut bytes).unwrap();
            z.start_file(&name, opts).unwrap();
            match name.as_str() {
                MANIFEST => z.write_all(&serde_json::to_vec(&m).unwrap()).unwrap(),
                crate::keyfile::FILE_NAME => z.write_all(keyfile).unwrap(),
                _ => z.write_all(&bytes).unwrap(),
            }
        }
        z.finish().unwrap();
    }

    /// A backup whose `vault.json` was swapped for an older one (with an old, leaked passphrase)
    /// still passes the plain hashes; the keyed manifest check refuses it at the first unlock.
    #[test]
    fn a_backup_with_a_swapped_key_file_is_refused_at_unlock() {
        let (d, v) = crate::vault::test_vault();
        let old_keyfile = std::fs::read(d.path().join(crate::keyfile::FILE_NAME)).unwrap();
        v.change_passphrase("test passphrase", "the new passphrase").unwrap();
        crate::docs::insert_for_test(&v, "Tax return of Jane Fakeperson", "tax");
        let out = tempfile::tempdir().unwrap();
        let file = out.path().join("b.dossier");
        export(&v, &file).unwrap();
        let bad = out.path().join("swapped.dossier");
        swap_keyfile(&file, &old_keyfile, &bad);
        let dest = out.path().join("restored");
        restore(&bad, &dest).expect("the plain hashes match");
        let err = Vault::unlock(&dest, "test passphrase").err().expect("the old passphrase must not open the swapped backup");
        assert!(matches!(err, Error::Corrupt(ref m) if m.contains("changed after it was made")), "{err}");
        // The untouched backup restores and opens, once and for good.
        let good = out.path().join("good");
        restore(&file, &good).unwrap();
        assert!(Vault::unlock(&good, "the new passphrase").unwrap().info().unwrap().warnings.is_empty());
        assert!(Vault::unlock(&good, "the new passphrase").is_ok());
    }

    #[test]
    fn staged_restore_survives_a_crash_and_keeps_a_chosen_folder_on_error() {
        let (_d, v) = crate::vault::test_vault();
        crate::docs::insert_for_test(&v, "Some document", "other");
        let out = tempfile::tempdir().unwrap();
        let file = out.path().join("b.dossier");
        export(&v, &file).unwrap();
        let dest = out.path().join("vault");
        // A crash in an earlier attempt left a half staging folder: it does not block a retry.
        std::fs::create_dir_all(staging_dir(&dest).join("blobs")).unwrap();
        std::fs::write(staging_dir(&dest).join("index.db"), b"half").unwrap();
        restore(&file, &dest).unwrap();
        assert!(!staging_dir(&dest).exists());
        assert!(Vault::unlock(&dest, "test passphrase").is_ok());
        // An empty folder the user chose stays when the backup is not a backup.
        let chosen = out.path().join("chosen");
        std::fs::create_dir(&chosen).unwrap();
        let junk = out.path().join("junk.dossier");
        std::fs::write(&junk, b"not a zip").unwrap();
        assert!(restore(&junk, &chosen).is_err());
        assert!(chosen.is_dir() && !staging_dir(&chosen).exists());
    }

    #[test]
    fn a_cut_off_backup_is_reported_as_damaged_not_foreign() {
        let (_d, v) = crate::vault::test_vault();
        crate::docs::insert_for_test(&v, "Some document", "other");
        let out = tempfile::tempdir().unwrap();
        let file = out.path().join("b.dossier");
        export(&v, &file).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        for keep in [bytes.len() / 2, bytes.len() - 30, 200] {
            let cut = out.path().join(format!("cut-{keep}.dossier"));
            std::fs::write(&cut, &bytes[..keep]).unwrap();
            let e = inspect(&cut).unwrap_err();
            assert!(matches!(e, Error::Corrupt(_)) && e.to_string().contains("incomplete or damaged"), "{keep}: {e}");
            let dest = out.path().join(format!("r-{keep}"));
            assert!(matches!(restore(&cut, &dest), Err(Error::Corrupt(_))));
            assert!(!dest.exists());
        }
        // Other zips and other files are still "not a Dossier backup file".
        let other = out.path().join("export.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&other).unwrap());
        z.start_file("readme.txt", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"hello").unwrap();
        z.finish().unwrap();
        for f in [other, out.path().join("junk.dossier")] {
            if !f.exists() {
                std::fs::write(&f, b"not a zip at all, just text").unwrap();
            }
            let e = inspect(&f).unwrap_err();
            assert!(e.to_string().contains("not a Dossier backup file"), "{e}");
        }
    }

    #[test]
    fn only_vault_paths_are_allowed() {
        assert!(allowed("vault.json") && allowed("index.db") && allowed("blobs/ab/ab12"));
        assert!(!allowed("../evil") && !allowed("blobs/../x") && !allowed("blobs/ab/../../x") && !allowed("other.exe"));
    }

    #[test]
    fn a_deflate_bomb_is_refused_without_reading_it_all() {
        // A valid manifest padded to 24 MB with spaces: about 24 KB once deflated.
        let dir = tempfile::tempdir().unwrap();
        let bomb = dir.path().join("bomb.dossier");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&bomb).unwrap());
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        z.start_file(MANIFEST, opts).unwrap();
        let json = r#"{"format":1,"app_version":"0","vault_id":"x","vault_name":"x","created_at":"x","documents":0,"pages":0,"files":{}}"#;
        z.write_all(json.as_bytes()).unwrap();
        let pad = vec![b' '; 1024 * 1024];
        for _ in 0..24 {
            z.write_all(&pad).unwrap();
        }
        z.finish().unwrap();
        assert!(std::fs::metadata(&bomb).unwrap().len() < 1024 * 1024);
        assert!(matches!(inspect(&bomb), Err(Error::Corrupt(ref m)) if m.contains("too large")));
        assert!(restore(&bomb, &dir.path().join("out")).is_err());

        // Entries: never more than the limit, and an error instead of a cut-off copy.
        assert_eq!(read_limited(&[1u8; 10][..], 10).unwrap().len(), 10);
        assert!(read_limited(std::io::repeat(0), 1024).is_err(), "an endless entry stops at the limit");
    }
}
