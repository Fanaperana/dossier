//! Built-in AI models: list, download (progress events), import or link a file, delete.
//! App-level (no vault needed): models live in the app's local data folder, not in a vault.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dossier_core::ai::models::{self, ModelInfo};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

type Res<T> = Result<T, String>;

/// Downloads running now: model id -> cancel flag.
static DOWNLOADS: Mutex<Option<HashMap<String, Arc<AtomicBool>>>> = Mutex::new(None);

fn downloading() -> Vec<String> {
    DOWNLOADS.lock().ok().and_then(|d| d.as_ref().map(|d| d.keys().cloned().collect())).unwrap_or_default()
}

#[derive(Serialize)]
pub struct ModelsView {
    pub models: Vec<ModelInfo>,
    /// Where model files are kept.
    pub dir: String,
    /// The helper program is installed (without it the built-in AI cannot run).
    pub helper: bool,
    pub downloading: Vec<String>,
    /// Built-in search embeddings run on `llama` (llama.cpp, GPU) or `candle` (CPU).
    pub embed_engine: &'static str,
}

#[tauri::command]
pub async fn ai_models() -> Res<ModelsView> {
    tauri::async_runtime::spawn_blocking(|| ModelsView { models: models::list(), dir: models::dir().display().to_string(), helper: dossier_core::ai::builtin::helper_path().is_some(), downloading: downloading(), embed_engine: dossier_core::ai::embed_engine() }).await.map_err(|e| e.to_string())
}

/// This PC's memory and the GPUs the built-in AI can use, for "does this model fit" hints.
/// The first call runs the helper once (`--devices`); later calls are instant.
#[tauri::command]
pub async fn ai_system() -> Res<dossier_core::ai::system::SystemInfo> {
    tauri::async_runtime::spawn_blocking(dossier_core::ai::system::info).await.map_err(|e| e.to_string())
}

/// `ai-model` event: progress and the end of a download.
#[derive(Clone, Serialize)]
pub struct ModelEvent {
    pub id: String,
    /// `downloading`, `done`, `failed`, `cancelled`.
    pub state: &'static str,
    pub have: u64,
    pub total: u64,
    pub error: Option<String>,
}

/// Start downloading a model in the background. Progress comes as `ai-model` events.
#[tauri::command]
pub fn ai_model_download(app: AppHandle, id: String) -> Res<()> {
    let m = models::get(&id).ok_or_else(|| format!("unknown model {id}"))?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut d = DOWNLOADS.lock().map_err(|e| e.to_string())?;
        let d = d.get_or_insert_with(HashMap::new);
        if d.contains_key(&id) {
            return Ok(());
        }
        d.insert(id.clone(), cancel.clone());
    }
    let total = m.size();
    std::thread::Builder::new()
        .name("dossier-model-download".into())
        .spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(1);
            let r = models::download(&id, &cancel, &mut |have, total| {
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    let _ = app.emit("ai-model", ModelEvent { id: id.clone(), state: "downloading", have, total, error: None });
                }
            });
            if let Ok(mut d) = DOWNLOADS.lock()
                && let Some(d) = d.as_mut()
            {
                d.remove(&id);
            }
            let ev = match r {
                Ok(()) => ModelEvent { id: id.clone(), state: "done", have: total, total, error: None },
                Err(_) if cancel.load(Ordering::SeqCst) => ModelEvent { id: id.clone(), state: "cancelled", have: 0, total, error: None },
                Err(e) => ModelEvent { id: id.clone(), state: "failed", have: 0, total, error: Some(e.to_string()) },
            };
            let _ = app.emit("ai-model", ev);
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Stop a download. The part already on disk is kept, so a new download resumes it.
#[tauri::command]
pub fn ai_model_cancel(id: String) {
    if let Ok(d) = DOWNLOADS.lock()
        && let Some(flag) = d.as_ref().and_then(|d| d.get(&id))
    {
        flag.store(true, Ordering::SeqCst);
    }
}

/// Import a model file the user already has (checked against the registry by size and
/// SHA-256). `link`: use it where it is instead of copying (large files on another drive).
/// Returns the model id.
#[tauri::command]
pub async fn ai_model_import(path: String, link: bool) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        let no = AtomicBool::new(false);
        if link { models::link(p, &no) } else { models::import(p, &no) }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Delete a model's files (a linked file is only forgotten). The helper is stopped first:
/// a loaded model file cannot be deleted on Windows.
#[tauri::command]
pub async fn ai_model_delete(id: String) -> Res<()> {
    if downloading().contains(&id) {
        return Err("This model is downloading. Cancel the download first.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        dossier_core::ai::builtin::stop();
        models::delete(&id)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
