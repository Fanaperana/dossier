//! Commands for pages, links, related items, raw file bytes (paste, PDF editor, page export),
//! file versions, the assistant, and the auto-lock warning for unsaved edits.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dossier_core::assistant::{Answer, ClipIdea, FormField};
use dossier_core::change::Actor;
use dossier_core::model::{DocFilter, DocSummary, Guess};
use dossier_core::pages::{Page, PageSummary, Related};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, State};

use crate::{ai_for, blocking, AppState, Res};

fn raw_body(req: &Request<'_>) -> Res<Vec<u8>> {
    match req.body() {
        InvokeBody::Raw(b) => Ok(b.clone()),
        InvokeBody::Json(_) => Err("send the file as raw bytes".into()),
    }
}

fn header(req: &Request<'_>, name: &str) -> Option<String> {
    let v = req.headers().get(name)?.to_str().ok()?;
    // Values are URI-encoded by the UI so that any file name survives the header.
    Some(percent_decode(v))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/* Pages ------------------------------------------------------------- */

#[tauri::command]
pub async fn pages_list(st: State<'_, AppState>, tag: Option<String>) -> Res<Vec<PageSummary>> {
    let v = st.vault()?;
    blocking(move || dossier_core::pages::list(&v, tag.as_deref())).await
}

#[tauri::command]
pub async fn page_get(st: State<'_, AppState>, id: String) -> Res<Page> {
    let v = st.vault()?;
    blocking(move || dossier_core::pages::get(&v, &id)).await
}

#[tauri::command]
pub async fn related(st: State<'_, AppState>, kind: String, id: String) -> Res<Related> {
    let v = st.vault()?;
    blocking(move || dossier_core::pages::related(&v, &kind, &id)).await
}

#[derive(Serialize)]
pub struct SearchAll {
    docs: Vec<DocSummary>,
    pages: Vec<PageSummary>,
}

/// Documents and pages for one query (palette, link picker, Ask).
#[tauri::command]
pub async fn search_all(st: State<'_, AppState>, query: String, limit: usize) -> Res<SearchAll> {
    let v = st.vault()?;
    blocking(move || {
        let (docs, pages) = if query.trim().is_empty() {
            (dossier_core::docs::list(&v, &DocFilter::default())?, dossier_core::pages::list(&v, None)?)
        } else {
            let ai = ai_for(&v);
            let ids = dossier_core::search::search(&v, &query, ai.as_ref())?;
            (dossier_core::docs::list(&v, &DocFilter { only: Some(ids), ..Default::default() })?, dossier_core::pages::search(&v, &query, limit)?)
        };
        Ok(SearchAll { docs: docs.into_iter().take(limit).collect(), pages: pages.into_iter().take(limit).collect() })
    })
    .await
}

/* Bytes in and out --------------------------------------------------- */

/// Add raw bytes as a new document. Headers: `x-name` (file name), optional `x-title`, `x-tags` (comma list).
#[tauri::command]
pub async fn doc_import_bytes(app: AppHandle, st: State<'_, AppState>, request: Request<'_>) -> Res<String> {
    let v = st.vault()?;
    let bytes = raw_body(&request)?;
    let name = header(&request, "x-name").unwrap_or_else(|| "Pasted file.png".into());
    let title = header(&request, "x-title").unwrap_or_default();
    let tags: Vec<String> = header(&request, "x-tags").map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let hint = (!title.is_empty() || !tags.is_empty()).then(|| Guess { title, tags, ..Default::default() });
    let id = blocking(move || dossier_core::files::import_bytes(&v, &Actor::User, &name, bytes, hint)).await?;
    st.with_jobs(|j| j.wake());
    let _ = app.emit("changed", "documents");
    Ok(id)
}

/// Save an edited file as the document's new version. Headers: `x-id`, optional `x-note`.
#[tauri::command]
pub async fn doc_save_version(app: AppHandle, st: State<'_, AppState>, request: Request<'_>) -> Res<()> {
    let v = st.vault()?;
    let bytes = raw_body(&request)?;
    let id = header(&request, "x-id").ok_or("missing document id")?;
    let note = header(&request, "x-note").unwrap_or_else(|| "edited".into());
    blocking(move || dossier_core::files::replace_file(&v, &Actor::User, &id, bytes, &note)).await?;
    st.with_jobs(|j| j.wake());
    let _ = app.emit("changed", "documents");
    Ok(())
}

#[tauri::command]
pub async fn doc_versions(st: State<'_, AppState>, id: String) -> Res<Vec<dossier_core::files::Version>> {
    let v = st.vault()?;
    blocking(move || dossier_core::files::versions(&v, &id)).await
}

/// Write bytes the UI produced (a page as DOCX or Markdown) to a path the user chose.
#[tauri::command]
pub async fn write_export(st: State<'_, AppState>, request: Request<'_>) -> Res<()> {
    let v = st.vault()?;
    let bytes = raw_body(&request)?;
    let path = header(&request, "x-path").ok_or("missing path")?;
    blocking(move || {
        dossier_core::vault::check_user_path(Path::new(&path))?;
        std::fs::write(Path::new(&path), &bytes)?;
        dossier_core::change::audit(&*v.conn()?, &Actor::User, "export.page", Some(&path), None)
    })
    .await
}

/* Assistant ---------------------------------------------------------- */

fn need_ai(v: &dossier_core::Vault) -> Res<dossier_core::ai::Ai> {
    ai_for(v).ok_or_else(|| "Local AI is off. Turn it on in Settings.".to_string())
}

#[tauri::command]
pub async fn ask(st: State<'_, AppState>, question: String) -> Res<Answer> {
    let v = st.vault()?;
    let ai = need_ai(&v)?;
    blocking(move || {
        let a = dossier_core::assistant::ask(&v, &ai, &question)?;
        dossier_core::change::audit(&*v.conn()?, &Actor::User, "assistant.ask", None, Some(&format!("{} step{}", a.steps.len(), if a.steps.len() == 1 { "" } else { "s" })))?;
        Ok(a)
    })
    .await
}

/// Write Markdown for a page. `doc_ids` are linked documents whose facts the AI may use.
#[tauri::command]
pub async fn ai_write(st: State<'_, AppState>, instruction: String, page: String, doc_ids: Vec<String>) -> Res<String> {
    let v = st.vault()?;
    let ai = need_ai(&v)?;
    blocking(move || {
        let facts = dossier_core::assistant::facts_of(&v, &doc_ids)?;
        let context = format!("Current page:\n{}\n\nLinked documents:\n{facts}", page.chars().take(6000).collect::<String>());
        dossier_core::assistant::write(&ai, &instruction, &context)
    })
    .await
}

#[tauri::command]
pub async fn ai_fill_form(st: State<'_, AppState>, fields: Vec<FormField>, doc_ids: Vec<String>, form_id: Option<String>) -> Res<std::collections::BTreeMap<String, String>> {
    let v = st.vault()?;
    let ai = need_ai(&v)?;
    blocking(move || {
        let facts = dossier_core::assistant::facts_of(&v, &doc_ids)?;
        let form_text = match form_id {
            Some(f) => dossier_core::docs::get(&v, &f).map(|d| d.text).unwrap_or_default(),
            None => String::new(),
        };
        let out = dossier_core::assistant::fill_form(&ai, &fields, &facts, &form_text)?;
        dossier_core::change::audit(&*v.conn()?, &Actor::User, "assistant.fill_form", None, Some(&format!("{} of {} fields", out.len(), fields.len())))?;
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn clip_idea(st: State<'_, AppState>, text: String) -> Res<ClipIdea> {
    let v = st.vault()?;
    blocking(move || Ok(dossier_core::assistant::clip_idea(ai_for(&v).as_ref(), &text))).await
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_headers() {
        assert_eq!(super::percent_decode("Scan%20%E0%B8%9A.pdf"), "Scan บ.pdf");
        assert_eq!(super::percent_decode("100%"), "100%");
    }
}

/* Backup and restore -------------------------------------------------- */

#[tauri::command]
pub async fn backup_export(st: State<'_, AppState>, path: String) -> Res<dossier_core::backup::BackupReport> {
    let v = st.vault()?;
    blocking(move || dossier_core::backup::export(&v, Path::new(&path))).await
}

/// Read a backup's name and counts (works while locked; holds no document data).
#[tauri::command]
pub async fn backup_inspect(path: String) -> Res<dossier_core::backup::Manifest> {
    blocking(move || dossier_core::backup::inspect(Path::new(&path))).await
}

/// Restore a backup into an empty folder and add it to the vault list (still locked).
#[tauri::command]
pub async fn backup_restore(st: State<'_, AppState>, path: String, dest: String) -> Res<crate::workspaces::Workspace> {
    let d = dest.clone();
    let m = blocking(move || dossier_core::backup::restore(Path::new(&path), Path::new(&d))).await?;
    st.workspaces.lock().map_err(|e| e.to_string())?.upsert(&dest, &m.vault_name).map_err(|e| e.to_string())
}

/* Password-protected PDFs --------------------------------------------- */
// The password is checked, then kept in memory for a few minutes so the worker can render and
// OCR the pages. It is never stored; the vault keeps the original encrypted file.

/// True when a vault document is a PDF that needs a password before it can be read.
#[tauri::command]
pub async fn doc_needs_password(st: State<'_, AppState>, id: String) -> Res<bool> {
    let v = st.vault()?;
    blocking(move || {
        let (blob, ..) = dossier_core::docs::blob_names(&v, &id)?;
        Ok(dossier_core::locked_pdf::needs_password(&v.blobs.get(&blob)?))
    })
    .await
}

/// Read a protected Inbox PDF with the password the user typed.
#[tauri::command]
pub async fn inbox_unlock_pdf(st: State<'_, AppState>, id: String, password: String) -> Res<()> {
    let v = st.vault()?;
    blocking(move || {
        let (c, _) = dossier_core::inbox::get(&v, &id)?;
        let bytes = std::fs::read(&c.path).map_err(|_| dossier_core::Error::NotFound(format!("the file {} was moved or deleted", c.path)))?;
        dossier_core::locked_pdf::remember(&bytes, &password)?;
        dossier_core::change::apply(&v, &Actor::User, dossier_core::change::Change::RetryCandidate { id })?;
        Ok(())
    })
    .await?;
    st.with_jobs(|j| j.wake());
    Ok(())
}

/// Read a protected PDF that is already in the vault with the password the user typed.
#[tauri::command]
pub async fn doc_unlock_pdf(st: State<'_, AppState>, id: String, password: String) -> Res<()> {
    let v = st.vault()?;
    blocking(move || {
        let (blob, ..) = dossier_core::docs::blob_names(&v, &id)?;
        dossier_core::locked_pdf::remember(&v.blobs.get(&blob)?, &password)?;
        dossier_core::change::apply(&v, &Actor::User, dossier_core::change::Change::RereadDoc { id })?;
        Ok(())
    })
    .await?;
    st.with_jobs(|j| j.wake());
    Ok(())
}

/* Auto-lock warning ------------------------------------------------------------------------- */

/// The UI has edits that are not saved yet (a leave guard reports dirty). Only decides whether
/// auto-lock warns first; it never delays or blocks the lock.
pub(crate) static UNSAVED: AtomicBool = AtomicBool::new(false);
/// The warning for the current idle stretch was sent (cleared by `touch`).
pub(crate) static LOCK_WARNED: AtomicBool = AtomicBool::new(false);
/// How long before auto-lock the UI is warned. The check runs every 20 s, so the warning comes
/// 30 to 50 s before the limit and the lock 30 to 70 s after the warning.
const WARN_BEFORE: Duration = Duration::from_secs(30);

#[tauri::command]
pub fn set_unsaved(unsaved: bool) {
    UNSAVED.store(unsaved, Ordering::SeqCst);
}

/// Time left before auto-lock, once per idle stretch, when the UI has unsaved edits and the
/// lock is near (`WARN_BEFORE` to `WARN_BEFORE` + 20 s away).
pub(crate) fn locking_soon(st: &AppState, limit: Duration) -> Option<Duration> {
    let unlocked = st.session.read().map(|s| s.is_some()).unwrap_or(false);
    let idle = st.last_activity.lock().map(|t| t.elapsed()).ok()?;
    let left = limit.checked_sub(idle)?;
    let near = left <= WARN_BEFORE + Duration::from_secs(20) && left > Duration::from_secs(5);
    (unlocked && near && UNSAVED.load(Ordering::SeqCst) && !LOCK_WARNED.swap(true, Ordering::SeqCst)).then_some(left)
}

/// A Diceware passphrase of `words` words from the EFF large wordlist, drawn with the OS random
/// generator. Works while locked (the create and "new passphrase" screens use it); nothing is stored.
#[tauri::command]
pub fn generate_passphrase(words: usize) -> Res<String> {
    dossier_core::diceware::generate(words).map_err(|e| e.to_string())
}
