//! Packs: a checklist of documents for one form (visa, rental, bank KYC, tax). Each item says
//! which documents count, how fresh they must be, and how long they must stay valid.

use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::{DocFilter, DocSummary};
use crate::vault::Vault;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PackItem {
    pub id: String,
    pub label: String,
    /// Document types that count. Empty with `proves` set means "any type that proves it".
    #[serde(default)]
    pub types: Vec<String>,
    /// identity, address, income, status, education, ownership, nationality.
    #[serde(default)]
    pub proves: Option<String>,
    #[serde(default)]
    pub tags_any: Vec<String>,
    /// Words of which one must be in the document's title, tags, summary or text, e.g.
    /// "travel" for travel insurance (a home insurance policy is also `insurance`).
    #[serde(default)]
    pub words_any: Vec<String>,
    #[serde(default)]
    pub country: Option<String>,
    /// Must not be expired, and must stay valid this many more days (e.g. 180 for passports).
    #[serde(default)]
    pub min_valid_days: Option<i64>,
    /// Issued within this many days, e.g. 90 for a bank statement. A document without an
    /// issue date does not count (state `needs_date`): the day it was added says nothing.
    #[serde(default)]
    pub max_age_days: Option<i64>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pack {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub items: Vec<PackItem>,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ItemCheck {
    pub item: PackItem,
    /// `ok`, `missing`, `expired`, `too_old`, `expires_soon`, `needs_date`.
    pub state: String,
    pub problem: Option<String>,
    pub chosen: Option<DocSummary>,
    pub picked_by_user: bool,
    pub options: Vec<DocSummary>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PackCheck {
    pub pack: Pack,
    pub items: Vec<ItemCheck>,
    pub ready: bool,
    pub have: usize,
    pub need: usize,
}

#[allow(clippy::too_many_arguments)] // a table row builder for the templates below
fn item(id: &str, label: &str, types: &[&str], proves: Option<&str>, min_valid: Option<i64>, max_age: Option<i64>, optional: bool, note: &str) -> PackItem {
    PackItem {
        id: id.into(),
        label: label.into(),
        types: types.iter().map(|s| s.to_string()).collect(),
        proves: proves.map(String::from),
        tags_any: vec![],
        words_any: vec![],
        country: None,
        min_valid_days: min_valid,
        max_age_days: max_age,
        optional,
        note: note.into(),
    }
}

/// Words that make an insurance document travel or health cover (English and Thai).
/// ("medical" alone is not enough: home policies list "medical payments to others".)
const TRAVEL_HEALTH: &[&str] = &["travel", "trip", "health", "schengen", "medical insurance", "การเดินทาง", "สุขภาพ"];

fn travel_insurance() -> PackItem {
    PackItem { words_any: TRAVEL_HEALTH.iter().map(|w| w.to_string()).collect(), ..item("insurance", "Travel or health insurance", &["insurance"], None, Some(0), None, true, "") }
}

/// Packs saved before an item learned a rule get it on read (the visa pack's insurance item
/// accepted any insurance, so a home policy was picked).
fn upgrade(mut p: Pack) -> Pack {
    if p.builtin && p.id == "visa" {
        for it in &mut p.items {
            if it.id == "insurance" && it.words_any.is_empty() && it.types == ["insurance"] {
                it.words_any = travel_insurance().words_any;
            }
        }
    }
    p
}

/// Starting templates. They are ordinary packs: the user can change or delete them.
pub fn builtin() -> Vec<Pack> {
    let photo_id = &["passport", "national_id", "drivers_license", "residence_permit"];
    let p = |id: &str, name: &str, description: &str, items: Vec<PackItem>| Pack { id: id.into(), name: name.into(), description: description.into(), items, builtin: true, updated_at: String::new() };
    vec![
        p("visa", "Visa application", "Typical consulate checklist. Check the embassy site for the exact list.", vec![
            item("passport", "Passport, valid 6+ months", &["passport"], None, Some(180), None, false, "Most countries ask for 6 months of validity after arrival."),
            item("photo", "ID photo", &["photo"], None, None, None, true, ""),
            item("address", "Proof of address (last 3 months)", &[], Some("address"), None, Some(90), false, ""),
            item("bank", "Bank statement (last 3 months)", &["bank_statement", "bank_book"], None, None, Some(90), false, ""),
            item("income", "Proof of employment or income", &["employment_letter", "payslip", "tax_return"], None, None, Some(120), false, ""),
            travel_insurance(),
        ]),
        p("rental", "Rental application", "What landlords and agents usually ask for.", vec![
            item("id", "Photo ID", photo_id, None, Some(0), None, false, ""),
            item("income", "Recent payslip", &["payslip"], None, None, Some(60), false, ""),
            item("employment", "Employment letter", &["employment_letter"], None, None, Some(180), true, ""),
            item("bank", "Bank statement (last 3 months)", &["bank_statement"], None, None, Some(90), false, ""),
            item("lease", "Previous lease or landlord reference", &["lease", "letter"], None, None, None, true, ""),
        ]),
        p("kyc", "Bank account / KYC", "Know-your-customer check for a new bank or broker account.", vec![
            item("id", "Photo ID", photo_id, None, Some(0), None, false, ""),
            item("address", "Proof of address (last 3 months)", &[], Some("address"), None, Some(90), false, ""),
            item("tax_id", "Tax ID / social security", &["social_security", "tax_form"], None, None, None, true, ""),
        ]),
        p("us-tax", "US tax filing", "Papers for this year's return.", vec![
            item("w2", "W-2 / 1099 forms", &["tax_form"], None, None, Some(400), false, "Forms for the tax year."),
            item("prior", "Last year's return", &["tax_return"], None, None, Some(800), true, ""),
            item("ssn", "Social security card", &["social_security"], None, None, None, true, ""),
            item("id", "Photo ID", photo_id, None, Some(0), None, false, ""),
        ]),
        p("th-visa-ext", "Thai visa extension", "Common papers for an extension of stay at Thai immigration.", vec![
            item("passport", "Passport", &["passport"], None, Some(30), None, false, ""),
            item("visa", "Current visa / entry stamp", &["visa"], None, None, None, false, ""),
            item("address", "Proof of address (house registration or lease)", &["household_registration", "lease", "utility_bill"], None, None, None, false, ""),
            item("bank", "Thai bank book, updated", &["bank_book", "bank_statement"], None, None, Some(30), false, "Update the book within the month."),
            item("marriage", "Marriage certificate", &["marriage_certificate"], None, None, None, true, "For a marriage-based extension."),
        ]),
        p("license-renewal", "Driver's licence renewal", "Renewing or converting a licence.", vec![
            item("license", "Current licence", &["drivers_license"], None, None, None, false, ""),
            item("id", "Passport or national ID", &["passport", "national_id"], None, Some(0), None, false, ""),
            item("address", "Proof of address", &[], Some("address"), None, Some(90), false, ""),
            item("medical", "Medical certificate", &["medical"], None, None, Some(30), true, "Required in some countries, for example Thailand."),
        ]),
    ]
}

pub(crate) fn seed_builtin(vault: &Vault) -> Result<()> {
    for p in builtin() {
        save(vault, p)?;
    }
    Ok(())
}

pub fn save(vault: &Vault, mut pack: Pack) -> Result<String> {
    if pack.name.trim().is_empty() {
        return Err(Error::Invalid("the pack needs a name".into()));
    }
    if pack.id.trim().is_empty() {
        pack.id = uuid::Uuid::new_v4().to_string();
    }
    for (i, it) in pack.items.iter_mut().enumerate() {
        if it.id.trim().is_empty() {
            it.id = format!("item-{}", i + 1);
        }
        it.types = it.types.iter().map(|t| crate::doctypes::normalize(t).to_string()).collect();
        it.tags_any = it.tags_any.iter().map(|t| crate::docs::normalize_tag(t)).filter(|t| !t.is_empty()).collect();
        it.words_any = it.words_any.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect();
        it.country = crate::docs::clean_country(it.country.as_deref());
    }
    vault.conn()?.execute(
        "INSERT INTO packs(id, name, description, items_json, builtin, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description, items_json = excluded.items_json, updated_at = excluded.updated_at",
        params![pack.id, pack.name.trim(), pack.description, serde_json::to_string(&pack.items)?, pack.builtin, crate::now()],
    )?;
    Ok(pack.id)
}

pub fn list(vault: &Vault) -> Result<Vec<Pack>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT id, name, description, items_json, builtin, updated_at FROM packs ORDER BY builtin, name")?;
    let rows = st.query_map([], |r| {
        let items: String = r.get(3)?;
        Ok(Pack { id: r.get(0)?, name: r.get(1)?, description: r.get(2)?, items: serde_json::from_str(&items).unwrap_or_default(), builtin: r.get(4)?, updated_at: r.get(5)? })
    })?;
    Ok(rows.map(|r| r.map(upgrade)).collect::<std::result::Result<_, _>>()?)
}

fn picks(vault: &Vault, id: &str) -> Result<BTreeMap<String, String>> {
    let s: Option<String> = vault.conn()?.query_row("SELECT picks_json FROM packs WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    let s = s.ok_or_else(|| Error::NotFound(format!("pack {id}")))?;
    Ok(serde_json::from_str(&s).unwrap_or_default())
}

pub fn pick(vault: &Vault, pack_id: &str, item: &str, doc_id: Option<&str>) -> Result<()> {
    let mut p = picks(vault, pack_id)?;
    match doc_id {
        Some(d) => {
            crate::docs::get(vault, d)?;
            p.insert(item.into(), d.into());
        }
        None => {
            p.remove(item);
        }
    }
    vault.conn()?.execute("UPDATE packs SET picks_json = ?2 WHERE id = ?1", params![pack_id, serde_json::to_string(&p)?])?;
    Ok(())
}

/// Is `w` in `hay` as a whole word? Latin words need a boundary ("trip" is not in "strip");
/// Thai is written without spaces, so it only needs to be there.
fn has_word(hay: &str, w: &str) -> bool {
    if !w.is_ascii() {
        return hay.contains(w);
    }
    hay.match_indices(w).any(|(i, _)| {
        let before = hay[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = hay[i + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        before && after
    })
}

/// Documents (by id) whose title, tags, summary, fields or text hold one of the words.
fn with_words(vault: &Vault, words: &[String]) -> Result<std::collections::HashSet<String>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare_cached(
        "SELECT d.id, d.title || ' ' || d.summary || ' ' || d.fields_json || ' ' || d.text || ' ' || COALESCE((SELECT group_concat(tag, ' ') FROM doc_tags WHERE doc_id = d.id), '') FROM documents d",
    )?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = std::collections::HashSet::new();
    for row in rows {
        let (id, hay) = row?;
        let hay = hay.to_lowercase();
        if words.iter().any(|w| has_word(&hay, w)) {
            out.insert(id);
        }
    }
    Ok(out)
}

fn matches(it: &PackItem, d: &DocSummary) -> bool {
    let type_ok = if it.types.is_empty() {
        it.proves.as_deref().is_some_and(|w| crate::doctypes::proving(w).contains(&d.doc_type.as_str()))
    } else {
        it.types.contains(&d.doc_type)
    };
    type_ok && (it.tags_any.is_empty() || d.tags.iter().any(|t| it.tags_any.contains(t))) && it.country.as_ref().is_none_or(|c| d.country.as_ref() == Some(c))
}

/// Why a matching document does not satisfy the item, or None when it does.
fn problem(it: &PackItem, d: &DocSummary, today: time::Date) -> Option<(&'static str, String)> {
    if let Some(min) = it.min_valid_days
        && let Some(exp) = d.expiry_date.as_deref().and_then(crate::parse_date)
    {
        let left = (exp - today).whole_days();
        if left < 0 {
            return Some(("expired", format!("expired on {exp}")));
        }
        if left < min {
            return Some(("expires_soon", format!("valid only {left} more days; {min} needed")));
        }
    }
    if let Some(max) = it.max_age_days {
        let Some(i) = d.issue_date.as_deref().and_then(crate::parse_date) else {
            return Some(("needs_date", format!("needs a date: add the issue date to show it is from the last {max} days")));
        };
        let age = (today - i).whole_days();
        if age > max {
            return Some(("too_old", format!("{age} days old; {max} days or newer needed")));
        }
    }
    None
}

fn freshness(d: &DocSummary) -> String {
    d.issue_date.clone().unwrap_or_default()
}

pub fn check(vault: &Vault, pack_id: &str, scope: Option<&crate::tokens::Scope>) -> Result<PackCheck> {
    let pack = list(vault)?.into_iter().find(|p| p.id == pack_id).ok_or_else(|| Error::NotFound(format!("pack {pack_id}")))?;
    let user_picks = picks(vault, pack_id)?;
    let mut all = crate::docs::list(vault, &DocFilter::default())?;
    if let Some(s) = scope {
        all.retain(|d| s.allows(d));
    }
    let today = crate::today();
    let mut items = Vec::new();
    for it in &pack.items {
        let worded = if it.words_any.is_empty() { None } else { Some(with_words(vault, &it.words_any)?) };
        let mut options: Vec<DocSummary> = all.iter().filter(|d| matches(it, d) && worded.as_ref().is_none_or(|w| w.contains(&d.id))).cloned().collect();
        // Good ones first. Then, for items that must stay valid, the one valid the longest
        // (a passport to 2031 beats a licence that ends next month); else the freshest. Ties (no
        // dates) go newest added first, so a document just added is among the options offered.
        let validity = |d: &DocSummary| d.expiry_date.clone().unwrap_or_else(|| "0000".into());
        options.sort_by(|a, b| {
            let by_problem = problem(it, a, today).is_some().cmp(&problem(it, b, today).is_some());
            let by_date = if it.min_valid_days.is_some() { validity(b).cmp(&validity(a)) } else { freshness(b).cmp(&freshness(a)) };
            by_problem.then(by_date).then_with(|| b.added_at.cmp(&a.added_at))
        });
        let picked = user_picks.get(&it.id).and_then(|id| all.iter().find(|d| &d.id == id)).cloned();
        let picked_by_user = picked.is_some();
        let chosen = picked.or_else(|| options.first().cloned());
        let (state, problem_text) = match &chosen {
            None => ("missing".to_string(), None),
            Some(d) => match problem(it, d, today) {
                Some((s, why)) => (s.to_string(), Some(why)),
                None => ("ok".to_string(), None),
            },
        };
        options.truncate(8);
        items.push(ItemCheck { item: it.clone(), state, problem: problem_text, chosen, picked_by_user, options });
    }
    let need = items.iter().filter(|i| !i.item.optional).count();
    let have = items.iter().filter(|i| !i.item.optional && i.state == "ok").count();
    Ok(PackCheck { ready: have == need, have, need, items, pack })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};
    use crate::model::DocPatch;

    #[test]
    fn kyc_pack_picks_valid_and_fresh() {
        let (_d, v) = crate::vault::test_vault();
        assert!(list(&v).unwrap().len() >= 5);
        let pass = crate::docs::insert_for_test(&v, "passport A", "passport");
        let bill = crate::docs::insert_for_test(&v, "bill A", "utility_bill");
        let today = crate::today();
        let set = |id: &str, p: DocPatch| apply(&v, &Actor::User, Change::UpdateDoc { id: id.into(), patch: p }).unwrap();
        set(&pass, DocPatch { expiry_date: Some((today + time::Duration::days(1000)).to_string()), ..Default::default() });
        set(&bill, DocPatch { issue_date: Some((today - time::Duration::days(200)).to_string()), ..Default::default() });
        let c = check(&v, "kyc", None).unwrap();
        assert_eq!(c.items[0].state, "ok");
        assert_eq!(c.items[1].state, "too_old");
        assert!(!c.ready);
        set(&bill, DocPatch { issue_date: Some((today - time::Duration::days(10)).to_string()), ..Default::default() });
        assert!(check(&v, "kyc", None).unwrap().ready);
        set(&pass, DocPatch { expiry_date: Some((today + time::Duration::days(30)).to_string()), ..Default::default() });
        assert_eq!(check(&v, "visa", None).unwrap().items[0].state, "expires_soon");
    }

    #[test]
    fn an_undated_document_needs_a_date_for_issued_within() {
        let (_d, v) = crate::vault::test_vault();
        // Just added, no issue date (an AI-misread "property deed"): it must not pass "last 3 months".
        let deed = crate::docs::insert_for_test(&v, "Deed of the house", "property_deed");
        let c = check(&v, "kyc", None).unwrap();
        let address = c.items.iter().find(|i| i.item.id == "address").unwrap();
        assert_eq!(address.chosen.as_ref().map(|d| d.id.as_str()), Some(deed.as_str()));
        assert_eq!(address.state, "needs_date");
        assert!(address.problem.as_deref().unwrap().starts_with("needs a date"));
        // A dated bill wins over the undated deed.
        let bill = crate::docs::insert_for_test(&v, "Water bill", "utility_bill");
        let today = crate::today();
        apply(&v, &Actor::User, Change::UpdateDoc { id: bill.clone(), patch: DocPatch { issue_date: Some((today - time::Duration::days(5)).to_string()), ..Default::default() } }).unwrap();
        let c = check(&v, "kyc", None).unwrap();
        let address = c.items.iter().find(|i| i.item.id == "address").unwrap();
        assert_eq!((address.chosen.as_ref().unwrap().id.as_str(), address.state.as_str()), (bill.as_str(), "ok"));
    }

    #[test]
    fn undated_options_list_the_newest_added_first() {
        let (_d, v) = crate::vault::test_vault();
        // More undated proofs of address than the 8 options shown: the one just added is offered.
        for n in 0..9 {
            crate::docs::insert_for_test(&v, &format!("Old bill {n}"), "utility_bill");
        }
        let newest = crate::docs::insert_for_test(&v, "New bill", "utility_bill");
        let c = check(&v, "kyc", None).unwrap();
        let address = c.items.iter().find(|i| i.item.id == "address").unwrap();
        assert_eq!(address.options.first().map(|d| d.id.as_str()), Some(newest.as_str()));
    }

    #[test]
    fn visa_insurance_needs_travel_or_health_cover() {
        let (_d, v) = crate::vault::test_vault();
        let today = crate::today();
        let later = Some((today + time::Duration::days(300)).to_string());
        let home = crate::docs::insert_for_test(&v, "Homeowners insurance policy. Dwelling, personal property, liability, medical payments to others.", "insurance");
        apply(&v, &Actor::User, Change::UpdateDoc { id: home.clone(), patch: DocPatch { expiry_date: later.clone(), ..Default::default() } }).unwrap();
        let ins = |c: &PackCheck| c.items.iter().find(|i| i.item.id == "insurance").unwrap().clone();
        let i = ins(&check(&v, "visa", None).unwrap());
        assert_eq!(i.state, "missing", "a home policy is not travel insurance");
        assert!(i.options.is_empty());
        let travel = crate::docs::insert_for_test(&v, "Schengen travel insurance certificate, emergency medical cover 30,000 EUR", "insurance");
        apply(&v, &Actor::User, Change::UpdateDoc { id: travel.clone(), patch: DocPatch { expiry_date: later, ..Default::default() } }).unwrap();
        let i = ins(&check(&v, "visa", None).unwrap());
        assert_eq!((i.chosen.unwrap().id, i.state.as_str()), (travel.clone(), "ok"));
        // A visa pack saved before this rule (no words) is upgraded on read.
        let mut old = list(&v).unwrap().into_iter().find(|p| p.id == "visa").unwrap();
        old.items.iter_mut().for_each(|it| it.words_any.clear());
        v.conn().unwrap().execute("UPDATE packs SET items_json = ?1 WHERE id = 'visa'", [serde_json::to_string(&old.items).unwrap()]).unwrap();
        assert_eq!(ins(&check(&v, "visa", None).unwrap()).options.len(), 1);
        assert!(has_word("a trip abroad", "trip") && !has_word("a strip mall", "trip"));
    }
}
