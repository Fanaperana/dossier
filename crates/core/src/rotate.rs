//! Replace a vault's data key (DEK).
//!
//! Changing the passphrase only re-wraps the same DEK, so an old copy of `vault.json` (a backup,
//! a sync tool's history) plus an old, leaked passphrase still opens the current files. Rotation
//! makes a new DEK, re-encrypts every blob under it (new names: the name is keyed by the DEK),
//! copies the index into a new SQLCipher file under the new key, and wraps the new DEK with the
//! new passphrase and a new recovery key. After it, old key files and old secrets open nothing
//! that exists in the vault folder any more (older backups keep their own old copy).
//!
//! Crash-safe: everything new is written under new names first and checked, then `vault.json`
//! is replaced in one atomic rename (the commit point), then the old files are removed. A
//! journal (`rotation.json`, plus `rotation-new.txt` listing each new blob before it is written)
//! lets the next unlock finish an interrupted rotation (committed) or undo it (not committed).
//! Either way the vault opens with exactly the old or exactly the new state.
//!
//! Delegation tokens are revoked: their hashes are keyed by the old DEK.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::blobs::BlobStore;
use crate::crypto::{KdfParams, Key};
use crate::error::{Error, Result};
use crate::keyfile::KeyFile;

pub const JOURNAL: &str = "rotation.json";
/// One new blob name per line, written before that blob, so an undo can remove them all.
const NEW_BLOBS: &str = "rotation-new.txt";
/// The index under the new key until the commit renames it to `index.db`.
const NEXT_INDEX: &str = "rotating.db";

#[derive(Serialize, Deserialize)]
struct Journal {
    /// BLAKE3 of the new `vault.json`: when the file on disk has this hash, the rotation committed.
    keyfile_hash: String,
    /// Blobs of the old key, removed once the rotation committed.
    old_blobs: Vec<String>,
}

/// Where a test may stop a rotation, as a crash would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Journal,
    Blobs,
    Index,
    Commit,
}

/// Rotate the data key of a locked vault. `secret` is the current passphrase or the recovery
/// key. Returns the new recovery key: show it once; the old one stops working.
pub fn rotate(dir: &Path, secret: &str, new_passphrase: &str) -> Result<String> {
    rotate_with(dir, secret, new_passphrase, KdfParams::new_default(), KdfParams::new_default(), &mut |_| Ok(()))
}

pub(crate) fn rotate_with(dir: &Path, secret: &str, new_passphrase: &str, kdf: KdfParams, rkdf: KdfParams, stop: &mut dyn FnMut(Step) -> Result<()>) -> Result<String> {
    recover(dir)?;
    crate::lease::check(dir, false)?;
    let _lease = crate::lease::Guard::acquire(dir).ok();
    let r = run(dir, secret, new_passphrase, kdf, rkdf, stop);
    if r.is_err() {
        // Undo (not committed) or finish (committed); the error is what the user sees.
        let _ = recover(dir);
    }
    r
}

/// Unwrap the DEK with the passphrase, or else with the recovery key.
pub fn unwrap_either(kf: &KeyFile, secret: &str) -> Result<Key> {
    kf.unlock(secret).or_else(|_| kf.unlock_with_recovery(secret))
}

fn run(dir: &Path, secret: &str, new_passphrase: &str, kdf: KdfParams, rkdf: KdfParams, stop: &mut dyn FnMut(Step) -> Result<()>) -> Result<String> {
    let kf = KeyFile::load(dir)?;
    let old_dek = unwrap_either(&kf, secret)?;
    let old = crate::db::open(dir, &old_dek.derive(crate::vault::DB_KEY_CONTEXT))?;
    old.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    let old_names = referenced(&old, "main")?;
    let documents: i64 = old.query_row("SELECT count(*) FROM documents", [], |r| r.get(0))?;

    let new_dek = Key::random();
    let (new_kf, recovery_key) = kf.rewrap(&new_dek, new_passphrase, kdf, rkdf)?;
    let kf_bytes = serde_json::to_vec_pretty(&new_kf)?;
    remove_next_index(dir);
    write_atomic(dir, JOURNAL, &serde_json::to_vec(&Journal { keyfile_hash: blake3::hash(&kf_bytes).to_hex().to_string(), old_blobs: old_names.iter().cloned().collect() })?)?;
    stop(Step::Journal)?;

    // 1. Every blob again under the new key.
    let (old_store, new_store) = (BlobStore::new(dir, &old_dek), BlobStore::new(dir, &new_dek));
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(NEW_BLOBS))?;
    let mut map = BTreeMap::new();
    for name in &old_names {
        // A row that points at a missing file stays as it was (it was broken before).
        let Ok(data) = old_store.get(name) else { continue };
        let new = new_store.name_for(&data);
        writeln!(log, "{new}")?;
        log.flush()?;
        new_store.put(&data)?;
        map.insert(name.clone(), new);
    }
    drop(log);
    stop(Step::Blobs)?;

    // 2. The index under the new key, pointing at the new blob names.
    let next = dir.join(NEXT_INDEX);
    let db_key = new_dek.derive(crate::vault::DB_KEY_CONTEXT);
    let key = sql_key(&db_key, false);
    old.execute("ATTACH DATABASE ?1 AS rotating KEY ?2", params![next.to_string_lossy(), &*key])?;
    old.query_row("SELECT sqlcipher_export('rotating')", [], |_| Ok(()))?;
    // The export copies tables, not the schema version the migrations read.
    let version: i64 = old.query_row("PRAGMA main.user_version", [], |r| r.get(0))?;
    old.execute_batch(&format!("PRAGMA rotating.user_version = {version};"))?;
    old.execute_batch("CREATE TEMP TABLE blob_map(old TEXT PRIMARY KEY, new TEXT NOT NULL);")?;
    for (o, n) in &map {
        old.execute("INSERT INTO temp.blob_map(old, new) VALUES (?1, ?2)", [o, n])?;
    }
    for (table, col) in BLOB_COLUMNS {
        old.execute(&format!("UPDATE rotating.{table} SET {col} = (SELECT new FROM temp.blob_map WHERE old = {col}) WHERE {col} IN (SELECT old FROM temp.blob_map)"), [])?;
    }
    let revoked = old.execute("UPDATE rotating.tokens SET revoked = 1 WHERE revoked = 0", [])?;
    old.execute_batch("DETACH DATABASE rotating;")?;
    drop(old);
    stop(Step::Index)?;

    // 3. Check the new state before switching to it.
    let conn = Connection::open(&next)?;
    conn.execute_batch(&sql_key(&db_key, true))?;
    let docs: i64 = conn.query_row("SELECT count(*) FROM documents", [], |r| r.get(0)).map_err(|_| Error::Corrupt("the re-keyed index does not open".into()))?;
    if docs != documents {
        return Err(Error::Corrupt("the re-keyed index lost documents".into()));
    }
    let dangling: BTreeSet<&String> = old_names.iter().filter(|n| !map.contains_key(*n)).collect();
    for name in referenced(&conn, "main")? {
        if !dangling.contains(&name) {
            new_store.get(&name).map_err(|_| Error::Corrupt(format!("blob {name} did not re-encrypt")))?;
        }
    }
    crate::change::audit(&conn, &crate::change::Actor::User, "key.rotate", None, Some(&format!("{} files re-encrypted, {revoked} access tokens revoked", map.len())))?;
    drop(conn);

    // 4. Commit: one atomic rename of vault.json.
    write_atomic(dir, crate::keyfile::FILE_NAME, &kf_bytes)?;
    stop(Step::Commit)?;
    finish(dir)?;
    Ok(recovery_key)
}

/// Every column that holds a blob name.
const BLOB_COLUMNS: [(&str, &str); 6] = [("documents", "blob"), ("documents", "thumb"), ("documents", "view"), ("doc_versions", "blob"), ("doc_versions", "thumb"), ("candidates", "thumb")];

fn referenced(conn: &Connection, schema: &str) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for (table, col) in BLOB_COLUMNS {
        let mut st = conn.prepare(&format!("SELECT DISTINCT {col} FROM {schema}.{table} WHERE {col} IS NOT NULL"))?;
        for n in st.query_map([], |r| r.get::<_, String>(0))? {
            out.insert(n?);
        }
    }
    Ok(out)
}

/// `x'<hex>'`, the raw-key form SQLCipher takes, or `PRAGMA key = "x'<hex>'";` when
/// `pragma`. Built in one buffer of exact size (no reallocation copies) and wiped when dropped.
fn sql_key(key: &Key, pragma: bool) -> Zeroizing<String> {
    let (head, tail) = if pragma { ("PRAGMA key = \"x'", "'\";") } else { ("x'", "'") };
    let hex_key = Zeroizing::new(hex::encode(key.0));
    let mut s = Zeroizing::new(String::with_capacity(head.len() + hex_key.len() + tail.len()));
    s.push_str(head);
    s.push_str(&hex_key);
    s.push_str(tail);
    s
}

fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let tmp = dir.join(format!("{name}.tmp"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, dir.join(name))?;
    Ok(())
}

fn blob_path(dir: &Path, name: &str) -> Option<PathBuf> {
    (name.len() >= 4 && name.bytes().all(|b| b.is_ascii_hexdigit())).then(|| dir.join("blobs").join(&name[..2]).join(name))
}

fn remove_next_index(dir: &Path) {
    for ext in ["", "-journal", "-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.join(format!("{NEXT_INDEX}{ext}")));
    }
}

/// After the commit: the new index takes the old one's place, then the old blobs go.
/// Idempotent, so an interrupted finish is simply run again.
fn finish(dir: &Path) -> Result<()> {
    let journal: Journal = serde_json::from_slice(&std::fs::read(dir.join(JOURNAL))?)?;
    let next = dir.join(NEXT_INDEX);
    if next.exists() {
        // The old index's write-ahead log must not be applied to the new file.
        let db = crate::db::FILE_NAME;
        for ext in ["-wal", "-shm"] {
            let p = dir.join(format!("{db}{ext}"));
            if p.exists() {
                std::fs::remove_file(p)?;
            }
        }
        std::fs::rename(&next, dir.join(db))?;
    }
    for name in &journal.old_blobs {
        if let Some(p) = blob_path(dir, name)
            && p.exists()
        {
            std::fs::remove_file(p)?;
        }
    }
    let _ = std::fs::remove_file(dir.join(NEW_BLOBS));
    std::fs::remove_file(dir.join(JOURNAL))?;
    Ok(())
}

/// Not committed: remove everything the rotation wrote. The old state was never touched.
fn undo(dir: &Path) -> Result<()> {
    remove_next_index(dir);
    if let Ok(list) = std::fs::read_to_string(dir.join(NEW_BLOBS)) {
        for name in list.lines().map(str::trim) {
            if let Some(p) = blob_path(dir, name)
                && p.exists()
            {
                std::fs::remove_file(p)?;
            }
        }
    }
    let _ = std::fs::remove_file(dir.join(NEW_BLOBS));
    std::fs::remove_file(dir.join(JOURNAL))?;
    Ok(())
}

/// Finish or undo a rotation that was interrupted. Called before a vault opens.
pub fn recover(dir: &Path) -> Result<()> {
    let Ok(bytes) = std::fs::read(dir.join(JOURNAL)) else { return Ok(()) };
    let journal: Journal = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt(format!("{JOURNAL} is damaged")))?;
    let current = std::fs::read(dir.join(crate::keyfile::FILE_NAME))?;
    if blake3::hash(&current).to_hex().to_string() == journal.keyfile_hash { finish(dir) } else { undo(dir) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};
    use crate::vault::Vault;

    fn fast(dir: &Path, secret: &str, new: &str, stop: &mut dyn FnMut(Step) -> Result<()>) -> Result<String> {
        rotate_with(dir, secret, new, KdfParams::new_fast(), KdfParams::new_fast(), stop)
    }

    /// A vault with two documents (one with an earlier version) and a token.
    fn sample() -> (tempfile::TempDir, Vec<String>) {
        let (d, v) = crate::vault::test_vault();
        let a = crate::docs::insert_for_test(&v, "Passport of Jane Fakeperson ROTATESECRET", "passport");
        let b = crate::docs::insert_for_test(&v, "Electricity bill of Jane Fakeperson", "utility_bill");
        crate::files::replace_file(&v, &Actor::User, &b, b"Electricity bill of Jane Fakeperson, corrected".to_vec(), "fix").unwrap();
        apply(&v, &Actor::User, Change::CreateToken { name: "agent".into(), scope: Default::default(), expires_at: None }).unwrap();
        drop(v);
        (d, vec![a, b])
    }

    fn blob_files(dir: &Path) -> BTreeSet<String> {
        walkdir::WalkDir::new(dir.join("blobs")).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
    }

    fn readable(v: &Vault, ids: &[String]) {
        for id in ids {
            let (blob, ..) = crate::docs::blob_names(v, id).unwrap();
            v.blobs.get(&blob).expect("document file readable");
        }
        assert_eq!(crate::docs::get(v, &ids[0]).unwrap().text, "Passport of Jane Fakeperson ROTATESECRET");
    }

    #[test]
    fn rotation_locks_out_old_key_files_and_old_secrets() {
        let (d, ids) = sample();
        let old_keyfile = std::fs::read(d.path().join(crate::keyfile::FILE_NAME)).unwrap();
        let old_blobs = blob_files(d.path());
        let rk = fast(d.path(), "test passphrase", "a new passphrase", &mut |_| Ok(())).unwrap();

        let v = Vault::unlock(d.path(), "a new passphrase").unwrap();
        readable(&v, &ids);
        assert!(crate::tokens::list(&v).unwrap().iter().all(|t| t.revoked), "tokens keyed by the old key are revoked");
        assert!(crate::change::audit_log(&v, 5).unwrap().iter().any(|a| a.action == "key.rotate"));
        drop(v);
        assert!(Vault::unlock_with_recovery(d.path(), &rk).is_ok(), "the new recovery key opens it");
        assert!(Vault::unlock(d.path(), "test passphrase").is_err());
        // No old blob is left, and nothing of the rotation stays behind.
        assert!(blob_files(d.path()).is_disjoint(&old_blobs));
        for f in [JOURNAL, NEW_BLOBS, NEXT_INDEX] {
            assert!(!d.path().join(f).exists(), "{f} left behind");
        }
        // An old copy of vault.json with the old passphrase unwraps the old key, which opens nothing.
        std::fs::write(d.path().join(crate::keyfile::FILE_NAME), &old_keyfile).unwrap();
        assert!(Vault::unlock(d.path(), "test passphrase").is_err(), "an old key file must not open current data");
    }

    #[test]
    fn the_recovery_key_can_rotate_and_a_wrong_secret_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (v, rk) = Vault::create_with(dir.path(), "P", "first passphrase", KdfParams::new_fast(), KdfParams::new_fast()).unwrap();
        let id = crate::docs::insert_for_test(&v, "Passport of Jane Fakeperson ROTATESECRET", "passport");
        drop(v);
        let before = std::fs::read(dir.path().join(crate::keyfile::FILE_NAME)).unwrap();
        assert!(matches!(fast(dir.path(), "wrong secret", "x new passphrase", &mut |_| Ok(())), Err(Error::BadKey)));
        assert_eq!(std::fs::read(dir.path().join(crate::keyfile::FILE_NAME)).unwrap(), before);
        let rk2 = fast(dir.path(), &rk, "second passphrase", &mut |_| Ok(())).unwrap();
        assert_ne!(rk, rk2);
        assert!(Vault::unlock_with_recovery(dir.path(), &rk).is_err(), "the old recovery key stops working");
        let v = Vault::unlock(dir.path(), "second passphrase").unwrap();
        assert_eq!(crate::docs::get(&v, &id).unwrap().text, "Passport of Jane Fakeperson ROTATESECRET");
    }

    /// A crash at any step leaves a vault that opens with exactly the old or the new state,
    /// and the next unlock cleans up what the rotation left.
    #[test]
    fn an_interrupted_rotation_opens_old_or_new() {
        for at in [Step::Journal, Step::Blobs, Step::Index, Step::Commit] {
            let (d, ids) = sample();
            let old_blobs = blob_files(d.path());
            // Run until `at`, then stop without any clean-up, as a power cut would.
            let r = run(d.path(), "test passphrase", "a new passphrase", KdfParams::new_fast(), KdfParams::new_fast(), &mut |s| if s == at { Err(Error::Invalid("power cut".into())) } else { Ok(()) });
            assert!(r.is_err());
            let committed = at == Step::Commit;
            let (good, bad) = if committed { ("a new passphrase", "test passphrase") } else { ("test passphrase", "a new passphrase") };
            assert!(Vault::unlock(d.path(), bad).is_err(), "{at:?}");
            let v = Vault::unlock(d.path(), good).unwrap_or_else(|e| panic!("{at:?}: {e}"));
            readable(&v, &ids);
            drop(v);
            for f in [JOURNAL, NEW_BLOBS, NEXT_INDEX] {
                assert!(!d.path().join(f).exists(), "{at:?}: {f} left behind");
            }
            let now = blob_files(d.path());
            if committed {
                assert!(now.is_disjoint(&old_blobs), "{at:?}: old blobs left");
            } else {
                assert_eq!(now, old_blobs, "{at:?}: new blobs left");
            }
        }
    }
}
