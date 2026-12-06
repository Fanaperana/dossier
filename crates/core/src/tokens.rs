//! Delegation: tokens that let an agent (over MCP) see part of the vault.
//! A token is shown once; only a keyed hash is stored. A scope limits it to some tags and/or
//! types, to metadata or full files, and to read or read-write.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::DocSummary;
use crate::vault::Vault;

const PREFIX: &str = "dsk_";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Scope {
    /// The document must have at least one of these tags. Empty: no tag limit.
    #[serde(default)]
    pub tags_any: Vec<String>,
    /// The document must be one of these types. Empty: no type limit.
    #[serde(default)]
    pub types_any: Vec<String>,
    /// May read the stored file and full text (not only the facts).
    #[serde(default)]
    pub read_files: bool,
    /// May change facts and tags of documents in scope.
    #[serde(default)]
    pub write: bool,
}

impl Scope {
    pub fn allows(&self, d: &DocSummary) -> bool {
        dossier_pure::scope::allows(&self.tags_any, &self.types_any, &d.tags, &d.doc_type)
    }

    pub fn is_everything(&self) -> bool {
        self.tags_any.is_empty() && self.types_any.is_empty()
    }

    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.is_everything() {
            parts.push("all documents".to_string());
        }
        if !self.tags_any.is_empty() {
            parts.push(format!("tags {}", self.tags_any.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ")));
        }
        if !self.types_any.is_empty() {
            parts.push(format!("types {}", self.types_any.join(", ")));
        }
        parts.push(if self.read_files { "files".into() } else { "facts only".into() });
        parts.push(if self.write { "read-write".into() } else { "read-only".into() });
        parts.join("; ")
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct TokenInfo {
    pub id: String,
    pub name: String,
    pub scope: Scope,
    pub created_at: String,
    pub expires_at: Option<String>,
    pub last_used: Option<String>,
    pub revoked: bool,
}

fn hash(vault: &Vault, secret: &str) -> String {
    blake3::keyed_hash(&vault.token_key().0, secret.as_bytes()).to_hex().to_string()
}

pub fn create(vault: &Vault, name: &str, scope: &Scope, expires_at: Option<&str>) -> Result<(String, String)> {
    if name.trim().is_empty() {
        return Err(Error::Invalid("the token needs a name".into()));
    }
    let exp = match expires_at.filter(|s| !s.trim().is_empty()) {
        Some(e) => Some(crate::parse_date(e).ok_or_else(|| Error::Invalid(format!("{e} is not a date")))?.to_string()),
        None => None,
    };
    // A limit entry that means nothing must not be dropped: an empty list is "all documents".
    let mut tags_any = Vec::new();
    for t in &scope.tags_any {
        let n = crate::docs::normalize_tag(t);
        if n.is_empty() {
            return Err(Error::Invalid(format!("\"{t}\" is not a tag")));
        }
        tags_any.push(n);
    }
    let mut types_any = Vec::new();
    for t in &scope.types_any {
        // Not `normalize`: it maps an unknown name to "other", which would widen nothing but
        // silently change what the user asked for.
        let n = crate::doctypes::known(t).ok_or_else(|| Error::Invalid(format!("\"{t}\" is not a document type")))?;
        types_any.push(n.to_string());
    }
    let scope = Scope { tags_any, types_any, ..scope.clone() };
    let secret = format!("{PREFIX}{}", hex::encode(crate::crypto::random_bytes::<24>()));
    let id = uuid::Uuid::new_v4().to_string();
    vault.conn()?.execute(
        "INSERT INTO tokens(id, name, hash, scope_json, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, name.trim(), hash(vault, &secret), serde_json::to_string(&scope)?, crate::now(), exp],
    )?;
    Ok((id, secret))
}

pub fn list(vault: &Vault) -> Result<Vec<TokenInfo>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT id, name, scope_json, created_at, expires_at, last_used, revoked FROM tokens ORDER BY created_at DESC")?;
    let rows = st.query_map([], |r| {
        let scope: String = r.get(2)?;
        Ok(TokenInfo { id: r.get(0)?, name: r.get(1)?, scope: serde_json::from_str(&scope).unwrap_or_default(), created_at: r.get(3)?, expires_at: r.get(4)?, last_used: r.get(5)?, revoked: r.get(6)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Delete a revoked token's row, so old tokens do not stay in the list for ever. The audit log
/// keeps its history. A live token must be revoked first, so removing never cuts off an agent
/// by surprise.
pub fn remove(vault: &Vault, id: &str) -> Result<()> {
    let conn = vault.conn()?;
    let revoked: Option<bool> = conn.query_row("SELECT revoked FROM tokens WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    match revoked {
        None => Err(Error::NotFound("token".into())),
        Some(false) => Err(Error::Invalid("revoke the token before you remove it".into())),
        Some(true) => {
            conn.execute("DELETE FROM tokens WHERE id = ?1 AND revoked = 1", [id])?;
            Ok(())
        }
    }
}

/// Check a presented token. Revoked, expired and unknown tokens are all "denied".
pub fn verify(vault: &Vault, secret: &str) -> Result<TokenInfo> {
    if !secret.starts_with(PREFIX) {
        return Err(Error::Denied("invalid token".into()));
    }
    let h = hash(vault, secret);
    let id: Option<String> = vault.conn()?.query_row("SELECT id FROM tokens WHERE hash = ?1", [&h], |r| r.get(0)).optional()?;
    let id = id.ok_or_else(|| Error::Denied("invalid token".into()))?;
    let t = list(vault)?.into_iter().find(|t| t.id == id).ok_or_else(|| Error::Denied("invalid token".into()))?;
    if t.revoked {
        return Err(Error::Denied("this token was revoked".into()));
    }
    if t.expires_at.as_deref().and_then(crate::parse_date).is_some_and(|e| e < crate::today()) {
        return Err(Error::Denied("this token has expired".into()));
    }
    vault.conn()?.execute("UPDATE tokens SET last_used = ?2 WHERE id = ?1", params![id, crate::now()])?;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};

    #[test]
    fn token_lifecycle() {
        let (_d, v) = crate::vault::test_vault();
        let scope = Scope { tags_any: vec!["#Tax".into()], ..Default::default() };
        let out = apply(&v, &Actor::User, Change::CreateToken { name: "accountant".into(), scope, expires_at: None }).unwrap();
        let secret = out["token"].as_str().unwrap().to_string();
        let t = verify(&v, &secret).unwrap();
        assert_eq!(t.scope.tags_any, vec!["tax"]);
        assert!(verify(&v, "dsk_nope").is_err());
        apply(&v, &Actor::User, Change::RevokeToken { id: t.id }).unwrap();
        assert!(verify(&v, &secret).is_err());
        let audit = crate::change::audit_log(&v, 5).unwrap();
        assert!(audit.iter().all(|a| a.detail.as_deref().is_none_or(|d| !d.contains(&secret))));
    }

    #[test]
    fn only_a_revoked_token_can_be_removed() {
        let (_d, v) = crate::vault::test_vault();
        let out = apply(&v, &Actor::User, Change::CreateToken { name: "old test".into(), scope: Scope::default(), expires_at: None }).unwrap();
        let (id, secret) = (out["id"].as_str().unwrap().to_string(), out["token"].as_str().unwrap().to_string());
        let r = apply(&v, &Actor::User, Change::RemoveToken { id: id.clone() });
        assert!(matches!(r, Err(Error::Invalid(_))), "a live token is not removed");
        assert!(verify(&v, &secret).is_ok());
        apply(&v, &Actor::User, Change::RevokeToken { id: id.clone() }).unwrap();
        apply(&v, &Actor::User, Change::RemoveToken { id: id.clone() }).unwrap();
        assert!(list(&v).unwrap().is_empty());
        assert!(verify(&v, &secret).is_err());
        assert!(matches!(apply(&v, &Actor::User, Change::RemoveToken { id: id.clone() }), Err(Error::NotFound(_))));
        // The audit log keeps the token's whole history.
        let audit = crate::change::audit_log(&v, 10).unwrap();
        let actions: Vec<_> = audit.iter().filter(|a| a.target.as_deref() == Some(id.as_str()) || a.action == "token.create").map(|a| a.action.as_str()).collect();
        assert_eq!(actions, vec!["token.remove", "token.revoke", "token.create"]);
    }

    #[test]
    fn a_limit_that_means_nothing_is_refused_not_widened() {
        let (_d, v) = crate::vault::test_vault();
        let make = |scope: Scope| apply(&v, &Actor::User, Change::CreateToken { name: "t".into(), scope, expires_at: None });
        for tag in ["#", "# #", "   ", ""] {
            let r = make(Scope { tags_any: vec!["tax".into(), tag.into()], ..Default::default() });
            assert!(matches!(r, Err(Error::Invalid(_))), "tag {tag:?} must be refused");
        }
        let r = make(Scope { types_any: vec!["pasport".into()], ..Default::default() });
        assert!(matches!(r, Err(Error::Invalid(ref m)) if m.contains("pasport")));
        assert!(list(&v).unwrap().is_empty(), "no token was made");
        let ok = make(Scope { tags_any: vec!["# #Tax".into()], types_any: vec!["Tax Form".into(), "other".into()], ..Default::default() }).unwrap();
        let t = verify(&v, ok["token"].as_str().unwrap()).unwrap();
        assert_eq!((t.scope.tags_any, t.scope.types_any), (vec!["tax".to_string()], vec!["tax_form".to_string(), "other".to_string()]));
    }

    #[test]
    fn scope_filters() {
        let mut d: DocSummary = serde_json::from_value(serde_json::json!({
            "id": "1", "title": "t", "doc_type": "passport", "country": null, "holder": null, "doc_number": null, "issuer": null, "issue_date": null,
            "expiry_date": null, "status": "no_expiry", "tags": ["identity"], "file_name": "f", "ext": "pdf", "mime": "", "size": 1, "pages": 1,
            "has_thumb": false, "ai_state": "done", "starred": false, "source_path": null, "added_at": "", "updated_at": ""
        }))
        .unwrap();
        let tax = Scope { tags_any: vec!["tax".into()], ..Default::default() };
        assert!(!tax.allows(&d));
        d.tags.push("tax".into());
        assert!(tax.allows(&d));
        assert!(!Scope { types_any: vec!["tax_form".into()], ..Default::default() }.allows(&d));
    }
}
