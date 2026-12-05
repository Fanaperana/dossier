//! The list of known vaults (workspaces) and app-wide settings. Stored in the app config
//! folder as plain JSON: it holds paths and names only, never keys or document data.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspace {
    pub path: String,
    pub name: String,
    pub last_opened: Option<String>,
    #[serde(default)]
    pub exists: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    /// Lock after this many idle minutes. 0 turns auto-lock off.
    pub auto_lock_minutes: u32,
    pub mcp_enabled: bool,
    pub mcp_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings { auto_lock_minutes: 15, mcp_enabled: true, mcp_port: 47833 }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    workspaces: Vec<Workspace>,
    #[serde(default)]
    settings: AppSettings,
}

pub struct Workspaces {
    path: PathBuf,
    data: File,
}

impl Workspaces {
    pub fn load(dir: &Path) -> Workspaces {
        let path = dir.join("workspaces.json");
        let data = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Workspaces { path, data }
    }

    fn save(&self) -> std::io::Result<()> {
        if let Some(d) = self.path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = self.path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.data)?)?;
        std::fs::rename(tmp, &self.path)
    }

    pub fn list(&self) -> Vec<Workspace> {
        let mut v = self.data.workspaces.clone();
        for w in &mut v {
            w.exists = Path::new(&w.path).join("vault.json").is_file();
        }
        v.sort_by(|a, b| b.last_opened.cmp(&a.last_opened));
        v
    }

    pub fn upsert(&mut self, path: &str, name: &str) -> std::io::Result<Workspace> {
        let now = dossier_core::now();
        let w = match self.data.workspaces.iter_mut().find(|w| w.path == path) {
            Some(w) => {
                w.name = name.into();
                w.last_opened = Some(now);
                w.clone()
            }
            None => {
                let w = Workspace { path: path.into(), name: name.into(), last_opened: Some(now), exists: true };
                self.data.workspaces.push(w.clone());
                w
            }
        };
        self.save()?;
        Ok(w)
    }

    pub fn forget(&mut self, path: &str) -> std::io::Result<()> {
        self.data.workspaces.retain(|w| w.path != path);
        self.save()
    }

    pub fn settings(&self) -> AppSettings {
        self.data.settings.clone()
    }

    pub fn set_settings(&mut self, s: AppSettings) -> std::io::Result<()> {
        self.data.settings = s;
        self.save()
    }
}
