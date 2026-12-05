//! "Vault in use" marker for a vault folder in a synced folder (OneDrive, Dropbox).
//!
//! Dossier does not sync; two PCs that open the same synced vault at once can corrupt the
//! SQLCipher index when the sync tool copies one PC's half-written file over the other's. While
//! a vault is unlocked, `in-use.json` in its folder holds a hash of this machine's name, the
//! process id and a heartbeat time renewed every minute; locking removes it. Unlocking refuses
//! while a fresh lease (heartbeat under 3 minutes old) from another machine exists, unless the
//! user chooses "Open anyway". Stale leases (a crash, a PC that went to sleep) are ignored.
//! The file holds nothing sensitive: no names, paths or document data.
//!
//! Sync tools also make conflict copies of the index ("index (1).db",
//! "index-DESKTOP-AB12.db"); [`conflict_copies`] finds them so the app can warn.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const FILE_NAME: &str = "in-use.json";
/// A lease younger than this is held by a running app.
pub const FRESH_SECS: u64 = 180;
/// How often a held lease is renewed.
pub const HEARTBEAT: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    /// blake3 of the machine name, so the file does not show which PC it is.
    pub machine: String,
    pub pid: u32,
    /// Unix seconds of the last heartbeat.
    pub heartbeat: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// No lease, or a stale one.
    Free,
    /// A lease from this machine (this app before a crash, or the current session).
    Own,
    /// A fresh lease from another machine, last renewed `age` seconds ago.
    Busy { age: u64 },
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// This machine's name, hashed with a fixed context.
pub fn machine_id() -> String {
    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .or_else(|_| std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()))
        .unwrap_or_default();
    let h = blake3::derive_key("dossier 2026 vault lease machine", name.to_lowercase().as_bytes());
    hex::encode(&h[..12])
}

fn read(dir: &Path) -> Option<Lease> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE_NAME)).ok()?).ok()
}

/// What the lease in `dir` says, for `machine` at time `at` (unix seconds).
pub fn status_at(dir: &Path, machine: &str, at: u64) -> Status {
    match read(dir) {
        None => Status::Free,
        Some(l) if l.machine == machine => Status::Own,
        // A heartbeat in the future (clocks differ between PCs) counts as fresh.
        Some(l) if at.saturating_sub(l.heartbeat) < FRESH_SECS => Status::Busy { age: at.saturating_sub(l.heartbeat) },
        Some(_) => Status::Free,
    }
}

pub fn status(dir: &Path) -> Status {
    status_at(dir, &machine_id(), now())
}

/// The message shown when another PC holds the vault.
pub fn busy_message(age: u64) -> String {
    let seen = match age / 60 {
        0 => "less than a minute ago".to_string(),
        1 => "1 min ago".to_string(),
        m => format!("{m} min ago"),
    };
    format!("This vault is open on another PC (last seen {seen}). Lock it there first, or choose Open anyway.")
}

/// Refuse when another PC holds a fresh lease, unless `force`.
pub fn check(dir: &Path, force: bool) -> Result<()> {
    match status(dir) {
        Status::Busy { age } if !force => Err(Error::InUse(busy_message(age))),
        _ => Ok(()),
    }
}

/// Write the lease atomically (temporary file, then rename), so a sync tool never copies half a file.
fn write(dir: &Path, lease: &Lease) -> Result<()> {
    let tmp = dir.join(format!("{FILE_NAME}.{}.tmp", uuid::Uuid::new_v4().simple()));
    std::fs::write(&tmp, serde_json::to_vec(lease)?)?;
    std::fs::rename(&tmp, dir.join(FILE_NAME))?;
    Ok(())
}

/// A held lease: renewed every minute by a background thread, removed on drop (lock).
pub struct Guard {
    dir: PathBuf,
    lease: Lease,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Guard {
    /// Take the lease for this process and start the heartbeat.
    pub fn acquire(dir: &Path) -> Result<Guard> {
        Self::acquire_with(dir, machine_id(), HEARTBEAT)
    }

    fn acquire_with(dir: &Path, machine: String, every: Duration) -> Result<Guard> {
        let lease = Lease { machine, pid: std::process::id(), heartbeat: now() };
        write(dir, &lease)?;
        let (tx, rx) = mpsc::channel::<()>();
        let (d, mut l) = (dir.to_path_buf(), lease.clone());
        let thread = std::thread::spawn(move || {
            // Stops when the guard drops (the sender closes) or sends.
            while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(every) {
                // Another PC that chose "Open anyway" took over: do not write over its lease.
                if read(&d).is_some_and(|cur| cur.machine != l.machine || cur.pid != l.pid) {
                    continue;
                }
                l.heartbeat = now();
                let _ = write(&d, &l);
            }
        });
        Ok(Guard { dir: dir.to_path_buf(), lease, stop: Some(tx), thread: Some(thread) })
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        // Remove only our own lease, never one another PC wrote after "Open anyway".
        if read(&self.dir).is_some_and(|cur| cur.machine == self.lease.machine && cur.pid == self.lease.pid) {
            let _ = std::fs::remove_file(self.dir.join(FILE_NAME));
        }
    }
}

/// Conflict copies of the index that sync tools leave next to it, such as "index (1).db",
/// "index-DESKTOP-AB12.db" or "index (Jane's conflicted copy 2030-01-02).db".
pub fn conflict_copies(dir: &Path) -> Vec<String> {
    let (stem, ext) = crate::db::FILE_NAME.rsplit_once('.').unwrap_or((crate::db::FILE_NAME, ""));
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| {
            let Some(base) = n.strip_suffix(&format!(".{ext}")) else { return false };
            base.get(..stem.len()).is_some_and(|p| p.eq_ignore_ascii_case(stem)) && matches!(base.as_bytes().get(stem.len()), Some(b' ' | b'-' | b'_' | b'(' | b'.'))
        })
        .collect();
    out.sort();
    out
}

/// A warning for the vault card when conflict copies exist.
pub fn conflict_warning(dir: &Path) -> Option<String> {
    let c = conflict_copies(dir);
    (!c.is_empty()).then(|| {
        format!(
            "Your sync app made conflict copies of the index ({}). The vault was open on two PCs at once. Dossier uses {}; keep the copies until you have checked that nothing is missing, then delete them.",
            c.join(", "),
            crate::db::FILE_NAME
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(dir: &Path, machine: &str, heartbeat: u64) {
        write(dir, &Lease { machine: machine.into(), pid: 4242, heartbeat }).unwrap();
    }

    #[test]
    fn fresh_stale_and_own_leases() {
        let d = tempfile::tempdir().unwrap();
        let at = 1_900_000_000;
        assert_eq!(status_at(d.path(), "me", at), Status::Free);
        put(d.path(), "other", at - 120);
        assert_eq!(status_at(d.path(), "me", at), Status::Busy { age: 120 });
        put(d.path(), "other", at - FRESH_SECS);
        assert_eq!(status_at(d.path(), "me", at), Status::Free, "a lease 3 minutes old is stale");
        put(d.path(), "other", at + 30);
        assert_eq!(status_at(d.path(), "me", at), Status::Busy { age: 0 }, "a clock ahead still counts as fresh");
        put(d.path(), "me", at - 10);
        assert_eq!(status_at(d.path(), "me", at), Status::Own);
        std::fs::write(d.path().join(FILE_NAME), b"garbage").unwrap();
        assert_eq!(status_at(d.path(), "me", at), Status::Free);
    }

    #[test]
    fn check_refuses_another_pc_unless_forced() {
        let d = tempfile::tempdir().unwrap();
        put(d.path(), "another machine", now() - 125);
        let err = check(d.path(), false).unwrap_err().to_string();
        assert_eq!(err, "This vault is open on another PC (last seen 2 min ago). Lock it there first, or choose Open anyway.");
        assert!(check(d.path(), true).is_ok());
        put(d.path(), &machine_id(), now());
        assert!(check(d.path(), false).is_ok(), "own lease");
        put(d.path(), "another machine", now() - 600);
        assert!(check(d.path(), false).is_ok(), "stale lease");
    }

    #[test]
    fn guard_heartbeats_and_removes_on_drop() {
        let d = tempfile::tempdir().unwrap();
        let g = Guard::acquire_with(d.path(), "me".into(), Duration::from_millis(20)).unwrap();
        let first = read(d.path()).unwrap();
        assert_eq!((first.machine.as_str(), first.pid), ("me", std::process::id()));
        // Backdate the file; the heartbeat must renew it.
        write(d.path(), &Lease { machine: "me".into(), pid: std::process::id(), heartbeat: 5 }).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(read(d.path()).unwrap().heartbeat > 5, "heartbeat renewed");
        drop(g);
        assert!(!d.path().join(FILE_NAME).exists(), "removed on lock");
    }

    #[test]
    fn guard_leaves_a_lease_another_pc_took_over() {
        let d = tempfile::tempdir().unwrap();
        let g = Guard::acquire_with(d.path(), "me".into(), Duration::from_millis(20)).unwrap();
        put(d.path(), "other", 7);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(read(d.path()).unwrap().heartbeat, 7, "no heartbeat over another PC's lease");
        drop(g);
        assert_eq!(read(d.path()).unwrap().machine, "other");
    }

    #[test]
    fn finds_sync_conflict_copies() {
        let d = tempfile::tempdir().unwrap();
        for n in ["index.db", "index.db-wal", "index.db-shm", "index (1).db", "index-DESKTOP-AB12.db", "index (Jane Fakeperson's conflicted copy 2030-01-02).db", "indexes.db", "notes.db", "in-use.json"] {
            std::fs::write(d.path().join(n), b"x").unwrap();
        }
        assert_eq!(conflict_copies(d.path()), vec!["index (1).db", "index (Jane Fakeperson's conflicted copy 2030-01-02).db", "index-DESKTOP-AB12.db"]);
        assert!(conflict_warning(d.path()).unwrap().contains("index (1).db"));
        std::fs::remove_file(d.path().join("index (1).db")).unwrap();
        std::fs::remove_file(d.path().join("index-DESKTOP-AB12.db")).unwrap();
        std::fs::remove_file(d.path().join("index (Jane Fakeperson's conflicted copy 2030-01-02).db")).unwrap();
        assert_eq!(conflict_warning(d.path()), None);
    }
}
