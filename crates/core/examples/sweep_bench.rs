//! Measure the sweep → OCR → AI pipeline on a fixtures folder with `truth.json`.
//!
//!   node scripts/fixtures/make.mjs
//!   cargo run --release -p dossier-core --example sweep_bench -- tmp/fixtures
//!
//! Prints one row per file and the share of documents with the right type, country and expiry.
//! `doc_type` in truth.json is one type or a list of accepted types. Files with
//! `"group": "grounding"` (no printed expiry or country: the AI must not invent one) are scored
//! on their own line, so the main score stays comparable with earlier runs.
//! `--by-folder` also prints the same shares and the reading time per file for each top folder
//! (for `tmp/fixtures-photos`, one folder per kind of photo damage).
//! `--backend builtin|ollama` picks the AI (default: the automatic choice, see `ai::resolve_backend`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dossier_core::jobs::Jobs;
use dossier_core::{Vault, inbox};
use serde_json::Value;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let by_folder = args.iter().any(|a| a == "--by-folder");
    let backend = args.iter().position(|a| a == "--backend").and_then(|i| args.get(i + 1)).cloned();
    let fixtures = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--backend")).map(|(_, a)| a.clone()).unwrap_or_else(|| "tmp/fixtures".into());
    let fixtures = std::fs::canonicalize(&fixtures)?;
    let root = fixtures.display().to_string().trim_start_matches(r"\\?\").to_string();
    let truth: BTreeMap<String, Value> = serde_json::from_str(&std::fs::read_to_string(fixtures.join("truth.json"))?)?;

    let dir = std::env::temp_dir().join(format!("dossier-bench-{}", std::process::id()));
    let (vault, _) = Vault::create(&dir, "Bench", "benchmark passphrase")?;
    let vault = Arc::new(vault);
    let ai_cfg = dossier_core::ai::AiConfig { backend, ..Default::default() };
    println!("AI: {}", dossier_core::ai::Ai::new(ai_cfg.clone())?.backend().as_str());
    dossier_core::change::apply(&vault, &dossier_core::change::Actor::User, dossier_core::change::Change::SetSetting { key: "ai".into(), value: serde_json::to_string(&ai_cfg)? })?;
    dossier_core::change::apply(&vault, &dossier_core::change::Actor::User, dossier_core::change::Change::AddSource { path: root.clone() })?;

    let start = Instant::now();
    // Time per file: from the moment the worker names a file until it names the next one (or goes idle).
    type Timing = (Option<(String, Instant)>, BTreeMap<String, f64>);
    let timing: Arc<Mutex<Timing>> = Arc::default();
    let t2 = timing.clone();
    let jobs = Jobs::start(
        vault.clone(),
        Arc::new(move |ev| {
            let dossier_core::jobs::Event::Progress(p) = ev else { return };
            let Ok(mut t) = t2.lock() else { return };
            let now = p.current.clone().filter(|_| p.phase == "reading" || p.phase == "understanding");
            if t.0.as_ref().map(|c| &c.0) != now.as_ref() {
                if let Some((name, at)) = t.0.take() {
                    t.1.insert(name, at.elapsed().as_secs_f64());
                }
                t.0 = now.map(|n| (n, Instant::now()));
            }
        }),
    );
    jobs.sweep_now();
    // Wait until the worker has swept and the queue is empty.
    std::thread::sleep(Duration::from_millis(500));
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let p = jobs.progress();
        let c = inbox::counts(&vault)?;
        if p.phase == "idle" && c.queued == 0 && start.elapsed() > Duration::from_secs(2) {
            break;
        }
    }
    let total = start.elapsed();
    let last_error = jobs.progress().last_error;
    jobs.stop();

    let mut rows = Vec::new();
    for state in ["pending", "not_doc", "duplicate", "error"] {
        rows.extend(inbox::list(&vault, state, 1000)?);
    }
    let (mut docs, mut ty, mut co, mut ex, mut junk_ok, mut junk, mut all3) = (0, 0, 0, 0, 0, 0, 0);
    let (mut g_docs, mut g_ok) = (0, 0);
    // folder -> ([docs, type, country, expiry, all three], seconds)
    let mut folders: BTreeMap<String, ([i32; 5], f64)> = BTreeMap::new();
    let times = timing.lock().map(|t| t.1.clone()).unwrap_or_default();
    let mut dup_found = false;
    println!("{:<48} {:<10} {:<24} {:<4} {:<11} verdict", "file", "state", "type", "cty", "expiry");
    for c in &rows {
        let rel = c.path.trim_start_matches(&root).trim_start_matches(['\\', '/']).replace('\\', "/");
        let Some(t) = truth.get(&rel) else { continue };
        let g = c.guess.clone().unwrap_or_default();
        let verdict = if t.get("twin").is_some() && c.state == "duplicate" {
            dup_found = true;
            "ok (duplicate of its twin)".to_string()
        } else if t["doc_type"].is_null() {
            junk += 1;
            if c.state == "not_doc" {
                junk_ok += 1;
                "ok (skipped)".into()
            } else {
                "MISS: junk kept".into()
            }
        } else if t["group"] == "grounding" {
            g_docs += 1;
            let types: Vec<&str> = t["doc_type"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            // Scored: kept as a document, and no invented expiry or country. The type is shown, not scored.
            let kept = c.state == "pending";
            let type_note = if types.is_empty() || types.contains(&g.doc_type.as_str()) { "" } else { " (type not in the expected list)" };
            let country_ok = g.country.as_deref() == t["country"].as_str();
            let expiry_ok = g.expiry_date.as_deref() == t["expiry"].as_str();
            let miss: Vec<&str> = [(!kept).then_some("kept"), (!country_ok).then_some("country"), (!expiry_ok).then_some("expiry")].into_iter().flatten().collect();
            g_ok += miss.is_empty() as i32;
            if miss.is_empty() { format!("ok (nothing invented){type_note}") } else { format!("MISS: {}{type_note}", miss.join(", ")) }
        } else {
            docs += 1;
            let type_ok = c.state == "pending" && g.doc_type == t["doc_type"].as_str().unwrap_or_default();
            let country_ok = g.country.as_deref() == t["country"].as_str();
            let expiry_ok = g.expiry_date.as_deref() == t["expiry"].as_str();
            ty += type_ok as i32;
            co += country_ok as i32;
            ex += expiry_ok as i32;
            let miss: Vec<&str> = [(!type_ok).then_some("type"), (!country_ok).then_some("country"), (!expiry_ok).then_some("expiry")].into_iter().flatten().collect();
            all3 += miss.is_empty() as i32;
            let folder = rel.split('/').next().unwrap_or_default().to_string();
            let f = folders.entry(folder).or_default();
            for (i, ok) in [true, type_ok, country_ok, expiry_ok, miss.is_empty()].into_iter().enumerate() {
                f.0[i] += ok as i32;
            }
            f.1 += times.get(&c.file_name).copied().unwrap_or_default();
            if miss.is_empty() { "ok".into() } else { format!("MISS: {}", miss.join(", ")) }
        };
        println!("{:<48} {:<10} {:<24} {:<4} {:<11} {}", rel.chars().take(47).collect::<String>(), c.state, g.doc_type, g.country.as_deref().unwrap_or("-"), g.expiry_date.as_deref().unwrap_or("-"), verdict);
        if let Some(r) = &c.reason
            && c.state == "error"
        {
            println!("    error: {r}");
        }
    }
    let pct = |n: i32, d: i32| if d == 0 { 0.0 } else { 100.0 * n as f64 / d as f64 };
    println!();
    println!("documents: {docs}  type {:.0}%  country {:.0}%  expiry {:.0}%  all three {:.0}%", pct(ty, docs), pct(co, docs), pct(ex, docs), pct(all3, docs));
    if by_folder {
        println!();
        println!("{:<12} {:>4} {:>6} {:>8} {:>7} {:>6} {:>8}", "folder", "docs", "type", "country", "expiry", "all3", "s/file");
        for (name, (n, secs)) in &folders {
            println!("{:<12} {:>4} {:>5.0}% {:>7.0}% {:>6.0}% {:>5.0}% {:>8.1}", name, n[0], pct(n[1], n[0]), pct(n[2], n[0]), pct(n[3], n[0]), pct(n[4], n[0]), secs / n[0].max(1) as f64);
        }
    }
    println!("junk skipped {junk_ok}/{junk}  duplicate found: {dup_found}");
    if let Some(e) = last_error {
        println!("last worker error: {e}");
    }
    if g_docs > 0 {
        println!("grounding (no invented expiry or country): {g_ok}/{g_docs}");
    }
    println!("total {:.1} s for {} files ({:.1} s per file, model load included)", total.as_secs_f64(), rows.len(), total.as_secs_f64() / rows.len().max(1) as f64);
    drop(vault);
    dossier_core::ai::builtin::stop();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
