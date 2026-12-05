//! Places worth sweeping, offered on the Sources page: the user folders, synced cloud folders and
//! the other drives, found the way each operating system lays them out.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::Os;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    pub path: String,
    pub label: String,
    /// `folder`, `cloud` or `drive`.
    pub kind: &'static str,
}

fn place(path: &Path, label: impl Into<String>, kind: &'static str) -> Place {
    Place { path: path.display().to_string(), label: label.into(), kind }
}

/// Common places for personal documents on this computer.
pub fn suggested_places() -> Vec<Place> {
    let os = Os::this();
    let home = dirs::home_dir();
    let mut out: Vec<Place> = Vec::new();
    let user_dirs = [(dirs::document_dir(), "Documents"), (dirs::download_dir(), "Downloads"), (dirs::desktop_dir(), "Desktop"), (dirs::picture_dir(), "Pictures")];
    for (dir, label) in user_dirs {
        // Linux without XDG user folders configured: the usual names in the home folder.
        let dir = dir.or_else(|| home.as_ref().map(|h| h.join(label)));
        if let Some(d) = dir.filter(|d| d.is_dir() && Some(d) != home.as_ref())
            && !out.iter().any(|p| Path::new(&p.path) == d)
        {
            out.push(place(&d, label, "folder"));
        }
    }
    if let Some(h) = &home {
        out.extend(cloud_places(os, h));
    }
    out.extend(drives(os));
    out
}

/// Synced cloud folders in the home folder; on a Mac also iCloud Drive and Library/CloudStorage
/// (where OneDrive, Google Drive and Dropbox live on current macOS).
pub(super) fn cloud_places(os: Os, home: &Path) -> Vec<Place> {
    let mut out = Vec::new();
    let mut dirs = vec![home.to_path_buf()];
    if os == Os::MacOs {
        let icloud = home.join("Library").join("Mobile Documents").join("com~apple~CloudDocs");
        if icloud.is_dir() {
            out.push(place(&icloud, "iCloud Drive", "cloud"));
        }
        dirs.push(home.join("Library").join("CloudStorage"));
    }
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut found: Vec<Place> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let cloud = ["OneDrive", "GoogleDrive", "Dropbox"].iter().any(|p| name.starts_with(p)) || ["Google Drive", "iCloudDrive", "Nextcloud", "ownCloud", "pCloudDrive"].contains(&name.as_str());
                // Inside Library/CloudStorage every folder belongs to a cloud provider.
                (cloud || dir != home).then(|| place(&e.path(), name, "cloud"))
            })
            .collect();
        found.sort_by(|a, b| a.label.cmp(&b.label));
        out.extend(found);
    }
    out
}

/// Other drives: drive letters on Windows, mounted volumes on macOS and Linux.
fn drives(os: Os) -> Vec<Place> {
    match os {
        Os::Windows => (b'C'..=b'Z')
            .filter_map(|letter| {
                let root = PathBuf::from(format!("{}:{}", letter as char, std::path::MAIN_SEPARATOR));
                root.is_dir().then(|| place(&root, format!("Drive {}:", letter as char), "drive"))
            })
            .collect(),
        Os::MacOs => mounted(&[PathBuf::from("/Volumes")]),
        Os::Linux => {
            let user = std::env::var("USER").unwrap_or_default();
            mounted(&[Path::new("/media").join(&user), Path::new("/run/media").join(&user), PathBuf::from("/mnt")])
        }
    }
}

/// Non-empty folders mounted under these folders, without the system disk itself (macOS lists
/// it in /Volumes too).
fn mounted(parents: &[PathBuf]) -> Vec<Place> {
    let root = std::fs::canonicalize("/").unwrap_or_else(|_| PathBuf::from("/"));
    let mut out = Vec::new();
    for parent in parents {
        let Ok(rd) = std::fs::read_dir(parent) else { continue };
        let mut found: Vec<Place> = rd
            .flatten()
            .filter(|e| std::fs::canonicalize(e.path()).is_ok_and(|c| c != root) && std::fs::read_dir(e.path()).is_ok_and(|mut d| d.next().is_some()))
            .map(|e| place(&e.path(), e.file_name().to_string_lossy(), "drive"))
            .collect();
        found.sort_by(|a, b| a.label.cmp(&b.label));
        out.extend(found);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_folders_are_offered() {
        let home = tempfile::tempdir().unwrap();
        for d in ["Dropbox", "OneDrive - Contoso", "Music", "Library/Mobile Documents/com~apple~CloudDocs", "Library/CloudStorage/GoogleDrive-test"] {
            std::fs::create_dir_all(home.path().join(d)).unwrap();
        }
        let labels = |os| cloud_places(os, home.path()).into_iter().map(|p| p.label).collect::<Vec<_>>();
        assert_eq!(labels(Os::MacOs), ["iCloud Drive", "Dropbox", "OneDrive - Contoso", "GoogleDrive-test"]);
        assert_eq!(labels(Os::Linux), ["Dropbox", "OneDrive - Contoso"]);
    }

    #[test]
    fn every_suggestion_exists() {
        let all = suggested_places();
        assert!(all.iter().all(|p| Path::new(&p.path).is_dir()), "{all:?}");
        assert!(all.iter().all(|p| p.path != "/"), "the system disk is not offered twice: {all:?}");
    }
}
