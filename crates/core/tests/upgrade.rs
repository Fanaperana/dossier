//! Upgrade guarantee: vaults made by earlier releases open in this one, are migrated in place,
//! and keep their documents, file versions, pages and links, packs and picks, tokens and settings.
//!
//! The fixtures in `tests/fixtures/` were written by the released code itself (`v0.1.0`, `v0.1.1`)
//! with `tests/fixtures/make_vault_fixture.rs` copied into `crates/core/examples/` of a temporary checkout of each tag. All
//! data in them is fake; the passphrase and recovery key are in the `<tag>.json` next to each.

use std::path::{Path, PathBuf};

use dossier_core::model::DocFilter;
use dossier_core::{Error, Vault, db, docs, files, keyfile, packs, pages, tokens};
use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

/// A copy of the fixture vault in a temp folder (the test migrates it; the fixture stays as made).
fn copy_fixture(tag: &str) -> (tempfile::TempDir, PathBuf, Value) {
    let src = fixtures().join(format!("vault-{tag}"));
    let tmp = tempfile::tempdir().unwrap();
    let dst = tmp.path().join("vault");
    for e in walkdir::WalkDir::new(&src).into_iter().filter_map(|e| e.ok()) {
        let rel = e.path().strip_prefix(&src).unwrap();
        let to = dst.join(rel);
        if e.file_type().is_dir() {
            std::fs::create_dir_all(&to).unwrap();
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
    let info: Value = serde_json::from_slice(&std::fs::read(fixtures().join(format!("{tag}.json"))).unwrap()).unwrap();
    (tmp, dst, info)
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_else(|| panic!("{k} missing"))
}

fn check_release(tag: &str, schema_before: i64) {
    let (_tmp, dir, info) = copy_fixture(tag);
    let ids = &info["documents"];
    let (passport, bill, w2) = (s(ids, "passport"), s(ids, "bill"), s(ids, "w2"));

    // The fixture is really the old format, not something this code wrote.
    {
        let conn = rusqlite::Connection::open(dir.join(db::FILE_NAME)).unwrap();
        assert!(conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).is_err(), "the index must be encrypted");
    }
    let kf = keyfile::KeyFile::load(&dir).unwrap();
    assert_eq!(kf.format, 1);
    assert_eq!(kf.name, format!("Fixture {tag}"));

    assert!(matches!(Vault::unlock(&dir, "not the passphrase"), Err(Error::BadKey)));
    let v = Vault::unlock_checked(&dir, s(&info, "passphrase"), false, false).expect("an old vault unlocks");
    let vi = v.info().unwrap();
    assert_eq!(vi.schema, db::SCHEMA_VERSION as i64, "migrated from {schema_before} to the current schema");
    assert!(schema_before < vi.schema || schema_before == db::SCHEMA_VERSION as i64);
    assert_eq!(vi.documents, 3, "the deleted fixture document stays deleted");

    // Documents and their facts.
    let list = docs::list(&v, &DocFilter::default()).unwrap();
    assert_eq!(list.len(), 3);
    let p = docs::get(&v, passport).unwrap();
    assert_eq!(p.doc.title, "Passport Alpha Fakeholder");
    assert_eq!(p.doc.doc_type, "passport");
    assert_eq!(p.doc.holder.as_deref(), Some("Alpha Fakeholder"));
    assert_eq!(p.doc.doc_number.as_deref(), Some("X0000001"));
    assert_eq!(p.doc.expiry_date.as_deref(), Some("2030-03-01"));
    assert_eq!(p.doc.tags, vec!["id".to_string(), "travel".to_string()]);
    assert!(p.text.contains("FAKEHOLDER ALPHA X0000001"));
    assert_eq!(docs::get(&v, w2).unwrap().doc.doc_type, "tax_form");

    // Files: the current file and the earlier version decrypt.
    let (blob, ..) = docs::blob_names(&v, bill).unwrap();
    assert_eq!(&**v.blobs.get(&blob).unwrap(), b"ELECTRIC BILL FAKE UTILITY version two fixture");
    let versions = files::versions(&v, bill).unwrap();
    assert_eq!(versions.len(), 1);
    let old = files::version_blob(&v, bill, versions[0].id).unwrap();
    assert!(v.blobs.get(&old).unwrap().starts_with(b"ELECTRIC BILL FAKE UTILITY ALPHA"));

    // Search over the migrated full-text index.
    // Migration 5 mapped each document's full-text row (one per document, none left over).
    let (mapped, fts): (i64, i64) = {
        let c = v.conn().unwrap();
        (c.query_row("SELECT count(*) FROM documents_fts_rows", [], |r| r.get(0)).unwrap(), c.query_row("SELECT count(*) FROM documents_fts", [], |r| r.get(0)).unwrap())
    };
    assert_eq!((mapped, fts), (3, 3));
    let hits = dossier_core::search::search(&v, "W-2 wage", None).unwrap();
    assert_eq!(hits.first().map(String::as_str), Some(w2), "{hits:?}");

    // The page, its links and backlinks.
    let pl = pages::list(&v, None).unwrap();
    assert_eq!(pl.len(), 1);
    let page = pages::get(&v, &pl[0].id).unwrap();
    assert_eq!(page.title, "Trip fixture");
    assert!(page.starred && page.tags == vec!["travel".to_string()]);
    assert!(page.body.contains(&format!("[[file:{passport}]]")));
    let rel = pages::related(&v, "file", passport).unwrap();
    assert_eq!(rel.backlinks.len(), 1, "the page links the passport");
    assert_eq!(pages::related(&v, "page", &page.id).unwrap().links_docs.len(), 2);

    // The pack, its pick and its check; the built-in packs are still there.
    let pk = packs::list(&v).unwrap();
    assert!(pk.iter().any(|p| p.builtin));
    let check = packs::check(&v, s(&info, "pack_id"), None).unwrap();
    assert_eq!(check.pack.name, "Fixture pack");
    let id_item = check.items.iter().find(|i| i.item.id == "id").unwrap();
    assert!(id_item.picked_by_user);
    assert_eq!(id_item.chosen.as_ref().map(|d| d.id.as_str()), Some(passport));
    assert_eq!(id_item.state, "ok");

    // The delegation token still verifies, with its scope.
    let t = tokens::verify(&v, s(&info["token"], "token")).expect("the old token works");
    assert_eq!(t.name, "Fixture agent");
    assert_eq!(t.scope.tags_any, vec!["tax".to_string()]);
    assert!(t.scope.read_files);
    assert!(tokens::verify(&v, "dsk_not_a_token").is_err());

    // Settings and the audit log came along.
    assert_eq!(db::get_setting(&v.conn().unwrap(), "auto_import").unwrap().as_deref(), Some("true"));
    assert!(dossier_core::change::audit_log(&v, 100).unwrap().iter().any(|a| a.action == "doc.delete"));
    drop(v);

    // Again with the recovery key, after the migration (a second open migrates nothing).
    let v = Vault::unlock_with_recovery(&dir, &s(&info, "recovery_key").to_lowercase()).expect("recovery key");
    assert_eq!(v.info().unwrap().documents, 3);
    assert_eq!(v.info().unwrap().schema, db::SCHEMA_VERSION as i64);
}

#[test]
fn a_v0_1_0_vault_opens_and_upgrades() {
    check_release("v0.1.0", 3);
}

#[test]
fn a_v0_1_1_vault_opens_and_upgrades() {
    check_release("v0.1.1", 4);
}

/// The other direction: once this app has upgraded a vault, a copy of it marked as written by a
/// newer app (one schema step more) is refused with the clear message, and left as it was.
#[test]
fn a_vault_from_a_newer_app_is_refused() {
    let (_tmp, dir, info) = copy_fixture("v0.1.1");
    let v = Vault::unlock(&dir, s(&info, "passphrase")).unwrap();
    v.conn().unwrap().execute_batch(&format!("PRAGMA user_version = {}", db::SCHEMA_VERSION + 3)).unwrap();
    drop(v);
    let err = Vault::unlock(&dir, s(&info, "passphrase")).err().expect("refused");
    assert!(matches!(err, Error::NewerFormat(_)), "{err}");
    assert!(err.to_string().contains("Update Dossier"), "{err}");
}
