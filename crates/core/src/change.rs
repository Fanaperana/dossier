//! The one entry point for every change to a vault. Each change is checked, applied in one
//! transaction where possible, and written to the audit log with who made it.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::Result;
use crate::model::DocPatch;
use crate::packs::Pack;
use crate::tokens::Scope;
use crate::vault::Vault;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Actor {
    User,
    System,
    Agent { token_id: String, name: String },
}

impl Actor {
    pub fn label(&self) -> String {
        match self {
            Actor::User => "you".into(),
            Actor::System => "dossier".into(),
            Actor::Agent { name, .. } => format!("agent:{name}"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Change {
    UpdateDoc { id: String, patch: DocPatch },
    SetTags { id: String, tags: Vec<String> },
    AddTags { id: String, tags: Vec<String> },
    DeleteDoc { id: String },
    RenameTag { from: String, to: String },
    SetTagColor { name: String, color: Option<String> },
    DeleteTag { name: String },
    ImportCandidate { id: String },
    IgnoreCandidate { id: String },
    RestoreCandidate { id: String },
    AddSource { path: String },
    RemoveSource { path: String },
    SavePack { pack: Pack },
    DeletePack { id: String },
    PickForPack { pack_id: String, item: String, doc_id: Option<String> },
    CreateToken { name: String, scope: Scope, expires_at: Option<String> },
    RevokeToken { id: String },
    /// Delete a revoked token from the list (the audit log keeps its history).
    RemoveToken { id: String },
    SetSetting { key: String, value: String },
    SavePage { page: crate::pages::PageInput },
    DeletePage { id: String },
    RestoreVersion { doc_id: String, version: i64 },
    /// Delete every earlier version of a document (after a redaction, the unredacted original).
    DeleteVersions { doc_id: String },
    /// Read an Inbox file that failed again (for example after its PDF password was given).
    RetryCandidate { id: String },
    /// Read a vault document's file again (text, pages) and queue it for the AI.
    RereadDoc { id: String },
}

impl Change {
    fn name(&self) -> &'static str {
        match self {
            Change::UpdateDoc { .. } => "doc.update",
            Change::SetTags { .. } => "doc.tags",
            Change::AddTags { .. } => "doc.tags.add",
            Change::DeleteDoc { .. } => "doc.delete",
            Change::RenameTag { .. } => "tag.rename",
            Change::SetTagColor { .. } => "tag.color",
            Change::DeleteTag { .. } => "tag.delete",
            Change::ImportCandidate { .. } => "inbox.import",
            Change::IgnoreCandidate { .. } => "inbox.ignore",
            Change::RestoreCandidate { .. } => "inbox.restore",
            Change::AddSource { .. } => "source.add",
            Change::RemoveSource { .. } => "source.remove",
            Change::SavePack { .. } => "pack.save",
            Change::DeletePack { .. } => "pack.delete",
            Change::PickForPack { .. } => "pack.pick",
            Change::CreateToken { .. } => "token.create",
            Change::RevokeToken { .. } => "token.revoke",
            Change::RemoveToken { .. } => "token.remove",
            Change::SetSetting { .. } => "setting.set",
            Change::SavePage { .. } => "page.save",
            Change::DeletePage { .. } => "page.delete",
            Change::RestoreVersion { .. } => "doc.version.restore",
            Change::DeleteVersions { .. } => "doc.versions.delete",
            Change::RetryCandidate { .. } => "inbox.retry",
            Change::RereadDoc { .. } => "doc.reread",
        }
    }

    fn target(&self) -> Option<String> {
        match self {
            Change::UpdateDoc { id, .. } | Change::SetTags { id, .. } | Change::AddTags { id, .. } | Change::DeleteDoc { id } => Some(id.clone()),
            Change::ImportCandidate { id } | Change::IgnoreCandidate { id } | Change::RestoreCandidate { id } => Some(id.clone()),
            Change::RenameTag { from, .. } => Some(from.clone()),
            Change::SetTagColor { name, .. } | Change::DeleteTag { name } => Some(name.clone()),
            Change::AddSource { path } | Change::RemoveSource { path } => Some(path.clone()),
            Change::SavePack { pack } => Some(pack.id.clone()),
            Change::DeletePack { id } | Change::RevokeToken { id } | Change::RemoveToken { id } => Some(id.clone()),
            Change::PickForPack { pack_id, .. } => Some(pack_id.clone()),
            Change::CreateToken { name, .. } => Some(name.clone()),
            Change::SetSetting { key, .. } => Some(key.clone()),
            Change::SavePage { page } => Some(if page.id.is_empty() { page.title.clone() } else { page.id.clone() }),
            Change::DeletePage { id } => Some(id.clone()),
            Change::RestoreVersion { doc_id, .. } | Change::DeleteVersions { doc_id } => Some(doc_id.clone()),
            Change::RetryCandidate { id } | Change::RereadDoc { id } => Some(id.clone()),
        }
    }

    /// Audit detail without secrets or document text.
    fn detail(&self) -> Option<String> {
        match self {
            Change::UpdateDoc { patch, .. } => {
                let mut keys = Vec::new();
                let v = serde_json::to_value(patch).ok()?;
                for (k, val) in v.as_object()? {
                    if !val.is_null() {
                        keys.push(k.clone());
                    }
                }
                Some(keys.join(", "))
            }
            Change::SetTags { tags, .. } | Change::AddTags { tags, .. } => Some(tags.join(", ")),
            Change::RenameTag { to, .. } => Some(to.clone()),
            Change::PickForPack { item, doc_id, .. } => Some(format!("{item} = {}", doc_id.as_deref().unwrap_or("auto"))),
            Change::CreateToken { scope, expires_at, .. } => Some(format!("{}; expires {}", scope.describe(), expires_at.as_deref().unwrap_or("never"))),
            Change::SetSetting { key, .. } => Some(key.clone()),
            _ => None,
        }
    }
}

/// Apply one change. Returns a small JSON result (for example a new id or token).
pub fn apply(vault: &Vault, actor: &Actor, change: Change) -> Result<Value> {
    let (name, target, detail) = (change.name(), change.target(), change.detail());
    let out = match change {
        Change::UpdateDoc { id, patch } => {
            crate::docs::update(vault, &id, &patch)?;
            json!({ "id": id })
        }
        Change::SetTags { id, tags } => json!({ "tags": crate::docs::set_tags(vault, &id, &tags)? }),
        Change::AddTags { id, tags } => {
            let mut all = crate::docs::get(vault, &id)?.doc.tags;
            all.extend(tags);
            json!({ "tags": crate::docs::set_tags(vault, &id, &all)? })
        }
        Change::DeleteDoc { id } => {
            crate::docs::delete(vault, &id)?;
            json!({ "deleted": id })
        }
        Change::RenameTag { from, to } => json!({ "tag": crate::docs::rename_tag(vault, &from, &to)? }),
        Change::SetTagColor { name, color } => {
            vault.conn()?.execute("UPDATE tags SET color = ?2 WHERE name = ?1", rusqlite::params![name, color])?;
            json!({})
        }
        Change::DeleteTag { name } => {
            crate::docs::delete_tag(vault, &name)?;
            json!({})
        }
        Change::ImportCandidate { id } => json!({ "doc_id": crate::inbox::import(vault, &id)? }),
        Change::IgnoreCandidate { id } => {
            crate::inbox::set_state(vault, &id, "ignored")?;
            json!({})
        }
        Change::RestoreCandidate { id } => {
            crate::inbox::set_state(vault, &id, "pending")?;
            json!({})
        }
        Change::AddSource { path } => {
            crate::vault::check_user_path(std::path::Path::new(&path))?;
            crate::scan::add_source(vault, &path)?;
            json!({})
        }
        Change::RemoveSource { path } => {
            vault.conn()?.execute("DELETE FROM sources WHERE path = ?1", [&path])?;
            json!({})
        }
        Change::SavePack { pack } => json!({ "id": crate::packs::save(vault, pack)? }),
        Change::DeletePack { id } => {
            vault.conn()?.execute("DELETE FROM packs WHERE id = ?1", [&id])?;
            json!({})
        }
        Change::PickForPack { pack_id, item, doc_id } => {
            crate::packs::pick(vault, &pack_id, &item, doc_id.as_deref())?;
            json!({})
        }
        Change::CreateToken { name, scope, expires_at } => {
            let (id, secret) = crate::tokens::create(vault, &name, &scope, expires_at.as_deref())?;
            json!({ "id": id, "token": secret })
        }
        Change::RevokeToken { id } => {
            vault.conn()?.execute("UPDATE tokens SET revoked = 1 WHERE id = ?1", [&id])?;
            json!({})
        }
        Change::RemoveToken { id } => {
            crate::tokens::remove(vault, &id)?;
            json!({})
        }
        Change::SetSetting { key, value } => {
            crate::db::set_setting(&*vault.conn()?, &key, &value)?;
            json!({})
        }
        Change::SavePage { page } => json!({ "id": crate::pages::save(vault, page)? }),
        Change::DeletePage { id } => {
            crate::pages::delete(vault, &id)?;
            json!({})
        }
        Change::RestoreVersion { doc_id, version } => {
            crate::files::restore_version(vault, &doc_id, version)?;
            json!({})
        }
        Change::DeleteVersions { doc_id } => json!({ "deleted": crate::files::delete_versions(vault, &doc_id)? }),
        Change::RetryCandidate { id } => {
            crate::locked_pdf::retry_candidate(vault, &id)?;
            json!({})
        }
        Change::RereadDoc { id } => {
            crate::locked_pdf::reread_doc(vault, &id)?;
            json!({})
        }
    };
    audit(&*vault.conn()?, actor, name, target.as_deref(), detail.as_deref())?;
    Ok(out)
}

pub fn audit(conn: &Connection, actor: &Actor, action: &str, target: Option<&str>, detail: Option<&str>) -> Result<()> {
    conn.execute(
        "INSERT INTO audit(at, actor, action, target, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![crate::now(), actor.label(), action, target, detail],
    )?;
    Ok(())
}

pub fn audit_log(vault: &Vault, limit: i64) -> Result<Vec<crate::model::AuditEntry>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT id, at, actor, action, target, detail FROM audit ORDER BY id DESC LIMIT ?1")?;
    let rows = st.query_map([limit], |r| {
        Ok(crate::model::AuditEntry { id: r.get(0)?, at: r.get(1)?, actor: r.get(2)?, action: r.get(3)?, target: r.get(4)?, detail: r.get(5)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
