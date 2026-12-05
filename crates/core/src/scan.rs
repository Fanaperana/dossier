//! Sweep folders for files that may be documents. The sweep only records paths, sizes and
//! times; reading and understanding happen later in the job queue (`jobs`).

use std::path::Path;
use std::time::UNIX_EPOCH;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use walkdir::{DirEntry, WalkDir};

use crate::error::{Error, Result};
use crate::vault::Vault;

/// Folder names never entered: system, app data, code, games and caches.
const SKIP_DIRS: &[&str] = &[
    "windows", "program files", "program files (x86)", "programdata", "appdata", "$recycle.bin", "system volume information", "recovery", "msocache",
    "node_modules", "target", "dist", "build", "out", "bin", "obj", "vendor", "venv", "site-packages", "__pycache__", "packages", "bower_components",
    "steamapps", "steam", "steamlibrary", "epic games", "riot games", "xboxgames", "windowsapps", "unity", "android", "sdk", "anaconda3", "miniconda3",
    "library", "cache", "caches", "temp", "tmp", "logs", "thumbnails", "fonts", "icons", "assets", "textures", "sprites",
];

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

pub fn add_source(vault: &Vault, path: &str) -> Result<()> {
    let p = Path::new(path);
    if !p.is_dir() {
        return Err(Error::Invalid(format!("{path} is not a folder")));
    }
    let canon = dunce(p);
    if canon.starts_with(dunce(vault.dir())) {
        return Err(Error::Invalid("the vault folder cannot be a source".into()));
    }
    vault.conn()?.execute("INSERT OR IGNORE INTO sources(path) VALUES (?1)", [canon.display().to_string()])?;
    Ok(())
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
fn dunce(p: &Path) -> std::path::PathBuf {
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
    let inner = path.parent().and_then(|p| p.strip_prefix(source).ok()).unwrap_or(Path::new(""));
    inner.components().any(|c| {
        let n = c.as_os_str().to_string_lossy().to_lowercase();
        (n.starts_with('.') && n.len() > 1) || (n.starts_with('$') && !n.ends_with(':')) || SKIP_DIRS.contains(&n.as_str())
    })
}

/// Queue one file found by the watcher, with the same size rules as a sweep.
pub fn queue_one(vault: &Vault, path: &Path) -> Result<bool> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !crate::extract::supported(&ext) {
        return Ok(false);
    }
    let path_text = path.display().to_string().to_lowercase();
    let Some(source) = sources(vault)?.into_iter().filter(|s| s.enabled).map(|s| s.path).find(|s| path_text.starts_with(&s.to_lowercase())) else {
        return Ok(false);
    };
    let path = &std::path::PathBuf::from(format!("{}{}", source, &path.display().to_string()[source.len()..]));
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

fn skip_dir(e: &DirEntry, vault_dir: &Path) -> bool {
    if e.depth() == 0 {
        return false;
    }
    let name = e.file_name().to_string_lossy().to_lowercase();
    name.starts_with('.') || name.starts_with('$') || SKIP_DIRS.contains(&name.as_str()) || e.path() == vault_dir
}

/// Walk every enabled source and queue new or changed files. `cancel` stops early.
pub fn sweep(vault: &Vault, cancel: &dyn Fn() -> bool, mut on_file: impl FnMut(u64)) -> Result<SweepReport> {
    let mut report = SweepReport::default();
    let vault_dir = dunce(vault.dir());
    for src in sources(vault)?.into_iter().filter(|s| s.enabled && s.exists) {
        let mut found = 0i64;
        let walker = WalkDir::new(&src.path).follow_links(false).into_iter().filter_entry(|e| {
            let skip = e.file_type().is_dir() && skip_dir(e, &vault_dir);
            !skip
        });
        for entry in walker {
            if cancel() {
                return Ok(report);
            }
            let Ok(entry) = entry else {
                report.skipped_dirs += 1;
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
            report.files_seen += 1;
            found += 1;
            on_file(report.files_seen);
            let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            if queue_path(vault, &path.display().to_string(), &ext, size as i64, mtime, false)? {
                report.new_or_changed += 1;
            }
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
        add_source(&v, &src.path().display().to_string()).unwrap();
        let r = sweep(&v, &|| false, |_| {}).unwrap();
        assert_eq!((r.files_seen, r.new_or_changed), (1, 1));
        let again = sweep(&v, &|| false, |_| {}).unwrap();
        assert_eq!(again.new_or_changed, 0);
        assert!(add_source(&v, &v.dir().display().to_string()).is_err());
    }
}
