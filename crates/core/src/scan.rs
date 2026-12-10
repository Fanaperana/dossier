//! Sweep folders for files that may be documents. The sweep only records paths, sizes and
//! times; reading and understanding happen later in the job queue (`jobs`).

use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use walkdir::{DirEntry, WalkDir};

use crate::error::{Error, Result};
use crate::vault::Vault;

mod places;
pub use places::{suggested_places, Place};

/// Folder names never entered on any OS: system, app data, code, games and caches.
const SKIP_DIRS: &[&str] = &[
    "windows", "program files", "program files (x86)", "programdata", "appdata", "$recycle.bin", "system volume information", "recovery", "msocache",
    "node_modules", "target", "dist", "build", "out", "bin", "obj", "vendor", "venv", "site-packages", "__pycache__", "packages", "bower_components",
    "steamapps", "steam", "steamlibrary", "epic games", "riot games", "xboxgames", "windowsapps", "unity", "android", "sdk", "anaconda3", "miniconda3",
    "library", "cache", "caches", "temp", "tmp", "logs", "thumbnails", "fonts", "icons", "assets", "textures", "sprites",
];

/// Linux folder names never entered: virtual file systems and app sandboxes.
const SKIP_DIRS_LINUX: &[&str] = &["proc", "sys", "dev", "run", "snap", "flatpak", "lost+found"];
/// macOS bundles: folders that Finder shows as one file (apps, frameworks, plug-ins).
const MAC_BUNDLES: &[&str] = &[".app", ".framework", ".bundle", ".plugin", ".kext", ".xpc"];
/// iCloud Drive inside `~/Library`, the one part of Library the sweep enters on a Mac.
const ICLOUD: [&str; 2] = ["mobile documents", "com~apple~clouddocs"];

/// The skip rules differ by operating system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    MacOs,
    Linux,
}

impl Os {
    pub const fn this() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }

    /// Windows and macOS file systems ignore case in names; Linux does not.
    fn ignores_case(self) -> bool {
        self != Os::Linux
    }
}

/// Is one folder name (lowercase) never entered?
fn skip_name(os: Os, n: &str) -> bool {
    (n.starts_with('.') && n.len() > 1)
        || (n.starts_with('$') && !n.ends_with(':'))
        || SKIP_DIRS.contains(&n)
        || (os == Os::Linux && SKIP_DIRS_LINUX.contains(&n))
        || (os == Os::MacOs && MAC_BUNDLES.iter().any(|b| n.ends_with(b) && n.len() > b.len()))
}

/// Is a folder skipped, given its names below the source (lowercase)? On a Mac, `Library` is
/// skipped except the way down to iCloud Drive (`Library/Mobile Documents/com~apple~CloudDocs`).
fn skip_rel(os: Os, names: &[String]) -> bool {
    let mut i = 0;
    while i < names.len() {
        if os == Os::MacOs && names[i] == "library" {
            let rest = &names[i + 1..];
            let along = rest.iter().zip(ICLOUD).take_while(|(n, want)| n.as_str() == *want).count();
            if along < rest.len().min(ICLOUD.len()) {
                return true;
            }
            i += 1 + along;
            continue;
        }
        if skip_name(os, &names[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// System folders at the top of the disk, never swept even when the whole disk is a source.
fn is_system_root(os: Os, path: &Path) -> bool {
    let roots: &[&str] = match os {
        Os::Linux => &["/proc", "/sys", "/dev", "/run", "/boot", "/usr", "/lib", "/lib32", "/lib64", "/libx32", "/bin", "/sbin", "/etc", "/var", "/snap", "/opt", "/srv", "/tmp"],
        Os::MacOs => &["/System", "/Library", "/Applications", "/private", "/usr", "/bin", "/sbin", "/cores", "/dev", "/opt"],
        Os::Windows => &[],
    };
    roots.iter().any(|r| path == Path::new(r))
}

/// The lowercase folder names of `path` below `source`.
fn names_below(path: &Path, source: &Path) -> Vec<String> {
    path.strip_prefix(source).map(|rel| rel.components().filter(|c| matches!(c, Component::Normal(_))).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()).unwrap_or_default()
}

/// `path` re-rooted at `source` as the source is spelled, when it is inside it. Names are
/// compared without case where the file system ignores case.
fn inside_source(os: Os, path: &Path, source: &Path) -> Option<PathBuf> {
    let mut rest = path.components();
    for s in source.components() {
        let c = rest.next()?;
        let same = if os.ignores_case() { c.as_os_str().to_string_lossy().to_lowercase() == s.as_os_str().to_string_lossy().to_lowercase() } else { c == s };
        if !same {
            return None;
        }
    }
    Some(source.join(rest.as_path()))
}

/// The file name of a stored path, whichever OS wrote it (a vault can move between computers).
pub fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// Smallest file worth reading: below this an image is an icon, not a scan.
const MIN_IMAGE_BYTES: u64 = 25 * 1024;
const MIN_OTHER_BYTES: u64 = 1024;
const MAX_BYTES: u64 = 80 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct Source {
    pub path: String,
    pub enabled: bool,
    pub last_scan: Option<String>,
    pub found: i64,
    pub exists: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SweepReport {
    pub files_seen: u64,
    pub new_or_changed: u64,
    pub skipped_dirs: u64,
}

/// Returns false when the folder was already a source.
pub fn add_source(vault: &Vault, path: &str) -> Result<bool> {
    let p = Path::new(path);
    if !p.is_dir() {
        return Err(Error::Invalid(format!("{path} is not a folder")));
    }
    let canon = dunce(p);
    if canon.starts_with(dunce(vault.dir())) {
        return Err(Error::Invalid("the vault folder cannot be a source".into()));
    }
    let n = vault.conn()?.execute("INSERT OR IGNORE INTO sources(path) VALUES (?1)", [canon.display().to_string()])?;
    Ok(n == 1)
}

pub fn sources(vault: &Vault) -> Result<Vec<Source>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT path, enabled, last_scan, found FROM sources ORDER BY path")?;
    let rows = st.query_map([], |r| {
        let path: String = r.get(0)?;
        let exists = Path::new(&path).is_dir();
        Ok(Source { path, enabled: r.get(1)?, last_scan: r.get(2)?, found: r.get(3)?, exists })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Absolute path without the `\\?\` prefix that `canonicalize` adds on Windows.
pub(crate) fn dunce(p: &Path) -> std::path::PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.display().to_string();
    std::path::PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
}

/// Is a file inside a folder the sweep never enters? Used by the live watcher.
/// Only folders below the source are checked, like a sweep: a source may itself live in a
/// folder whose name is on the skip list (for example under AppData).
pub fn is_skipped_path(path: &Path, vault_dir: &Path, source: &Path) -> bool {
    if path.starts_with(vault_dir) {
        return true;
    }
    let os = Os::this();
    let dir = path.parent().unwrap_or(Path::new(""));
    skip_rel(os, &names_below(dir, source)) || dir.ancestors().any(|a| a.starts_with(source) && a != source && is_system_root(os, a))
}

/// Queue one file found by the watcher, with the same size rules as a sweep.
pub fn queue_one(vault: &Vault, path: &Path) -> Result<bool> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !crate::extract::supported(&ext) {
        return Ok(false);
    }
    let os = Os::this();
    let Some((source, path)) = sources(vault)?.into_iter().filter(|s| s.enabled).find_map(|s| inside_source(os, path, Path::new(&s.path)).map(|p| (s.path, p))) else {
        return Ok(false);
    };
    let path = &path;
    if is_skipped_path(path, &dunce(vault.dir()), Path::new(&source)) {
        return Ok(false);
    }
    let Ok(meta) = std::fs::metadata(path) else { return Ok(false) };
    let min = if crate::extract::IMAGE_EXTS.contains(&ext.as_str()) { MIN_IMAGE_BYTES } else { MIN_OTHER_BYTES };
    if !meta.is_file() || meta.len() < min || meta.len() > MAX_BYTES {
        return Ok(false);
    }
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
    queue_path(vault, &path.display().to_string(), &ext, meta.len() as i64, mtime, false)
}

fn skip_dir(e: &DirEntry, vault_dir: &Path, source: &Path) -> bool {
    if e.depth() == 0 {
        return false;
    }
    let os = Os::this();
    e.path() == vault_dir || is_system_root(os, e.path()) || skip_rel(os, &names_below(e.path(), source))
}

/// A file a sweep would read: a supported type within the size limits.
pub(crate) struct Found {
    pub path: PathBuf,
    pub ext: String,
    /// Bytes.
    pub size: u64,
    /// Seconds since the Unix epoch.
    pub mtime: i64,
}

/// How a walk ended.
pub(crate) struct Walked {
    pub cancelled: bool,
    pub skipped_dirs: u64,
}

/// Walk `root` and its subfolders with the sweep's rules (skipped folders, supported types,
/// size limits) and call `on_found` for each file. `cancel` stops early.
pub(crate) fn walk(root: &Path, vault_dir: &Path, cancel: &dyn Fn() -> bool, mut on_found: impl FnMut(Found) -> Result<()>) -> Result<Walked> {
    let mut skipped_dirs = 0;
    let walker = WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| !(e.file_type().is_dir() && skip_dir(e, vault_dir, root)));
    for entry in walker {
        if cancel() {
            return Ok(Walked { cancelled: true, skipped_dirs });
        }
        let Ok(entry) = entry else {
            skipped_dirs += 1;
            continue;
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !crate::extract::supported(&ext) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let size = meta.len();
        let min = if crate::extract::IMAGE_EXTS.contains(&ext.as_str()) { MIN_IMAGE_BYTES } else { MIN_OTHER_BYTES };
        if size < min || size > MAX_BYTES {
            continue;
        }
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        on_found(Found { path: path.to_path_buf(), ext, size, mtime })?;
    }
    Ok(Walked { cancelled: false, skipped_dirs })
}

/// Walk every enabled source and queue new or changed files. `cancel` stops early.
pub fn sweep(vault: &Vault, cancel: &dyn Fn() -> bool, mut on_file: impl FnMut(u64)) -> Result<SweepReport> {
    let mut report = SweepReport::default();
    let vault_dir = dunce(vault.dir());
    for src in sources(vault)?.into_iter().filter(|s| s.enabled && s.exists) {
        let mut found = 0i64;
        let walked = walk(Path::new(&src.path), &vault_dir, cancel, |f| {
            report.files_seen += 1;
            found += 1;
            on_file(report.files_seen);
            if queue_path(vault, &f.path.display().to_string(), &f.ext, f.size as i64, f.mtime, false)? {
                report.new_or_changed += 1;
            }
            Ok(())
        })?;
        report.skipped_dirs += walked.skipped_dirs;
        if walked.cancelled {
            return Ok(report);
        }
        vault.conn()?.execute("UPDATE sources SET last_scan = ?2, found = ?3 WHERE path = ?1", params![src.path, crate::now(), found])?;
    }
    Ok(report)
}

/// Queue a file for reading. Returns false when it is known and unchanged.
pub(crate) fn queue_path(vault: &Vault, path: &str, ext: &str, size: i64, mtime: i64, explicit: bool) -> Result<bool> {
    let conn = vault.conn()?;
    let known: Option<(i64, i64, String)> = conn.query_row("SELECT size, mtime, state FROM candidates WHERE path = ?1", [path], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    match known {
        Some((s, m, state)) if s == size && m == mtime => {
            // An explicit add of a file that was skipped as "not a document" runs again.
            if explicit && state != "imported" {
                conn.execute("UPDATE candidates SET state = 'queued', explicit = 1, attempts = 0 WHERE path = ?1", [path])?;
                return Ok(true);
            }
            Ok(false)
        }
        Some(_) => {
            conn.execute(
                "UPDATE candidates SET size = ?2, mtime = ?3, state = 'queued', hash = NULL, explicit = MAX(explicit, ?4), attempts = 0 WHERE path = ?1",
                params![path, size, mtime, explicit],
            )?;
            Ok(true)
        }
        None => {
            conn.execute(
                "INSERT INTO candidates(id, path, size, mtime, ext, state, found_at, explicit) VALUES (?1, ?2, ?3, ?4, ?5, 'queued', ?6, ?7)",
                params![uuid::Uuid::new_v4().to_string(), path, size, mtime, ext, crate::now(), explicit],
            )?;
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_finds_documents_and_skips_junk_dirs() {
        let (_d, v) = crate::vault::test_vault();
        let src = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("lease.pdf"), vec![b'x'; 4000]).unwrap();
        std::fs::write(src.path().join("tiny.png"), vec![0u8; 100]).unwrap();
        std::fs::write(src.path().join("tool.exe"), vec![0u8; 5000]).unwrap();
        std::fs::create_dir(src.path().join("node_modules")).unwrap();
        std::fs::write(src.path().join("node_modules").join("readme.pdf"), vec![b'x'; 4000]).unwrap();
        assert!(add_source(&v, &src.path().display().to_string()).unwrap());
        assert!(!add_source(&v, &src.path().display().to_string()).unwrap(), "already a source");
        let r = sweep(&v, &|| false, |_| {}).unwrap();
        assert_eq!((r.files_seen, r.new_or_changed), (1, 1));
        let again = sweep(&v, &|| false, |_| {}).unwrap();
        assert_eq!(again.new_or_changed, 0);
        assert!(add_source(&v, &v.dir().display().to_string()).is_err());
    }

    fn names(p: &str) -> Vec<String> {
        p.split('/').filter(|n| !n.is_empty()).map(str::to_lowercase).collect()
    }

    #[test]
    fn a_mac_skips_library_but_not_icloud_drive() {
        let mac = Os::MacOs;
        assert!(skip_rel(mac, &names("Library/Caches")));
        assert!(skip_rel(mac, &names("Library/Mobile Documents/com~apple~Notes")));
        assert!(!skip_rel(mac, &names("Library")), "entered on the way to iCloud");
        assert!(!skip_rel(mac, &names("Library/Mobile Documents")));
        assert!(!skip_rel(mac, &names("Library/Mobile Documents/com~apple~CloudDocs/Taxes")));
        // The normal rules apply again inside iCloud Drive.
        assert!(skip_rel(mac, &names("Library/Mobile Documents/com~apple~CloudDocs/node_modules")));
        assert!(skip_rel(mac, &names(".Trash")));
        assert!(skip_rel(mac, &names("Applications/Preview.app")));
        assert!(!skip_rel(mac, &names("Documents/Taxes 2025")));
        // Elsewhere Library is skipped as before, and .app folders are ordinary folders.
        assert!(skip_rel(Os::Windows, &names("Library/Mobile Documents/com~apple~CloudDocs")));
        assert!(!skip_rel(Os::Windows, &names("Old.app")));
    }

    #[test]
    fn linux_skips_caches_trash_and_sandboxes() {
        let linux = Os::Linux;
        for p in [".cache/thumbnails", ".local/share/Trash/files", "snap/firefox/common", ".var/app/org.gnome.Evince", "proc/1", "lost+found"] {
            assert!(skip_rel(linux, &names(p)), "{p}");
        }
        assert!(!skip_rel(linux, &names("Documents/Scans")));
        assert!(is_system_root(linux, Path::new("/proc")) && is_system_root(linux, Path::new("/usr")));
        assert!(!is_system_root(linux, Path::new("/home")) && !is_system_root(linux, Path::new("/mnt")));
        assert!(!skip_rel(Os::Windows, &names("snap")), "only a Linux rule");
    }

    #[test]
    fn paths_match_sources_with_the_os_case_rules() {
        let src = Path::new("/home/ann/Docs");
        assert_eq!(inside_source(Os::Linux, Path::new("/home/ann/Docs/a/b.pdf"), src), Some(PathBuf::from("/home/ann/Docs/a/b.pdf")));
        assert_eq!(inside_source(Os::Linux, Path::new("/home/ann/docs/b.pdf"), src), None, "Linux names keep their case");
        assert_eq!(inside_source(Os::MacOs, Path::new("/home/ann/docs/b.pdf"), src), Some(PathBuf::from("/home/ann/Docs/b.pdf")));
        assert_eq!(inside_source(Os::Linux, Path::new("/home/ann/Docsx/b.pdf"), src), None, "a name, not a text prefix");
        // A name whose lowercase is longer in bytes (dotted capital I) does not break the match.
        assert_eq!(inside_source(Os::MacOs, Path::new("/\u{130}/x.pdf"), Path::new("/\u{130}")), Some(PathBuf::from("/\u{130}/x.pdf")));
        assert_eq!(file_name(r"C:\Users\ann\scan.pdf"), "scan.pdf");
        assert_eq!(file_name("/home/ann/scan.pdf"), "scan.pdf");
    }

    /// The watcher applies the same rules as a sweep, and a file found by the watcher under a
    /// source spelled with another case on Windows/macOS is queued under the source's spelling.
    #[test]
    fn the_watcher_skips_what_the_sweep_skips() {
        let (_d, v) = crate::vault::test_vault();
        let src = tempfile::tempdir().unwrap();
        let s = src.path();
        assert!(is_skipped_path(&s.join("node_modules").join("x.pdf"), v.dir(), s));
        assert!(!is_skipped_path(&s.join("Taxes").join("x.pdf"), v.dir(), s));
        std::fs::create_dir(s.join("Taxes")).unwrap();
        std::fs::write(s.join("Taxes").join("w2.pdf"), vec![b'x'; 4000]).unwrap();
        add_source(&v, &s.display().to_string()).unwrap();
        assert!(queue_one(&v, &dunce(s).join("Taxes").join("w2.pdf")).unwrap());
    }
}
