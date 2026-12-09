//! Settings → About: the version, whether this build can update itself, and "Copy diagnostics"
//! (a plain-text report made on this PC, copied by the UI; nothing is sent anywhere).

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager, State};

use crate::{AppState, Res};

#[derive(Serialize)]
pub struct AboutInfo {
    version: String,
    /// The updater has a public key and an endpoint: "Check for updates" can work.
    updates: bool,
    /// The one address updates are read from (GitHub Releases of this repository).
    update_url: Option<String>,
    os: String,
    debug: bool,
}

fn updater_config(app: &AppHandle) -> (Option<String>, Option<String>) {
    let cfg = app.config().plugins.0.get("updater").cloned().unwrap_or(Value::Null);
    let pubkey = cfg.get("pubkey").and_then(Value::as_str).map(str::trim).filter(|k| !k.is_empty()).map(String::from);
    let url = cfg.get("endpoints").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str).map(String::from);
    (pubkey, url)
}

fn os_line() -> String {
    let i = os_info::get();
    format!("{} {} ({}, {})", i.os_type(), i.version(), i.bitness(), std::env::consts::ARCH)
}

#[tauri::command]
pub fn about_info(app: AppHandle) -> AboutInfo {
    let (pubkey, url) = updater_config(&app);
    AboutInfo { version: app.package_info().version.to_string(), updates: pubkey.is_some() && url.is_some(), update_url: url, os: os_line(), debug: cfg!(debug_assertions) }
}

fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / 1_073_741_824.0)
}

/// The diagnostics report: app, system, AI and vault counts, and the recent errors (scrubbed).
/// No document text, names, titles, paths or secrets: only versions, ids of models, numbers.
#[tauri::command]
pub async fn diagnostics(app: AppHandle, st: State<'_, AppState>) -> Res<String> {
    let version = app.package_info().version.to_string();
    let (pubkey, _) = updater_config(&app);
    let vault = st.vault().ok();
    tauri::async_runtime::spawn_blocking(move || {
        let sys = dossier_core::ai::system::info();
        let mut out = vec![
            "Dossier diagnostics (made on this PC; nothing was sent anywhere)".to_string(),
            format!("Made: {}", dossier_core::now()),
            format!("App: {version}{}, updates {}", if cfg!(debug_assertions) { " (debug build)" } else { "" }, if pubkey.is_some() { "set up" } else { "not set up in this build" }),
            format!("OS: {}", os_line()),
            format!("CPU: {} threads", std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0)),
            format!("RAM: {}", if sys.ram_total > 0 { gb(sys.ram_total) } else { "unknown".into() }),
        ];
        if sys.gpus.is_empty() {
            out.push("GPU: none the AI can use".into());
        }
        for g in &sys.gpus {
            out.push(format!("GPU: {}{}, {} ({} free)", g.name, if g.integrated { " (integrated)" } else { "" }, gb(g.vram_total), gb(g.vram_free)));
        }
        out.push(format!(
            "AI helper: {}{}",
            if dossier_core::ai::builtin::helper_path().is_some() { "installed" } else { "not found" },
            sys.helper_backend.as_deref().map(|b| format!(", built for {b}")).unwrap_or_default()
        ));
        out.push(format!("AI helper running: {}", if dossier_core::ai::builtin::running() { "yes" } else { "no" }));
        match &vault {
            None => out.push("Vault: locked (no vault counts)".into()),
            Some(v) => {
                let cfg = dossier_core::jobs::ai_config(v);
                let ai = dossier_core::ai::Ai::new(cfg.clone()).ok();
                let backend = ai.as_ref().map(|a| format!("{:?}", a.backend()).to_lowercase()).unwrap_or_else(|| "unavailable".into());
                out.push(format!("AI: {}, engine {backend} (setting: {})", if cfg.enabled { "on" } else { "off" }, cfg.backend.as_deref().unwrap_or("automatic")));
                out.push(format!("AI models (built-in): vision {}, brain {}, embeddings {}", cfg.vision_id, cfg.brain_id, cfg.embed_id));
                out.push(format!("AI models (Ollama): text {}, vision {}, embeddings {}; address is loopback: {}", cfg.text_model, cfg.vision_model, cfg.embed_model, dossier_core::ai::is_loopback(&cfg.url)));
                for m in dossier_core::ai::models::registry() {
                    if dossier_core::ai::models::installed(m) {
                        out.push(format!("Model installed: {}", m.id));
                    }
                }
                out.extend(dossier_core::diag::vault_lines(v).unwrap_or_else(|e| vec![format!("Vault counts failed: {}", dossier_core::diag::scrub(&e.to_string()))]));
            }
        }
        out.push(format!("Web view crash reports removed at start: {}", CRASH_REPORTS_REMOVED.load(std::sync::atomic::Ordering::SeqCst)));
        let errors = dossier_core::diag::error_lines();
        out.push(format!("Recent errors ({}, scrubbed, kept in memory only):", errors.len()));
        if errors.is_empty() {
            out.push("  none".into());
        }
        out.extend(errors.into_iter().map(|l| format!("  {l}")));
        Ok(out.join("\n"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Crash reports of the web view removed at start (shown in the diagnostics).
static CRASH_REPORTS_REMOVED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// WebView2 writes a crash report (a memory dump that can hold decrypted page content) to
/// `EBWebView\Crashpad\reports` when its renderer crashes, and no supported switch turns this off
/// (docs/SPEC.md §5). Dossier removes those dumps and their attachments when it starts, so one
/// does not stay on disk after the next launch. Only files inside the app's own web view folder
/// are touched. Returns how many files were removed.
pub fn clear_webview_crash_reports(app: &AppHandle) -> usize {
    let Ok(base) = app.path().app_local_data_dir() else { return 0 };
    let n = clear_crash_dir(&base.join("EBWebView").join("Crashpad"));
    CRASH_REPORTS_REMOVED.store(n, std::sync::atomic::Ordering::SeqCst);
    n
}

fn clear_crash_dir(crashpad: &std::path::Path) -> usize {
    let mut n = 0;
    for sub in ["reports", "attachments", "pending", "new", "completed"] {
        let dir = crashpad.join(sub);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let removed = if p.is_dir() { std::fs::remove_dir_all(&p).is_ok() } else { std::fs::remove_file(&p).is_ok() };
            n += usize::from(removed);
        }
    }
    n
}

#[cfg(test)]
mod tests {
    #[test]
    fn crash_reports_are_removed_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("dossier-crashpad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let d = &root;
        let cp = d.join("Crashpad");
        std::fs::create_dir_all(cp.join("reports")).unwrap();
        std::fs::create_dir_all(cp.join("attachments").join("a1b2")).unwrap();
        std::fs::write(cp.join("reports").join("x.dmp"), b"dump").unwrap();
        std::fs::write(cp.join("attachments").join("a1b2").join("log"), b"att").unwrap();
        std::fs::write(cp.join("settings.dat"), b"keep").unwrap();
        std::fs::write(d.join("Local State"), b"keep").unwrap();
        assert_eq!(super::clear_crash_dir(&cp), 2);
        assert!(std::fs::read_dir(cp.join("reports")).unwrap().next().is_none());
        assert!(cp.join("settings.dat").exists() && d.join("Local State").exists());
        assert_eq!(super::clear_crash_dir(&d.join("missing")), 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
