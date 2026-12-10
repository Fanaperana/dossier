//! Tauri shell: holds the unlocked session, exposes commands, serves decrypted files to the
//! web view through the `dossier://` protocol (never through disk), auto-locks when idle, and
//! runs the MCP server for delegated access.

mod about;
mod ai_models;
mod extras;
mod protocol;
mod workspaces;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// Raised at lock: AI calls of commands still running (ask, search, fill a form) give up
    /// instead of finishing with the vault after it is locked.
    cancel: Arc<AtomicBool>,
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
    /// Teardowns of locked sessions still running (join the worker, then drop the lease).
    /// An unlock waits for them (S4 in `formal/models/src/session.rs`).
    retiring: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

/// The cancel flag of the open session, for AI handles made outside `AppState` (`ai_for`).
static CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

type Res<T> = Result<T, String>;

/// A command's error, as the UI shows it. Also kept (scrubbed, in memory only) for "Copy
/// diagnostics" in Settings → About.
fn e(err: impl std::fmt::Display) -> String {
    let msg = err.to_string();
    dossier_core::diag::record("command", &msg);
    msg
}

impl AppState {
    /// The open vault. Not activity: only real input (`touch`) and an unlock keep auto-lock
    /// away, so background reloads (the store refetching after worker events) cannot.
    fn vault(&self) -> Res<Arc<Vault>> {
        self.session.read().map_err(e)?.as_ref().map(|s| s.vault.clone()).ok_or_else(|| "the vault is locked".to_string())
    }

    fn with_jobs<T>(&self, f: impl FnOnce(&Jobs) -> T) -> Option<T> {
        self.session.read().ok()?.as_ref().map(|s| f(&s.jobs))
    }

    /// Lock: no new request gets data once this returns; the worker is joined afterwards on a
    /// teardown thread (`retire`), so the caller can show Locked at once.
    fn lock(&self) {
        let _t = self.transition.lock();
        self.lock_inner();
    }

    /// The auto-lock decision: lock when unlocked and idle for longer than `limit`. Decided and
    /// done under `transition`, so an unlock cannot slip in between. Returns whether it locked.
    fn auto_lock_tick(&self, limit: Duration) -> bool {
        let Ok(_t) = self.transition.lock() else { return false };
        let unlocked = self.session.read().map(|s| s.is_some()).unwrap_or(false);
        let idle = self.last_activity.lock().map(|t| t.elapsed()).unwrap_or_default();
        let lock = unlocked && idle > limit;
        if lock {
            self.lock_inner();
        }
        lock
    }

    /// Lock without taking `transition` (the caller holds it): MCP handle first, then the
    /// session; the worker and AI calls are told to stop, and the teardown runs off this thread.
    fn lock_inner(&self) {
        if let Ok(mut m) = self.mcp.write() {
            *m = None;
        }
        let old = self.session.write().ok().and_then(|mut s| s.take());
        // PDF passwords typed this session live only in memory and go with the session.
        dossier_core::locked_pdf::forget_all();
        if let Some(s) = old {
            s.cancel.store(true, Ordering::SeqCst);
            s.jobs.signal_stop();
            self.retire(s);
        }
    }

    /// Join the stopped worker, then remove the in-use marker, then drop the vault (its keys are
    /// wiped when the last reference goes). In that order: the marker must outlive the worker.
    fn retire(&self, mut s: Session) {
        let h = std::thread::Builder::new().name("dossier-retire".into()).spawn(move || {
            s.jobs.stop();
            // The built-in AI helper ends with the session: its memory may hold document text
            // and the models are freed. The next unlock starts it again on the first AI call.
            dossier_core::ai::builtin::stop();
            drop(s.lease.take());
            drop(s);
        });
        // Without a thread the closure is dropped here, and the session with it: `Jobs` joins
        // on drop and the lease guard removes the marker, so the teardown still happens.
        if let (Ok(h), Ok(mut r)) = (h, self.retiring.lock()) {
            r.push(h);
        }
    }

    /// Wait for every earlier session's teardown (an unlock must not start a second worker or
    /// take the lease the old teardown is about to remove).
    fn wait_retired(&self) {
        let hs: Vec<_> = self.retiring.lock().map(|mut r| r.drain(..).collect()).unwrap_or_default();
        for h in hs {
            let _ = h.join();
        }
        dossier_core::locked_pdf::forget_all();
    }
}

/// Run blocking core work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> dossier_core::Result<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(e)?.map_err(e)
}

fn open_session(app: &AppHandle, st: &AppState, vault: Vault) -> Res<VaultInfo> {
    let handle = app.clone();
    open_session_with(
        st,
        vault,
        Arc::new(move |ev: Event| {
            let _ = match &ev {
                Event::Progress(p) => handle.emit("jobs", p),
                Event::Changed { what } => handle.emit("changed", what),
            };
        }),
    )
}

/// The unlock path without a window: `events` receives the worker's events. Tests use it to run
/// the real lock/unlock code from many threads (`tests::lock_unlock_and_auto_lock_race_safely`).
fn open_session_with(st: &AppState, vault: Vault, events: Arc<dyn Fn(Event) + Send + Sync>) -> Res<VaultInfo> {
    let _t = st.transition.lock().map_err(e)?;
    st.lock_inner();
    st.wait_retired();
    // Fresh activity before the session becomes visible, so auto-lock never sees an old idle time.
    if let Ok(mut t) = st.last_activity.lock() {
        *t = Instant::now();
    }
    let vault = Arc::new(vault);
    // Mark the vault folder as in use before the worker can write to it.
    let lease = dossier_core::lease::Guard::acquire(vault.dir()).ok();
    let cancel = Arc::new(AtomicBool::new(false));
    let jobs = Jobs::start(vault.clone(), events);
    let info = vault.info().map_err(e)?;
    if let Ok(mut c) = CANCEL.lock() {
        *c = Some(cancel.clone());
    }
    if let Ok(mut m) = st.mcp.write() {
        *m = Some(vault.clone());
    }
    *st.session.write().map_err(e)? = Some(Session { vault, jobs, cancel, lease });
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

/// Async, so waiting for `transition` (an unlock in progress) never blocks the UI thread. The
/// worker is joined after "locked" is sent, on the teardown thread.
#[tauri::command]
async fn vault_lock(app: AppHandle) -> Res<()> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || a.state::<AppState>().lock()).await.map_err(e)?;
    let _ = app.emit("locked", ());
    Ok(())
}

/// `current` is the passphrase or the recovery key.
#[tauri::command]
async fn vault_change_passphrase(st: State<'_, AppState>, current: String, new: String) -> Res<()> {
    let (current, new) = (zeroize::Zeroizing::new(current), zeroize::Zeroizing::new(new));
    let v = st.vault()?;
    blocking(move || v.change_passphrase(&current, &new)).await
}

/// Replace the data key (`dossier_core::rotate`): close the session, rotate, open again with
/// the new passphrase. Returns the new recovery key. `current` is the passphrase or recovery key.
#[tauri::command]
async fn vault_rotate_key(app: AppHandle, st: State<'_, AppState>, current: String, new: String) -> Res<String> {
    let (current, new) = (zeroize::Zeroizing::new(current), zeroize::Zeroizing::new(new));
    let dir = st.vault()?.dir().to_path_buf();
    // Refuse a wrong secret or a short passphrase before the vault closes.
    {
        let (d, c) = (dir.clone(), current.clone());
        blocking(move || dossier_core::rotate::unwrap_either(&dossier_core::keyfile::KeyFile::load(&d)?, &c).map(|_| ())).await?;
    }
    if new.chars().count() < 8 {
        return Err("invalid input: the passphrase must have 8 or more characters".into());
    }
    // The rotation needs the index to itself: lock and wait for the worker to stop.
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = a.state::<AppState>();
        let _t = st.transition.lock();
        st.lock_inner();
        st.wait_retired();
    })
    .await
    .map_err(e)?;
    let (d, c, n) = (dir.clone(), current.clone(), new.clone());
    let rotated = blocking(move || dossier_core::rotate::rotate(&d, &c, &n)).await;
    // Open again: with the new passphrase if the rotation committed, else with the old secret.
    let reopened = blocking(move || {
        Vault::unlock_checked(&dir, &new, false, true).or_else(|_| Vault::unlock_checked(&dir, &current, false, true)).or_else(|_| Vault::unlock_checked(&dir, &current, true, true))
    })
    .await
    .and_then(|v| open_session(&app, &st, v));
    if reopened.is_err() {
        let _ = app.emit("locked", ());
    }
    let _ = app.emit("changed", "documents");
    rotated
}

/* Documents --------------------------------------------------------- */

/// The AI for a command. Its calls give up when the vault locks (the session's cancel flag).
fn ai_for(v: &Vault) -> Option<Ai> {
    let cfg = dossier_core::jobs::ai_config(v);
    let ai = cfg.enabled.then(|| Ai::new(cfg).ok()).flatten()?;
    Some(match CANCEL.lock().ok().and_then(|c| c.clone()) {
        Some(flag) => ai.with_cancel(flag),
        None => ai,
    })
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
    blocking(move || {
        dossier_core::vault::check_user_path(Path::new(&path))?;
        dossier_core::export::save_original(&v, &id, Path::new(&path))
    })
    .await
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

#[derive(serde::Serialize)]
struct Dropped {
    /// Files queued for reading.
    files: usize,
    /// Folders that became new sources (only with `as_sources`).
    sources: usize,
    /// Folders dropped on Sources, new or not: each drop sweeps them.
    folders: usize,
    /// Paths that could not be added, one message each; the others were added.
    errors: Vec<String>,
}

/// Files and folders the user dropped or chose. With `as_sources` (a drop on the Sources page)
/// each folder becomes a source and a sweep starts; otherwise a folder's files are queued once.
/// Each path is handled on its own: one bad path does not undo or hide the others. Fails only
/// when nothing at all was added.
#[tauri::command]
async fn add_files(app: AppHandle, st: State<'_, AppState>, paths: Vec<String>, as_sources: Option<bool>) -> Res<Dropped> {
    let v = st.vault()?;
    let as_sources = as_sources.unwrap_or(false);
    // Raised when the vault locks: a long folder walk stops there.
    let cancel = CANCEL.lock().ok().and_then(|c| c.clone());
    let out = tauri::async_runtime::spawn_blocking(move || {
        let stop = || cancel.as_ref().is_some_and(|c| c.load(Ordering::SeqCst));
        let mut out = Dropped { files: 0, sources: 0, folders: 0, errors: Vec::new() };
        for p in &paths {
            let path = Path::new(p);
            let res = dossier_core::vault::check_user_path(path).and_then(|()| {
                if as_sources && path.is_dir() {
                    let added = change::apply(&v, &Actor::User, Change::AddSource { path: p.clone() })?;
                    out.sources += usize::from(added["added"].as_bool().unwrap_or(false));
                    out.folders += 1;
                } else {
                    out.files += dossier_core::inbox::add_files(&v, std::slice::from_ref(p), &stop)?;
                }
                Ok(())
            });
            if let Err(err) = res {
                out.errors.push(e(err));
            }
        }
        out
    })
    .await
    .map_err(e)?;
    if out.folders > 0 {
        st.with_jobs(|j| j.sweep_now());
        let _ = app.emit("changed", "sources");
    } else {
        st.with_jobs(|j| j.wake());
    }
    if out.files == 0 && out.folders == 0 && !out.errors.is_empty() {
        return Err(out.errors.join("; "));
    }
    Ok(out)
}

#[tauri::command]
async fn sources_list(st: State<'_, AppState>) -> Res<Vec<dossier_core::scan::Source>> {
    let v = st.vault()?;
    blocking(move || dossier_core::scan::sources(&v)).await
}

/// Common places for personal documents, cloud folders and the other drives (per OS).
#[tauri::command]
fn suggest_sources() -> Vec<dossier_core::scan::Place> {
    dossier_core::scan::suggested_places()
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

/// Check a pack that is not saved yet (the editor's live preview).
#[tauri::command]
async fn pack_preview(st: State<'_, AppState>, pack: dossier_core::packs::Pack) -> Res<dossier_core::packs::PackCheck> {
    let v = st.vault()?;
    blocking(move || dossier_core::packs::preview(&v, pack)).await
}

/// The holders named on documents, for a pack's "For" picker.
#[tauri::command]
async fn pack_holders(st: State<'_, AppState>) -> Res<Vec<String>> {
    let v = st.vault()?;
    blocking(move || dossier_core::packs::holders(&v)).await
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
    let ocr_languages = dossier_core::platform::ocr_languages();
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
    let handle = Ai::new(ai.clone()).map_err(e)?;
    for (id, role) in [(&ai.vision_id, "vision"), (&ai.brain_id, "brain"), (&ai.embed_id, "embed")] {
        if !dossier_core::ai::models::get(id).is_some_and(|m| m.roles.iter().any(|r| r == role)) {
            return Err(format!("{id} is not a {role} model"));
        }
    }
    if !ai.enabled || handle.backend() == dossier_core::ai::Backend::Ollama {
        // Not used any more: free the built-in AI's memory.
        dossier_core::ai::builtin::stop();
    }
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
            let limit = Duration::from_secs(u64::from(minutes) * 60);
            // Before the lock, not instead of it: with unsaved edits the UI gets a warning it
            // can answer (save, or touch to keep working). The lock below is unchanged.
            if let Some(left) = extras::locking_soon(&st, limit) {
                let _ = app.emit("locking-soon", left.as_secs());
            }
            // Decide and lock under `transition`, so an unlock cannot slip in between. The
            // worker is joined after "locked" is sent, on the teardown thread.
            if st.auto_lock_tick(limit) {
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
    extras::LOCK_WARNED.store(false, Ordering::SeqCst);
}


#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // A panic message can hold whatever value was being handled. Print and keep only the
    // scrubbed text (no paths, numbers, quoted text), never to a file: stderr has no console in
    // a release build, and the diagnostics ring is in memory.
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = dossier_core::diag::scrub(&format!("{at}: {payload}"));
        dossier_core::diag::record("panic", &msg);
        eprintln!("Dossier panicked at {msg}");
    }));
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Updates: only from the endpoint in tauri.conf.json (GitHub Releases of this repository),
        // and only when the update's signature matches the public key there. The UI checks at most
        // once a day and installs only when the user clicks "Restart to update".
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());
    // Debug builds only: lets the Tauri MCP server drive the window for end-to-end tests.
    // Bound to 127.0.0.1. Only with the `mcp-bridge` feature (`pnpm dev:app`) in a debug build:
    // a release build does not link the plugin at all.
    #[cfg(all(debug_assertions, feature = "mcp-bridge"))]
    let builder = builder.plugin(tauri_plugin_mcp_bridge::init_with_config(tauri_plugin_mcp_bridge::Config::localhost_only()));
    builder
        .register_asynchronous_uri_scheme_protocol("dossier", protocol::handle)
        .setup(|app| {
            // Crash dumps of the web view can hold decrypted page memory: remove any left over.
            about::clear_webview_crash_reports(app.handle());
            // The bundled pdfium (tauri.<os>.conf.json puts it in the resource folder).
            if let Ok(res) = app.path().resource_dir() {
                dossier_core::platform::set_pdfium_dir(res.join("pdfium"));
            }
            // Built-in AI models: the app's local data folder (not roaming, never in a vault).
            // DOSSIER_MODELS_DIR overrides it (tests with a throwaway folder; models elsewhere).
            if std::env::var_os("DOSSIER_MODELS_DIR").is_none()
                && let Ok(d) = app.path().app_local_data_dir()
            {
                dossier_core::ai::models::set_dir(d.join("models"));
            }
            let dir = app.path().app_config_dir()?;
            app.manage(AppState {
                session: RwLock::new(None),
                mcp: Arc::new(RwLock::new(None)),
                mcp_error: Mutex::new(None),
                workspaces: Mutex::new(Workspaces::load(&dir)),
                last_activity: Mutex::new(Instant::now()),
                transition: Mutex::new(()),
                retiring: Mutex::new(Vec::new()),
            });
            start_mcp(app.handle());
            start_auto_lock(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                // Closing: lock, then wait for the teardown so the in-use marker is removed
                // and the keys are wiped before the process ends.
                let st = window.state::<AppState>();
                st.lock();
                st.wait_retired();
            }
        })
        .invoke_handler(tauri::generate_handler![
            extras::generate_passphrase,
            about::about_info,
            about::diagnostics,
            lock_state,
            workspaces_list,
            workspace_add,
            workspace_forget,
            default_vault_dir,
            vault_create,
            vault_unlock,
            vault_lock,
            extras::set_unsaved,
            vault_change_passphrase,
            vault_rotate_key,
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
            pack_preview,
            pack_holders,
            pack_export,
            docs_export,
            tokens_list,
            mcp_info,
            meta,
            settings_get,
            settings_set_ai,
            ai_models::ai_models,
            ai_models::ai_model_download,
            ai_models::ai_model_cancel,
            ai_models::ai_model_import,
            ai_models::ai_model_delete,
            ai_models::ai_system,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn state(dir: &Path) -> AppState {
        AppState {
            session: RwLock::new(None),
            mcp: Arc::new(RwLock::new(None)),
            mcp_error: Mutex::new(None),
            workspaces: Mutex::new(Workspaces::load(dir)),
            last_activity: Mutex::new(Instant::now()),
            transition: Mutex::new(()),
            retiring: Mutex::new(Vec::new()),
        }
    }

    /// Only real input (`touch`) and an unlock count as activity: a command (the store
    /// refetching facets after a worker event, a poll) must not keep the vault from auto-locking.
    #[test]
    fn commands_do_not_count_as_activity() {
        let st = state(&std::env::temp_dir().join("dossier-test-no-config"));
        let old = Instant::now() - Duration::from_secs(3600);
        *st.last_activity.lock().unwrap() = old;
        let _ = st.vault();
        assert_eq!(*st.last_activity.lock().unwrap(), old, "a command refreshed last_activity");
    }

    /// Auto-lock warns once, 30 to 50 s before the limit, and only with unsaved edits and an
    /// open vault. The warning does not lock or touch: `auto_lock_tick` still decides alone.
    #[test]
    fn warns_before_auto_lock_only_with_unsaved_edits() {
        use extras::{LOCK_WARNED, UNSAVED, locking_soon};
        let root = std::env::temp_dir().join(format!("dossier-warn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("vault");
        let pass = "orange river quiet lamp";
        drop(Vault::create(&dir, "Warn", pass).expect("create"));
        let st = state(&root.join("config"));
        let limit = Duration::from_secs(600);
        let idle_for = |secs: u64| *st.last_activity.lock().unwrap() = Instant::now() - Duration::from_secs(secs);
        UNSAVED.store(true, Ordering::SeqCst);
        LOCK_WARNED.store(false, Ordering::SeqCst);
        idle_for(560);
        assert!(locking_soon(&st, limit).is_none(), "locked vault: nothing to warn about");
        open_session_with(&st, Vault::unlock(&dir, pass).expect("unlock"), Arc::new(|_| {})).expect("open");
        UNSAVED.store(false, Ordering::SeqCst);
        idle_for(560);
        assert!(locking_soon(&st, limit).is_none(), "no unsaved edits: no warning");
        UNSAVED.store(true, Ordering::SeqCst);
        idle_for(500);
        assert!(locking_soon(&st, limit).is_none(), "too early");
        idle_for(560);
        let left = locking_soon(&st, limit).expect("warned");
        assert!((Duration::from_secs(35)..=Duration::from_secs(40)).contains(&left), "{left:?}");
        assert!(locking_soon(&st, limit).is_none(), "warned once per idle stretch");
        assert!(!st.auto_lock_tick(limit), "the warning does not lock early");
        LOCK_WARNED.store(false, Ordering::SeqCst); // what `touch` does
        idle_for(601);
        assert!(locking_soon(&st, limit).is_none(), "past the limit: the lock, not a warning");
        assert!(st.auto_lock_tick(limit), "the lock is unchanged");
        UNSAVED.store(false, Ordering::SeqCst);
        st.wait_retired();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Conformance check of the model in `formal/models/src/session.rs` against the real code:
    /// unlock, Lock and the auto-lock decision run from three threads on one vault for many
    /// rounds (until each path has run), while a checker, holding `transition` (so no transition is half done), asserts
    /// S1 (session and MCP handle are set together) and S4 (an unlocked vault has its in-use
    /// marker: an old teardown never removes the new session's lease). At the end the vault is
    /// locked, every teardown has finished and the marker is gone. Limits: it samples real
    /// timing, so it is a smoke test, not a proof; removing `wait_retired()` from the unlock path
    /// was NOT caught by it (the window is a few milliseconds). S4 rests on the model check.
    #[test]
    fn lock_unlock_and_auto_lock_race_safely() {
        use std::sync::atomic::AtomicUsize;
        let root = std::env::temp_dir().join(format!("dossier-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("vault");
        let pass = "orange river quiet lamp";
        drop(Vault::create(&dir, "Race", pass).expect("create"));
        let st = Arc::new(state(&root.join("config")));
        let marker = dir.join(dossier_core::lease::FILE_NAME);
        let done = Arc::new(AtomicBool::new(false));
        let (unlocks, locks, auto_locks, checks) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        let quiet: dossier_core::jobs::Notify = Arc::new(|_| {});
        std::thread::scope(|s| {
            s.spawn(|| {
                // At least 12 unlocks, and on until Lock and auto-lock have both fired (slow CI
                // machines need more rounds), capped at one minute.
                let start = Instant::now();
                while unlocks.load(Ordering::SeqCst) < 12
                    || ((locks.load(Ordering::SeqCst) == 0 || auto_locks.load(Ordering::SeqCst) == 0) && start.elapsed() < Duration::from_secs(60))
                {
                    let v = Vault::unlock(&dir, pass).expect("unlock");
                    open_session_with(&st, v, quiet.clone()).expect("open session");
                    unlocks.fetch_add(1, Ordering::SeqCst);
                }
                done.store(true, Ordering::SeqCst);
            });
            s.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(if locks.load(Ordering::SeqCst) % 2 == 0 { 37 } else { 400 }));
                    st.lock();
                    locks.fetch_add(1, Ordering::SeqCst);
                }
            });
            s.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(23));
                    // A zero idle limit: the real decision code locks whenever a session exists
                    // (backdating last_activity raced with each unlock resetting it).
                    if st.auto_lock_tick(Duration::ZERO) {
                        auto_locks.fetch_add(1, Ordering::SeqCst);
                    }
                }
            });
            s.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    {
                        let _t = st.transition.lock().unwrap();
                        let session = st.session.read().unwrap().is_some();
                        let mcp = st.mcp.read().unwrap().is_some();
                        assert_eq!(session, mcp, "S1: session and MCP handle out of step");
                        if session {
                            assert!(marker.exists(), "S4: an unlocked vault lost its in-use marker");
                        }
                    }
                    checks.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(3));
                }
            });
        });
        st.lock();
        st.wait_retired();
        assert!(st.session.read().unwrap().is_none() && st.mcp.read().unwrap().is_none());
        assert!(!marker.exists(), "the in-use marker outlived the lock");
        let (u, l, a, c) = (unlocks.into_inner(), locks.into_inner(), auto_locks.into_inner(), checks.into_inner());
        println!("unlocks {u}, locks {l}, auto-locks {a}, checks {c}");
        assert!(u >= 12 && l > 0 && a > 0 && c > 50, "the race did not exercise every path");
        let _ = std::fs::remove_dir_all(&root);
    }
}
