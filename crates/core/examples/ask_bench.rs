//! Import the fixtures, let the local AI file them, then ask the assistant questions with known
//! answers. Prints each answer, whether it holds the expected facts, and seconds per question.
//!
//!   cargo run --release -p dossier-core --example ask_bench -- tmp/fixtures
//!   cargo run --release -p dossier-core --example ask_bench -- tmp/fixtures --backend builtin --brains qwen3-vl-8b-instruct,qwen3.5-4b,qwen3.6-35b-a3b
//!
//! `--backend` (builtin | ollama, default: automatic) files the documents and answers;
//! `--brains` (built-in only) compares brain models on the same filed vault.
use std::sync::Arc;
use std::time::{Duration, Instant};

use dossier_core::Vault;
use dossier_core::ai::{Ai, AiConfig};
use dossier_core::change::{Actor, Change, apply};
use dossier_core::jobs::Jobs;

/// A question and its checks: every group must match (one of its strings, lower case, in the
/// answer). Strings starting with `#` are digits only (spaces and separators removed).
const QUESTIONS: &[(&str, &[&[&str]])] = &[
    ("When does my passport expire?", &[&["2031"], &["03-14", "march 14", "14 march", "mar 14", "14 mar", "14/03", "03/14"]]),
    ("Find my newest proof of address", &[&["pg&e", "pacific gas", "electric"]]),
    ("What is the number on my Thai ID card?", &[&["#1234567890123"]]),
    ("Which documents are expired or expire within 3 months?", &[&["2019", "z98765432", "old passport", "expired passport", "passport (expired", "passport - expired"], &["driver", "licen", "d1234567"]]),
    ("What is my US passport number?", &[&["a12345678"]]),
    ("How much is my latest electricity bill?", &[&["129.46"]]),
    ("Who is my employer and what is my salary?", &[&["acme"], &["#84250"]]),
    ("When does my driving licence expire?", &[&["2026"], &["12-20", "december 20", "20 december", "dec 20", "20 dec", "12/20"]]),
    ("How much federal income tax was withheld on my W-2?", &[&["#1193218"]]),
    ("Am I ready for a visa application?", &[&["passport"]]),
];

fn holds(answer: &str, groups: &[&[&str]]) -> bool {
    let low = answer.to_lowercase();
    let digits: String = low.chars().filter(char::is_ascii_digit).collect();
    groups.iter().all(|g| g.iter().any(|s| match s.strip_prefix('#') { Some(d) => digits.contains(d), None => low.contains(s) }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let fixtures = args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or_else(|| "tmp/fixtures".into());
    let backend = opt("--backend");
    let base = AiConfig { backend: backend.clone(), ..Default::default() };
    let brains: Vec<Option<String>> = match opt("--brains") {
        Some(b) => b.split(',').map(|s| Some(s.to_string())).collect(),
        None => vec![None],
    };

    let dir = std::env::temp_dir().join(format!("dossier-ask-{}", std::process::id()));
    let (vault, _) = Vault::create(&dir, "Ask", "benchmark passphrase")?;
    let vault = Arc::new(vault);
    apply(&vault, &Actor::User, Change::SetSetting { key: "ai".into(), value: serde_json::to_string(&base)? })?;
    for e in walkdir::WalkDir::new(&fixtures).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "truth.json" || name.ends_with(".exe") || name == "icon.png" || name.starts_with("IMG_2041") || name.starts_with("Screenshot") {
            continue;
        }
        let _ = dossier_core::files::import_bytes(&vault, &Actor::User, &name, std::fs::read(e.path())?, None);
    }
    let t = Instant::now();
    let jobs = Jobs::start(vault.clone(), Arc::new(|_| {}));
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let pending: i64 = vault.conn()?.query_row("SELECT count(*) FROM documents WHERE ai_state = 'pending' OR embedding IS NULL", [], |r| r.get(0))?;
        if pending == 0 || t.elapsed() > Duration::from_secs(1800) {
            break;
        }
    }
    jobs.stop();
    println!("filed {} documents with {} in {:.1} s\n", vault.info()?.documents, Ai::new(base.clone())?.backend().as_str(), t.elapsed().as_secs_f64());

    let mut summary = Vec::new();
    for brain in &brains {
        let cfg = match brain {
            Some(b) => AiConfig { brain_id: b.clone(), ..base.clone() },
            None => base.clone(),
        };
        let ai = Ai::new(cfg)?;
        let label = brain.clone().unwrap_or_else(|| format!("{} default", ai.backend().as_str()));
        // Load the brain first, so the times below are per question, not model loading.
        let t = Instant::now();
        let _ = ai.chat(&[serde_json::json!({ "role": "user", "content": "Say OK." })], None, None, 4);
        println!("== brain {label} (loaded in {:.1} s)", t.elapsed().as_secs_f64());
        let (mut right, mut secs) = (0, 0.0);
        for (q, groups) in QUESTIONS {
            let t = Instant::now();
            let r = dossier_core::assistant::ask(&vault, &ai, q);
            let s = t.elapsed().as_secs_f64();
            secs += s;
            match r {
                Ok(a) => {
                    let ok = holds(&a.answer, groups);
                    right += ok as i32;
                    println!(
                        "{} Q: {q}  ({s:.1} s, tools: {})\nA: {}\n   docs: {}\n",
                        if ok { "OK  " } else { "MISS" },
                        a.steps.join(" ; "),
                        a.answer.replace('\n', "\n   "),
                        a.docs.iter().map(|d| d.title.as_str()).collect::<Vec<_>>().join(" | ")
                    );
                }
                Err(e) => println!("MISS Q: {q}\nERROR {e}\n"),
            }
        }
        summary.push((label, right, secs / QUESTIONS.len() as f64));
    }
    println!("{:<32} {:>8} {:>10}", "brain", "right", "s/question");
    for (label, right, s) in summary {
        println!("{:<32} {:>5}/{:<2} {:>10.1}", label, right, QUESTIONS.len(), s);
    }
    drop(vault);
    dossier_core::ai::builtin::stop();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
