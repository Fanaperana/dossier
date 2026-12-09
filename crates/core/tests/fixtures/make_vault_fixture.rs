//! Writes a small vault with FAKE data, using whatever version of the core this file is built with.
//! Used to make the old-format fixtures in crates/core/tests/fixtures (run in a temporary checkout of
//! an old tag). Usage: make_vault_fixture <out dir> <label>
use std::path::PathBuf;

use dossier_core::change::{self, Actor, Change};
use dossier_core::docs::{self, NewDoc};
use dossier_core::model::Guess;
use dossier_core::Vault;

const PASS: &str = "fixture passphrase not secret";

fn doc(v: &Vault, file: &str, text: &str, g: Guess) -> String {
    docs::insert(v, NewDoc { file_name: file.into(), ext: "txt".into(), mime: "text/plain".into(), bytes: text.as_bytes().to_vec(), thumb: None, view: None, pages: 1, text: text.into(), source_path: None, guess: Some(g) }).unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(&a[1]);
    let label = &a[2];
    let (v, rk) = Vault::create(&out, &format!("Fixture {label}"), PASS).unwrap();
    let g = |t: &str, title: &str, holder: &str, num: &str, issue: &str, exp: Option<&str>, tags: &[&str]| Guess {
        is_document: true,
        doc_type: t.into(),
        title: title.into(),
        country: Some("US".into()),
        holder: Some(holder.into()),
        doc_number: Some(num.into()),
        issue_date: Some(issue.into()),
        expiry_date: exp.map(Into::into),
        tags: tags.iter().map(|s| s.to_string()).collect(),
        summary: format!("{title} (fake fixture)"),
        confidence: 0.9,
        source: "ai".into(),
        ..Default::default()
    };
    let passport = doc(&v, "passport-fixture.txt", "PASSPORT UNITED STATES FAKEHOLDER ALPHA X0000001 fixture document", g("passport", "Passport Alpha Fakeholder", "Alpha Fakeholder", "X0000001", "2020-03-01", Some("2030-03-01"), &["travel", "id"]));
    let bill = doc(&v, "bill-fixture.txt", "ELECTRIC BILL FAKE UTILITY ALPHA FAKEHOLDER 1 FIXTURE STREET amount 42.00", g("utility_bill", "Electric bill Fixture", "Alpha Fakeholder", "ACC-0001", "2026-11-01", None, &["home"]));
    let w2 = doc(&v, "w2-fixture.txt", "FORM W-2 WAGE AND TAX STATEMENT FAKE EMPLOYER fixture wages 1000", g("tax_form", "W-2 Fixture", "Alpha Fakeholder", "W2-0001", "2026-01-31", None, &["tax"]));
    // A second file version, a deleted document, tags, a page with links, a pack with a pick, a token, a setting.
    dossier_core::files::replace_file(&v, &Actor::User, &bill, b"ELECTRIC BILL FAKE UTILITY version two fixture".to_vec(), "edited").unwrap();
    let gone = doc(&v, "gone-fixture.txt", "a document deleted in the fixture", Guess::default());
    change::apply(&v, &Actor::User, Change::DeleteDoc { id: gone }).unwrap();
    change::apply(&v, &Actor::User, Change::SetTagColor { name: "travel".into(), color: Some("blue".into()) }).unwrap();
    let body = format!("Fixture page. Passport: [[file:{passport}]] and the bill [[file:{bill}]].\n\n- [ ] renew");
    change::apply(&v, &Actor::User, Change::SavePage { page: serde_json::from_value(serde_json::json!({"title": "Trip fixture", "icon": "", "body": body, "tags": ["travel"], "starred": true})).unwrap() }).unwrap();
    let pack = serde_json::from_value(serde_json::json!({
        "id": "", "name": "Fixture pack", "description": "fake",
        "items": [
            {"id": "id", "label": "Passport", "types": ["passport"], "min_valid_days": 30},
            {"id": "address", "label": "Proof of address", "proves": "address", "optional": true}
        ]
    })).unwrap();
    let saved = change::apply(&v, &Actor::User, Change::SavePack { pack }).unwrap();
    let pack_id = saved.get("id").and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| saved.as_str().unwrap_or_default().to_string());
    change::apply(&v, &Actor::User, Change::PickForPack { pack_id: pack_id.clone(), item: "id".into(), doc_id: Some(passport.clone()) }).unwrap();
    let scope = serde_json::from_value(serde_json::json!({"tags_any": ["tax"], "read_files": true})).unwrap();
    let tok = change::apply(&v, &Actor::User, Change::CreateToken { name: "Fixture agent".into(), scope, expires_at: None }).unwrap();
    change::apply(&v, &Actor::User, Change::SetSetting { key: "auto_import".into(), value: "true".into() }).unwrap();
    let info = serde_json::json!({
        "made_with": label,
        "passphrase": PASS,
        "recovery_key": rk,
        "token": tok,
        "pack_id": pack_id,
        "documents": {"passport": passport, "bill": bill, "w2": w2},
    });
    drop(v);
    std::fs::write(out.join("..").join(format!("{label}.json")), serde_json::to_vec_pretty(&info).unwrap()).unwrap();
    println!("{info}");
}
