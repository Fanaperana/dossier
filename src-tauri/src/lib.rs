//! Tauri shell: holds the unlocked session, exposes commands, serves decrypted files to the
//! web view through the `dossier://` protocol (never through disk), auto-locks when idle, and
//! runs the MCP server for delegated access.

mod extras;
mod protocol;
mod workspaces;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use dossier_core::ai::{Ai, AiConfig, AiStatus};
use dossier_core::change::{self, Actor, Change};
use dossier_core::jobs::{Event, Jobs, Progress};
use dossier_core::model::{Candidate, DocDetail, DocFilter, DocSummary, Facets};
use dossier_core::{Vault, vault::VaultInfo};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use workspaces::{AppSettings, Workspace, Workspaces};

pub struct Session {
    pub vault: Arc<Vault>,
    jobs: Jobs,
    /// The vault folder's in-use marker (`dossier_core::lease`), renewed every minute and
    /// removed when the session drops. `None` when the folder is read-only.
    lease: Option<dossier_core::lease::Guard>,
}

pub struct AppState {
    pub session: RwLock<Option<Session>>,
    mcp: dossier_mcp::Shared,
    mcp_error: Mutex<Option<String>>,
    workspaces: Mutex<Workspaces>,
    last_activity: Mutex<Instant>,
    /// Serializes unlock, lock and the auto-lock decision. Without it, Lock racing an unlock
    /// could show Unlocked with no vault, and auto-lock could lock a vault just unlocked
    /// (both found by the model checker: `formal/models/src/session.rs`).
    transition: Mutex<()>,
}

type Res<T> = Result<T, String>;

fn e(err: impl std::fmt::Display) -> String {
    err.to_string()
}

impl AppState {
    fn vault(&self) -> Res<Arc<Vault>> {
        if let Ok(mut t) = self.last_activity.lock() {
            *t = Instant::now();
        }
        self.session.read().map_err(e)?.as_ref().map(|s| s.vault.clone()).ok_or_else(|| "the vault is locked".to_string())
    }

    fn with_jobs<T>(&self, f: impl FnOnce(&Jobs) -> T) -> Option<T> {
        self.session.read().ok()?.as_ref().map(|s| f(&s.jobs))
    }

    fn lock(&self) {
        let _t = self.transition.lock();
        self.lock_inner();
    }

    /// Lock without taking `transition` (the caller holds it).
    fn lock_inner(&self) {
        if let Ok(mut m) = self.mcp.write() {
            *m = None;
        }
        // Dropping the session stops the worker, closes the index and wipes the keys.
        let old = self.session.write().ok().and_then(|mut s| s.take());
        if let Some(mut s) = old {
            s.jobs.stop();
            // Remove the in-use marker (stops its heartbeat first), still under `transition`.
            drop(s.lease.take());
            drop(s);
        }
        dossier_core::locked_pdf::forget_all();
    }
}

/// Run blocking core work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> dossier_core::Result<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(e)?.map_err(e)
}

fn open_session(app: &AppHandle, st: &AppState, vault: Vault) -> Res<VaultInfo> {
    let _t = st.transition.lock().map_err(e)?;
    st.lock_inner();
    // Fresh activity before the session becomes visible, so auto-lock never sees an old idle time.
    if let Ok(mut t) = st.last_activity.lock() {
        *t = Instant::now();
    }
    let vault = Arc::new(vault);
    let handle = app.clone();
    let jobs = Jobs::start(
        vault.clone(),
        Arc::new(move |ev: Event| {
            let _ = match &ev {
                Event::Progress(p) => handle.emit("jobs", p),
                Event::Changed { what } => handle.emit("changed", what),
            };
        }),
    );
    let info = vault.info().map_err(e)?;
    // Mark the vault folder as in use before the session becomes visible.
    let lease = dossier_core::lease::Guard::acquire(vault.dir()).ok();
    if let Ok(mut m) = st.mcp.write() {
        *m = Some(vault.clone());
    }
    *st.session.write().map_err(e)? = Some(Session { vault, jobs, lease });
    Ok(info)
}

/* Workspaces and lock ----------------------------------------------- */

#[derive(Serialize)]
struct LockState {
    unlocked: bool,
    info: Option<VaultInfo>,
}

#[tauri::command]
fn lock_state(st: State<AppState>) -> Res<LockState> {
    let info = st.session.read().map_err(e)?.as_ref().and_then(|s| s.vault.info().ok());
    Ok(LockState { unlocked: info.is_some(), info })
}

#[tauri::command]
fn workspaces_list(st: State<AppState>) -> Res<Vec<Workspace>> {
    Ok(st.workspaces.lock().map_err(e)?.list())
}

#[tauri::command]
fn workspace_add(st: State<AppState>, path: String) -> Res<Workspace> {
    let name = dossier_core::vault::peek_name(Path::new(&path)).map_err(e)?;
    st.workspaces.lock().map_err(e)?.upsert(&path, &name).map_err(e)
}

#[tauri::command]
fn workspace_forget(st: State<AppState>, path: String) -> Res<()> {
    st.workspaces.lock().map_err(e)?.forget(&path).map_err(e)
}

#[tauri::command]
fn default_vault_dir(app: AppHandle, name: String) -> Res<String> {
    let base = app.path().document_dir().or_else(|_| app.path().home_dir()).map_err(e)?;
    let safe: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect();
    Ok(base.join("Dossier").join(safe.trim()).display().to_string())
}

#[derive(Serialize)]
struct Created {
    info: VaultInfo,
    recovery_key: String,
}

#[tauri::command]
async fn vault_create(app: AppHandle, st: State<'_, AppState>, path: String, name: String, passphrase: String) -> Res<Created> {
    let passphrase = zeroize::Zeroizing::new(passphrase);
    let p = PathBuf::from(&path);
    let n = name.clone();
    let (vault, recovery_key) = blocking(move || Vault::create(&p, &n, &passphrase)).await?;
    st.workspaces.lock().map_err(e)?.upsert(&path, &name).map_err(e)?;
    let info = open_session(&app, &st, vault)?;
    Ok(Created { info, recovery_key })
}

#[tauri::command]
async fn vault_unlock(app: AppHandle, st: State<'_, AppState>, path: String, secret: String, recovery: bool, force: Option<bool>) -> Res<VaultInfo> {
    let secret = zeroize::Zeroizing::new(secret);
    let p = PathBuf::from(&path);
    // Refuses while another PC holds the vault, unless the user chose "Open anyway" (`force`).
    let vault = blocking(move || Vault::unlock_checked(&p, &secret, recovery, force.unwrap_or(false))).await?;
    st.workspaces.lock().map_err(e)?.upsert(&path, &vault.name()).map_err(e)?;
    open_session(&app, &st, vault)
}

#[tauri::command]
fn vault_lock(app: AppHandle, st: State<AppState>) {
    st.lock();
    let _ = app.emit("locked", ());
}

#[tauri::command]
async fn vault_change_passphrase(st: State<'_, AppState>, current: String, new: String) -> Res<()> {
    let (current, new) = (zeroize::Zeroizing::new(current), zeroize::Zeroizing::new(new));
    let v = st.vault()?;
    blocking(move || v.change_passphrase(&current, &new)).await
}

/* Documents --------------------------------------------------------- */

fn ai_for(v: &Vault) -> Option<Ai> {
    let cfg = dossier_core::jobs::ai_config(v);
    cfg.enabled.then(|| Ai::new(cfg).ok()).flatten()
}

#[tauri::command]
async fn docs_list(st: State<'_, AppState>, filter: DocFilter) -> Res<Vec<DocSummary>> {
    let v = st.vault()?;
    blocking(move || {
        let mut f = filter;
        if let Some(q) = f.query.clone().filter(|q| !q.trim().is_empty()) {
            let ai = ai_for(&v);
            f.only = Some(dossier_core::search::search(&v, &q, ai.as_ref())?);
        }
        dossier_core::docs::list(&v, &f)
    })
    .await
}

#[tauri::command]
async fn doc_get(st: State<'_, AppState>, id: String) -> Res<DocDetail> {
    let v = st.vault()?;
    blocking(move || dossier_core::docs::get(&v, &id)).await
}

#[tauri::command]
async fn facets(st: State<'_, AppState>) -> Res<Facets> {
    let v = st.vault()?;
    blocking(move || dossier_core::docs::facets(&v)).await
}

/// The single entry point for changes from the UI.
#[tauri::command]
async fn apply(app: AppHandle, st: State<'_, AppState>, change: Change) -> Res<Value> {
    let v = st.vault()?;
    let wake = matches!(change, Change::AddSource { .. } | Change::SetSetting { .. });
    let out = blocking(move || change::apply(&v, &Actor::User, change)).await?;
    if wake {
        st.with_jobs(|j| j.wake());
    }
    let _ = app.emit("changed", "documents");
    Ok(out)
}

#[tauri::command]
async fn doc_reanalyze(st: State<'_, AppState>, id: String) -> Res<()> {
    let v = st.vault()?;
    blocking(move || dossier_core::docs::set_ai_state(&v, &id, "pending")).await?;
    st.with_jobs(|j| j.wake());
    Ok(())
}

#[tauri::command]
async fn doc_save_original(st: State<'_, AppState>, id: String, path: String) -> Res<()> {
    let v = st.vault()?;
    blocking(move || dossier_core::export::save_original(&v, &id, Path::new(&path))).await
}

#[tauri::command]
async fn audit_list(st: State<'_, AppState>, limit: i64) -> Res<Vec<dossier_core::model::AuditEntry>> {
    let v = st.vault()?;
    blocking(move || change::audit_log(&v, limit)).await
}

/* Inbox and sources ------------------------------------------------- */

#[tauri::command]
async fn inbox_list(st: State<'_, AppState>, state: String) -> Res<Vec<Candidate>> {
    let v = st.vault()?;
    blocking(move || dossier_core::inbox::list(&v, &state, 2000)).await
}

#[tauri::command]
async fn inbox_counts(st: State<'_, AppState>) -> Res<dossier_core::inbox::InboxCounts> {
    let v = st.vault()?;
    blocking(move || dossier_core::inbox::counts(&v)).await
}

#[tauri::command]
async fn inbox_get(st: State<'_, AppState>, id: String) -> Res<Value> {
    let v = st.vault()?;
    let (c, text) = blocking(move || dossier_core::inbox::get(&v, &id)).await?;
    Ok(json!({ "candidate": c, "text": text }))
}

/// Import or ignore many Inbox items at once. Returns how many succeeded and the errors.
#[tauri::command]
async fn inbox_bulk(app: AppHandle, st: State<'_, AppState>, ids: Vec<String>, action: String) -> Res<Value> {
    let v = st.vault()?;
    let out = blocking(move || {
        let (mut ok, mut errors) = (0, Vec::new());
        for id in ids {
            let c = match action.as_str() {
                "import" => Change::ImportCandidate { id },
                "ignore" => Change::IgnoreCandidate { id },
                "restore" => Change::RestoreCandidate { id },
                a => return Err(dossier_core::Error::Invalid(format!("unknown action {a}"))),
            };
            match change::apply(&v, &Actor::User, c) {
                Ok(_) => ok += 1,
                Err(err) => errors.push(err.to_string()),
            }
        }
        Ok(json!({ "ok": ok, "errors": errors }))
    })
    .await?;
    st.with_jobs(|j| j.wake());
    let _ = app.emit("changed", "documents");
    Ok(out)
}

#[tauri::command]
async fn add_files(st: State<'_, AppState>, paths: Vec<String>) -> Res<usize> {
    let v = st.vault()?;
    let n = blocking(move || dossier_core::inbox::add_files(&v, &paths)).await?;
    st.with_jobs(|j| j.wake());
    Ok(n)
}

#[tauri::command]
async fn sources_list(st: State<'_, AppState>) -> Res<Vec<dossier_core::scan::Source>> {
    let v = st.vault()?;
    blocking(move || dossier_core::scan::sources(&v)).await
}

#[derive(Serialize)]
struct Suggestion {
    path: String,
    label: String,
    kind: &'static str,
}

/// Common places for personal documents, and the other drives.
#[tauri::command]
fn suggest_sources(app: AppHandle) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let p = app.path();
    for (dir, label) in [(p.document_dir(), "Documents"), (p.download_dir(), "Downloads"), (p.desktop_dir(), "Desktop"), (p.picture_dir(), "Pictures")] {
        if let Some(d) = dir.ok().filter(|d| d.is_dir()) {
            out.push(Suggestion { path: d.display().to_string(), label: label.into(), kind: "folder" });
        }
    }
    if let Ok(home) = p.home_dir()
        && let Ok(rd) = std::fs::read_dir(&home)
    {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("OneDrive") || name == "Google Drive" || name == "Dropbox" || name == "iCloudDrive" {
                out.push(Suggestion { path: entry.path().display().to_string(), label: name, kind: "cloud" });
            }
        }
    }
    for letter in b'C'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        if Path::new(&root).is_dir() {
            out.push(Suggestion { path: root.clone(), label: format!("Drive {}:", letter as char), kind: "drive" });
        }
    }
    out
}

#[tauri::command]
fn sweep_now(st: State<AppState>) -> Res<()> {
    st.with_jobs(|j| j.sweep_now()).ok_or_else(|| "the vault is locked".to_string())
}

#[tauri::command]
fn jobs_progress(st: State<AppState>) -> Option<Progress> {
    st.with_jobs(|j| j.progress())
}

#[tauri::command]
fn jobs_pause(st: State<AppState>, paused: bool) {
    st.with_jobs(|j| j.set_paused(paused));
}

/* Packs ------------------------------------------------------------- */

#[tauri::command]
async fn packs_list(st: State<'_, AppState>) -> Res<Vec<dossier_core::packs::Pack>> {
    let v = st.vault()?;
    blocking(move || dossier_core::packs::list(&v)).await
}

#[tauri::command]
async fn pack_check(st: State<'_, AppState>, id: String) -> Res<dossier_core::packs::PackCheck> {
    let v = st.vault()?;
    blocking(move || dossier_core::packs::check(&v, &id, None)).await
}

#[tauri::command]
async fn pack_export(st: State<'_, AppState>, id: String, path: String, format: String) -> Res<dossier_core::export::ExportReport> {
    let v = st.vault()?;
    blocking(move || {
        let docs = dossier_core::export::pack_docs(&v, &id)?;
        dossier_core::export::export(&v, &docs, Path::new(&path), &format)
    })
    .await
}

#[tauri::command]
async fn docs_export(st: State<'_, AppState>, ids: Vec<String>, path: String, format: String) -> Res<dossier_core::export::ExportReport> {
    let v = st.vault()?;
    blocking(move || {
        let docs: Vec<(String, String)> = ids.into_iter().map(|id| (id, "Document".to_string())).collect();
        dossier_core::export::export(&v, &docs, Path::new(&path), &format)
    })
    .await
}

/* Delegation -------------------------------------------------------- */

#[tauri::command]
async fn tokens_list(st: State<'_, AppState>) -> Res<Vec<dossier_core::tokens::TokenInfo>> {
    let v = st.vault()?;
    blocking(move || dossier_core::tokens::list(&v)).await
}

#[derive(Serialize)]
struct McpInfo {
    enabled: bool,
    port: u16,
    url: String,
    error: Option<String>,
}

#[tauri::command]
fn mcp_info(st: State<AppState>) -> Res<McpInfo> {
    let s = st.workspaces.lock().map_err(e)?.settings();
    Ok(McpInfo { enabled: s.mcp_enabled, port: s.mcp_port, url: format!("http://127.0.0.1:{}/mcp", s.mcp_port), error: st.mcp_error.lock().map_err(e)?.clone() })
}

/* Settings ---------------------------------------------------------- */

#[derive(Serialize)]
struct Meta {
    doc_types: &'static [dossier_core::doctypes::DocType],
    countries: &'static [dossier_core::countries::Country],
    ocr_languages: Vec<String>,
}

#[tauri::command]
fn meta() -> Meta {
    #[cfg(windows)]
    let ocr_languages = dossier_core::winrt::ocr_languages();
    #[cfg(not(windows))]
    let ocr_languages = Vec::new();
    Meta { doc_types: dossier_core::doctypes::DOC_TYPES, countries: dossier_core::countries::all(), ocr_languages }
}

#[derive(Serialize)]
struct Settings {
    ai: AiConfig,
    auto_import: bool,
    watch: bool,
    last_backup: Option<String>,
    app: AppSettings,
}

#[tauri::command]
async fn settings_get(st: State<'_, AppState>) -> Res<Settings> {
    let v = st.vault()?;
    let app = st.workspaces.lock().map_err(e)?.settings();
    blocking(move || {
        let auto = dossier_core::db::get_setting(&*v.conn()?, "auto_import")?.as_deref() == Some("true");
        let last_backup = dossier_core::db::get_setting(&*v.conn()?, "last_backup")?;
        Ok(Settings { ai: dossier_core::jobs::ai_config(&v), auto_import: auto, watch: dossier_core::watch::enabled(&v), last_backup, app })
    })
    .await
}

#[tauri::command]
async fn settings_set_ai(st: State<'_, AppState>, ai: AiConfig) -> Res<()> {
    Ai::new(ai.clone()).map_err(e)?;
    let v = st.vault()?;
    let value = serde_json::to_string(&ai).map_err(e)?;
    blocking(move || change::apply(&v, &Actor::User, Change::SetSetting { key: "ai".into(), value }).map(|_| ())).await?;
    st.with_jobs(|j| j.reload_ai());
    Ok(())
}

#[tauri::command]
fn settings_set_app(app: AppHandle, st: State<AppState>, settings: AppSettings) -> Res<()> {
    let old = st.workspaces.lock().map_err(e)?.settings();
    st.workspaces.lock().map_err(e)?.set_settings(settings.clone()).map_err(e)?;
    if old.mcp_port != settings.mcp_port || old.mcp_enabled != settings.mcp_enabled {
        start_mcp(&app);
    }
    Ok(())
}

#[tauri::command]
async fn ai_status(st: State<'_, AppState>) -> Res<AiStatus> {
    let v = st.vault()?;
    blocking(move || Ok(Ai::new(dossier_core::jobs::ai_config(&v))?.status())).await
}

/* MCP and auto-lock ------------------------------------------------- */

static MCP_TASK: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> = Mutex::new(None);

fn start_mcp(app: &AppHandle) {
    let st = app.state::<AppState>();
    let settings = st.workspaces.lock().map(|w| w.settings()).unwrap_or_default();
    if let Some(old) = MCP_TASK.lock().ok().and_then(|mut t| t.take()) {
        old.abort();
    }
    if let Ok(mut err) = st.mcp_error.lock() {
        *err = None;
    }
    if !settings.mcp_enabled {
        return;
    }
    let shared = st.mcp.clone();
    let handle = app.clone();
    let task = tauri::async_runtime::spawn(async move {
        if let Err(err) = dossier_mcp::serve(shared, settings.mcp_port).await {
            let st = handle.state::<AppState>();
            if let Ok(mut m) = st.mcp_error.lock() {
                *m = Some(format!("cannot listen on port {}: {err}", settings.mcp_port));
            }
        }
    });
    if let Ok(mut t) = MCP_TASK.lock() {
        *t = Some(task);
    }
}

fn start_auto_lock(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(20));
            let st = app.state::<AppState>();
            let minutes = st.workspaces.lock().map(|w| w.settings().auto_lock_minutes).unwrap_or(15);
            if minutes == 0 {
                continue;
            }
            // Decide and lock under `transition`, so an unlock cannot slip in between.
            let locked_now = {
                let Ok(_t) = st.transition.lock() else { continue };
                let unlocked = st.session.read().map(|s| s.is_some()).unwrap_or(false);
                let idle = st.last_activity.lock().map(|t| t.elapsed()).unwrap_or_default();
                let lock = unlocked && idle > Duration::from_secs(u64::from(minutes) * 60);
                if lock {
                    st.lock_inner();
                }
                lock
            };
            if locked_now {
                let _ = app.emit("locked", ());
            }
        }
    });
}

/// Called by the UI on user input so a person reading a document is not locked out.
#[tauri::command]
fn touch(st: State<AppState>) {
    if let Ok(mut t) = st.last_activity.lock() {
        *t = Instant::now();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    // Debug builds only: lets the Tauri MCP server drive the window for end-to-end tests.
    // Bound to 127.0.0.1. Only with the `mcp-bridge` feature (`pnpm dev:app`) in a debug build:
    // a release build does not link the plugin at all.
    #[cfg(all(debug_assertions, feature = "mcp-bridge"))]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init_with_config(tauri_plugin_mcp_bridge::Config::localhost_only()));
    builder
        .register_asynchronous_uri_scheme_protocol("dossier", protocol::handle)
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            app.manage(AppState {
                session: RwLock::new(None),
                mcp: Arc::new(RwLock::new(None)),
                mcp_error: Mutex::new(None),
                workspaces: Mutex::new(Workspaces::load(&dir)),
                last_activity: Mutex::new(Instant::now()),
                transition: Mutex::new(()),
            });
            start_mcp(app.handle());
            start_auto_lock(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<AppState>().lock();
            }
        })
        .invoke_handler(tauri::generate_handler![
            lock_state,
            workspaces_list,
            workspace_add,
            workspace_forget,
            default_vault_dir,
            vault_create,
            vault_unlock,
            vault_lock,
            vault_change_passphrase,
            docs_list,
            doc_get,
            facets,
            apply,
            doc_reanalyze,
            doc_save_original,
            audit_list,
            inbox_list,
            inbox_counts,
            inbox_get,
            inbox_bulk,
            add_files,
            sources_list,
            suggest_sources,
            sweep_now,
            jobs_progress,
            jobs_pause,
            packs_list,
            pack_check,
            pack_export,
            docs_export,
            tokens_list,
            mcp_info,
            meta,
            settings_get,
            settings_set_ai,
            settings_set_app,
            ai_status,
            touch,
            extras::pages_list,
            extras::page_get,
            extras::related,
            extras::search_all,
            extras::doc_import_bytes,
            extras::doc_save_version,
            extras::doc_versions,
            extras::write_export,
            extras::ask,
            extras::ai_write,
            extras::ai_fill_form,
            extras::clip_idea,
            extras::backup_export,
            extras::backup_inspect,
            extras::backup_restore,
            extras::doc_needs_password,
            extras::inbox_unlock_pdf,
            extras::doc_unlock_pdf,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dossier");
}
