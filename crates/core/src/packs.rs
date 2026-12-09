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
    /// How many documents the item needs, e.g. 3 for "the 3 latest bank statements".
    #[serde(default = "one")]
    pub count: u32,
}

fn one() -> u32 {
    1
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
    /// The person the pack is for: only their documents count. Names match loosely (case and
    /// word order do not matter).
    #[serde(default)]
    pub holder: Option<String>,
    /// A Lucide icon name from the editor's set, or an emoji. Empty: the default icon.
    #[serde(default)]
    pub icon: String,
    /// A colour tone name (blue, green, ...). Empty: grey.
    #[serde(default)]
    pub tone: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ItemCheck {
    pub item: PackItem,
    /// `ok`, `missing`, `partial`, `expired`, `too_old`, `expires_soon`, `needs_date`.
    pub state: String,
    pub problem: Option<String>,
    /// The first picked document (the only one when `count` is 1).
    pub chosen: Option<DocSummary>,
    /// All picked documents, best first, at most `count`.
    pub chosen_all: Vec<DocSummary>,
    /// How many of `chosen_all` meet every rule.
    pub good: usize,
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
        count: 1,
    }
}

/// Words that make an insurance document travel or health cover (English and Thai).
/// ("medical" alone is not enough: home policies list "medical payments to others".)
const TRAVEL_HEALTH: &[&str] = &["travel", "trip", "health", "schengen", "medical insurance", "การเดินทาง", "สุขภาพ"];

fn travel_insurance() -> PackItem {
    PackItem { words_any: TRAVEL_HEALTH.iter().map(|w| w.to_string()).collect(), ..item("insurance", "Travel or health insurance", &["insurance"], None, Some(0), None, true, "") }
}

/// The icon and tone a built-in pack starts with.
fn builtin_look(id: &str) -> (&'static str, &'static str) {
    match id {
        "visa" => ("plane", "blue"),
        "rental" => ("house", "amber"),
        "kyc" => ("landmark", "teal"),
        "us-tax" => ("receipt-text", "purple"),
        "th-visa-ext" => ("stamp", "pink"),
        "license-renewal" => ("car-front", "green"),
        _ => ("", ""),
    }
}

/// Packs saved before an item learned a rule get it on read (the visa pack's insurance item
/// accepted any insurance, so a home policy was picked). Built-in packs saved before packs had
/// a look get their icon and tone.
fn upgrade(mut p: Pack) -> Pack {
    if p.builtin && p.icon.is_empty() && p.tone.is_empty() {
        let (icon, tone) = builtin_look(&p.id);
        (p.icon, p.tone) = (icon.into(), tone.into());
    }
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
    let p = |id: &str, name: &str, description: &str, items: Vec<PackItem>| {
        let (icon, tone) = builtin_look(id);
        Pack { id: id.into(), name: name.into(), description: description.into(), items, builtin: true, updated_at: String::new(), holder: None, icon: icon.into(), tone: tone.into() }
    };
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

/// Clean what the editor sends: type ids, tags, words, country, holder, count, and item ids
/// (unique, so picks and list keys stay apart).
fn normalize(pack: &mut Pack) {
    let mut seen = std::collections::HashSet::new();
    for (i, it) in pack.items.iter_mut().enumerate() {
        if it.id.trim().is_empty() || seen.contains(&it.id) {
            let mut n = i + 1;
            while seen.contains(&format!("item-{n}")) {
                n += 1;
            }
            it.id = format!("item-{n}");
        }
        seen.insert(it.id.clone());
        it.types = it.types.iter().map(|t| crate::doctypes::normalize(t).to_string()).collect();
        it.types.dedup();
        it.tags_any = it.tags_any.iter().map(|t| crate::docs::normalize_tag(t)).filter(|t| !t.is_empty()).collect();
        it.words_any = it.words_any.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect();
        it.country = crate::docs::clean_country(it.country.as_deref());
        it.count = it.count.clamp(1, 50);
    }
    pack.holder = pack.holder.as_deref().map(str::trim).filter(|h| !h.is_empty()).map(String::from);
}

pub fn save(vault: &Vault, mut pack: Pack) -> Result<String> {
    if pack.name.trim().is_empty() {
        return Err(Error::Invalid("the pack needs a name".into()));
    }
    if pack.id.trim().is_empty() {
        pack.id = uuid::Uuid::new_v4().to_string();
    }
    normalize(&mut pack);
    vault.conn()?.execute(
        "INSERT INTO packs(id, name, description, items_json, builtin, updated_at, holder, icon, tone) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description, items_json = excluded.items_json, updated_at = excluded.updated_at,
           holder = excluded.holder, icon = excluded.icon, tone = excluded.tone",
        params![pack.id, pack.name.trim(), pack.description, serde_json::to_string(&pack.items)?, pack.builtin, crate::now(), pack.holder, pack.icon.trim(), pack.tone.trim()],
    )?;
    Ok(pack.id)
}

/// The holders named on documents in the vault, the most common first (for the "For" picker).
pub fn holders(vault: &Vault) -> Result<Vec<String>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT holder FROM documents WHERE holder IS NOT NULL AND trim(holder) <> '' GROUP BY holder ORDER BY count(*) DESC, holder LIMIT 200")?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// The words of a name, lower case, sorted: "SAMPLE, Jane" and "jane sample" give the same.
fn name_words(s: &str) -> Vec<String> {
    let mut w: Vec<String> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    w.sort();
    w.dedup();
    w
}

/// Is the document's holder the pack's person? Case, commas and word order do not matter, and a
/// name of two or more words also matches a longer name that holds all of them ("Jane Sample"
/// is "Jane Marie Sample"). A document without a holder does not count.
pub fn holder_matches(pack_holder: &str, doc_holder: Option<&str>) -> bool {
    let want = name_words(pack_holder);
    if want.is_empty() {
        return true;
    }
    let Some(have) = doc_holder.map(name_words) else { return false };
    want == have || (want.len() >= 2 && want.iter().all(|w| have.contains(w)))
}

pub fn list(vault: &Vault) -> Result<Vec<Pack>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare("SELECT id, name, description, items_json, builtin, updated_at, holder, icon, tone FROM packs ORDER BY builtin, name")?;
    let rows = st.query_map([], |r| {
        let items: String = r.get(3)?;
        Ok(Pack {
            id: r.get(0)?,
            name: r.get(1)?,
            description: r.get(2)?,
            items: serde_json::from_str(&items).unwrap_or_default(),
            builtin: r.get(4)?,
            updated_at: r.get(5)?,
            holder: r.get(6)?,
            icon: r.get(7)?,
            tone: r.get(8)?,
        })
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

/// Of `ids`, the documents whose title, tags, summary, fields or text hold one of the words.
/// Only the given documents (those that already match the item's type) are read: reading every
/// document's text took most of a pack check on a large vault.
fn with_words<'a>(vault: &Vault, words: &[String], ids: impl Iterator<Item = &'a str>) -> Result<std::collections::HashSet<String>> {
    let conn = vault.conn()?;
    let mut st = conn.prepare_cached(
        "SELECT d.title || ' ' || d.summary || ' ' || d.fields_json || ' ' || d.text || ' ' || COALESCE((SELECT group_concat(tag, ' ') FROM doc_tags WHERE doc_id = d.id), '') FROM documents d WHERE d.id = ?1",
    )?;
    let mut out = std::collections::HashSet::new();
    for id in ids {
        let Some(hay) = st.query_row([id], |r| r.get::<_, String>(0)).optional()? else { continue };
        let hay = hay.to_lowercase();
        if words.iter().any(|w| has_word(&hay, w)) {
            out.insert(id.to_string());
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
    evaluate(vault, pack, &user_picks, scope)
}

/// Check a pack that is not saved (the editor's live preview). The picks saved for a pack with
/// the same id still apply, so the preview shows what the pack view will show after Save.
pub fn preview(vault: &Vault, mut pack: Pack) -> Result<PackCheck> {
    normalize(&mut pack);
    let user_picks = if pack.id.is_empty() { BTreeMap::new() } else { picks(vault, &pack.id).unwrap_or_default() };
    evaluate(vault, pack, &user_picks, None)
}

fn evaluate(vault: &Vault, pack: Pack, user_picks: &BTreeMap<String, String>, scope: Option<&crate::tokens::Scope>) -> Result<PackCheck> {
    let mut all = crate::docs::list(vault, &DocFilter::default())?;
    if let Some(s) = scope {
        all.retain(|d| s.allows(d));
    }
    if let Some(h) = pack.holder.as_deref() {
        all.retain(|d| holder_matches(h, d.holder.as_deref()));
    }
    let today = crate::today();
    let mut items = Vec::new();
    for it in &pack.items {
        let mut options: Vec<DocSummary> = all.iter().filter(|d| matches(it, d)).cloned().collect();
        if !it.words_any.is_empty() {
            let worded = with_words(vault, &it.words_any, options.iter().map(|d| d.id.as_str()))?;
            options.retain(|d| worded.contains(&d.id));
        }
        // Good ones first. Then, for items that must stay valid, the one valid the longest
        // (a passport to 2031 beats a licence that ends next month); else the freshest. Ties (no
        // dates) go newest added first, so a document just added is among the options offered.
        let validity = |d: &DocSummary| d.expiry_date.clone().unwrap_or_else(|| "0000".into());
        options.sort_by(|a, b| {
            let by_problem = problem(it, a, today).is_some().cmp(&problem(it, b, today).is_some());
            let by_date = if it.min_valid_days.is_some() { validity(b).cmp(&validity(a)) } else { freshness(b).cmp(&freshness(a)) };
            by_problem.then(by_date).then_with(|| b.added_at.cmp(&a.added_at))
        });
        // The user's pick comes first; the best of the others fill the rest of `count`.
        let picked = user_picks.get(&it.id).and_then(|id| all.iter().find(|d| &d.id == id)).cloned();
        let picked_by_user = picked.is_some();
        let need = it.count.max(1) as usize;
        let mut chosen_all: Vec<DocSummary> = picked.into_iter().collect();
        for o in &options {
            if chosen_all.len() >= need {
                break;
            }
            if !chosen_all.iter().any(|c| c.id == o.id) {
                chosen_all.push(o.clone());
            }
        }
        let good = chosen_all.iter().filter(|d| problem(it, d, today).is_none()).count();
        let first_problem = chosen_all.iter().find_map(|d| problem(it, d, today));
        let (state, problem_text) = match first_problem {
            _ if chosen_all.is_empty() => ("missing".to_string(), None),
            _ if good >= need => ("ok".to_string(), None),
            // Some good, not enough: "2 of 3", and why the others do not count.
            p if good > 0 => ("partial".to_string(), Some(format!("{good} of {need}{}", p.map(|(_, why)| format!("; {why}")).unwrap_or_default()))),
            Some((s, why)) => (s.to_string(), Some(if need > 1 { format!("0 of {need}; {why}") } else { why })),
            None => ("partial".to_string(), Some(format!("{good} of {need}"))),
        };
        options.truncate(8.max(need));
        items.push(ItemCheck { item: it.clone(), state, problem: problem_text, chosen: chosen_all.first().cloned(), chosen_all, good, picked_by_user, options });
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

    fn statements_pack(count: u32, holder: Option<&str>) -> Pack {
        let mut it = item("bank", "Bank statements", &["bank_statement"], None, None, Some(90), false, "");
        it.count = count;
        Pack { id: String::new(), name: "Loan".into(), description: String::new(), items: vec![it], builtin: false, updated_at: String::new(), holder: holder.map(String::from), icon: String::new(), tone: String::new() }
    }

    fn statement(v: &Vault, title: &str, days_ago: i64, holder: Option<&str>) -> String {
        let id = crate::docs::insert_for_test(v, title, "bank_statement");
        let date = (crate::today() - time::Duration::days(days_ago)).to_string();
        apply(v, &Actor::User, Change::UpdateDoc { id: id.clone(), patch: DocPatch { issue_date: Some(date), holder: holder.map(String::from), ..Default::default() } }).unwrap();
        id
    }

    #[test]
    fn count_picks_the_best_n_and_says_partial_when_short() {
        let (_d, v) = crate::vault::test_vault();
        let a = statement(&v, "March", 10, None);
        let b = statement(&v, "February", 40, None);
        let c = statement(&v, "Old", 400, None);
        // Two good of three: partial, both good ones first, the old one fills the third place.
        let i = preview(&v, statements_pack(3, None)).unwrap().items.remove(0);
        assert_eq!(i.state, "partial");
        assert_eq!(i.good, 2);
        assert!(i.problem.as_deref().unwrap().starts_with("2 of 3"), "{:?}", i.problem);
        assert_eq!(i.chosen_all.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), [a.as_str(), b.as_str(), c.as_str()]);
        assert_eq!(i.chosen.unwrap().id, a);
        // Two needed: the two freshest, ready.
        let i = preview(&v, statements_pack(2, None)).unwrap().items.remove(0);
        assert_eq!((i.state.as_str(), i.chosen_all.len(), i.good), ("ok", 2, 2));
        // Fewer documents than needed, all good: still partial.
        let i = preview(&v, statements_pack(5, None)).unwrap().items.remove(0);
        assert_eq!((i.state.as_str(), i.problem.as_deref()), ("partial", Some("2 of 5; 400 days old; 90 days or newer needed")));
        // One needed: unchanged from before count.
        let p = preview(&v, statements_pack(1, None)).unwrap();
        assert_eq!((p.items[0].state.as_str(), p.items[0].chosen_all.len()), ("ok", 1));
        assert!(p.ready);
    }

    #[test]
    fn saved_count_exports_every_picked_document_in_order() {
        let (_d, v) = crate::vault::test_vault();
        let a = statement(&v, "March", 10, None);
        let b = statement(&v, "February", 40, None);
        let id = save(&v, statements_pack(2, None)).unwrap();
        let docs = crate::export::pack_docs(&v, &id).unwrap();
        assert_eq!(docs, vec![(a, "Bank statements (1)".to_string()), (b, "Bank statements (2)".to_string())]);
    }

    #[test]
    fn holder_keeps_only_that_persons_documents() {
        let (_d, v) = crate::vault::test_vault();
        let jane = statement(&v, "Jane's", 30, Some("Jane Marie Sample"));
        let _john = statement(&v, "John's", 5, Some("John Sample"));
        let none = statement(&v, "Nobody's", 1, None);
        for name in ["jane marie sample", "SAMPLE, Jane Marie", "Jane Sample", "sample jane"] {
            let i = preview(&v, statements_pack(1, Some(name))).unwrap().items.remove(0);
            assert_eq!(i.chosen.map(|d| d.id), Some(jane.clone()), "{name}");
            assert_eq!(i.options.len(), 1, "{name}");
        }
        // One word is too loose to stand for a longer name; another person is not picked.
        assert_eq!(preview(&v, statements_pack(1, Some("Jane"))).unwrap().items[0].state, "missing");
        assert_eq!(preview(&v, statements_pack(1, Some("Jane Doe"))).unwrap().items[0].state, "missing");
        // No holder: everyone's documents, the freshest first.
        assert_eq!(preview(&v, statements_pack(1, None)).unwrap().items[0].chosen.as_ref().unwrap().id, none);
        // Saved and read back, the holder and look stay; "  " is no holder.
        let mut p = statements_pack(1, Some(" Jane Sample "));
        (p.icon, p.tone) = ("plane".into(), "blue".into());
        let id = save(&v, p).unwrap();
        let back = list(&v).unwrap().into_iter().find(|p| p.id == id).unwrap();
        assert_eq!((back.holder.as_deref(), back.icon.as_str(), back.tone.as_str()), (Some("Jane Sample"), "plane", "blue"));
        assert_eq!(check(&v, &id, None).unwrap().items[0].chosen.as_ref().map(|d| d.id.clone()), Some(jane));
        let id2 = save(&v, statements_pack(1, Some("  "))).unwrap();
        assert_eq!(list(&v).unwrap().into_iter().find(|p| p.id == id2).unwrap().holder, None);
    }

    #[test]
    fn old_pack_json_loads_with_defaults() {
        let items = r#"[{"id":"id","label":"Photo ID","types":["passport"],"proves":null,"tags_any":[],"country":null,"min_valid_days":0,"max_age_days":null,"optional":false,"note":""}]"#;
        let parsed: Vec<PackItem> = serde_json::from_str(items).unwrap();
        assert_eq!((parsed[0].count, parsed[0].words_any.len()), (1, 0));
        let pack: Pack = serde_json::from_str(&format!(r#"{{"id":"x","name":"Old","items":{items}}}"#)).unwrap();
        assert_eq!((pack.holder, pack.icon.as_str(), pack.tone.as_str(), pack.items[0].count), (None, "", "", 1));
        // A row written before the new columns (defaults) reads back; a built-in gets its look.
        let (_d, v) = crate::vault::test_vault();
        v.conn().unwrap().execute("INSERT INTO packs(id, name, items_json, updated_at) VALUES ('old', 'Old', ?1, 'x')", [items]).unwrap();
        v.conn().unwrap().execute("UPDATE packs SET icon = '', tone = '' WHERE id = 'visa'", []).unwrap();
        let all = list(&v).unwrap();
        let old = all.iter().find(|p| p.id == "old").unwrap();
        assert_eq!((old.items[0].count, old.holder.clone(), old.icon.as_str()), (1, None, ""));
        assert_eq!(all.iter().find(|p| p.id == "visa").unwrap().icon, "plane");
    }

    #[test]
    fn preview_uses_the_saved_picks_and_clean_ids() {
        let (_d, v) = crate::vault::test_vault();
        let a = statement(&v, "March", 10, None);
        let b = statement(&v, "February", 40, None);
        let id = save(&v, statements_pack(1, None)).unwrap();
        let mut p = list(&v).unwrap().into_iter().find(|p| p.id == id).unwrap();
        pick(&v, &id, &p.items[0].id, Some(&b)).unwrap();
        let i = preview(&v, p.clone()).unwrap().items.remove(0);
        assert_eq!((i.chosen.unwrap().id, i.picked_by_user), (b.clone(), true));
        // With count 2 the pick comes first, then the best other.
        p.items[0].count = 2;
        let i = preview(&v, p.clone()).unwrap().items.remove(0);
        assert_eq!(i.chosen_all.iter().map(|d| d.id.clone()).collect::<Vec<_>>(), [b, a]);
        // A duplicated item (same id) gets its own id.
        p.items.push(p.items[0].clone());
        let c = preview(&v, p).unwrap();
        assert_ne!(c.items[0].item.id, c.items[1].item.id);
    }
}
