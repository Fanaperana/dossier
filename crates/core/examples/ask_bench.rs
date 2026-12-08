//! Import the fixtures, let the local AI file them, then ask the assistant questions with known
//! answers. Prints each answer, whether it holds the expected facts, and seconds per question.
//!
//!   cargo run --release -p dossier-core --example ask_bench -- tmp/fixtures
//!   cargo run --release -p dossier-core --example ask_bench -- tmp/fixtures --backend builtin --brains qwen3-vl-8b-instruct,qwen3.5-4b,qwen3.6-35b-a3b
//!
//! `--backend` (builtin | ollama, default: automatic) files the documents and answers;
//! `--brains` (built-in only) compares brain models on the same filed vault; `--evals` the
//! question file (default `evals/ask.jsonl`). For each brain it also times the swap between the
//! vision model and the brain (one model in GPU memory at a time).
use std::sync::Arc;
use std::time::{Duration, Instant};

use dossier_core::Vault;
use dossier_core::ai::{Ai, AiConfig, Role};
use dossier_core::change::{Actor, Change, apply};
use dossier_core::jobs::Jobs;

/// A question (`evals/ask.jsonl`): `q`, `kind` (facts, dates, thai, expires, multi) and
/// `expect`, groups that must all match (one of each group's strings, lower case, in the
/// answer). Strings starting with `#` are digits only (spaces and separators removed).
#[derive(serde::Deserialize)]
struct Question {
    q: String,
    kind: String,
    expect: Vec<Vec<String>>,
}

fn holds(answer: &str, groups: &[Vec<String>]) -> bool {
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
    let evals = opt("--evals").unwrap_or_else(|| "evals/ask.jsonl".into());
    let questions: Vec<Question> = std::fs::read_to_string(&evals)?.lines().filter(|l| !l.trim().is_empty()).map(serde_json::from_str).collect::<Result<_, _>>()?;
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
        // Swap cost: with the vision model loaded, time the brain's first call, then the
        // vision model's (one model in GPU memory at a time; 0 when the brain is the vision model).
        let say = |role| ai.complete(role, &[serde_json::json!({ "role": "user", "content": "Say OK." })], None, None, 4, 0.0).map(|_| ());
        let _ = say(Role::Vision);
        let t = Instant::now();
        let _ = say(Role::Brain);
        let to_brain = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let _ = say(Role::Vision);
        let to_vision = t.elapsed().as_secs_f64();
        let _ = say(Role::Brain);
        println!("== brain {label} (switch vision -> brain {to_brain:.1} s, brain -> vision {to_vision:.1} s)");
        let (mut right, mut secs) = (0, 0.0);
        let mut by_kind: std::collections::BTreeMap<String, (i32, i32)> = Default::default();
        for Question { q, kind, expect } in &questions {
            let t = Instant::now();
            let r = dossier_core::assistant::ask(&vault, &ai, q);
            let s = t.elapsed().as_secs_f64();
            secs += s;
            let k = by_kind.entry(kind.clone()).or_default();
            k.1 += 1;
            match r {
                Ok(a) => {
                    let ok = holds(&a.answer, expect);
                    right += ok as i32;
                    k.0 += ok as i32;
                    println!(
                        "{} [{kind}] Q: {q}  ({s:.1} s, tools: {})\nA: {}\n   docs: {}\n",
                        if ok { "OK  " } else { "MISS" },
                        a.steps.join(" ; "),
                        a.answer.replace('\n', "\n   "),
                        a.docs.iter().map(|d| d.title.as_str()).collect::<Vec<_>>().join(" | ")
                    );
                }
                Err(e) => println!("MISS [{kind}] Q: {q}\nERROR {e}\n"),
            }
        }
        let kinds = by_kind.iter().map(|(k, (r, n))| format!("{k} {r}/{n}")).collect::<Vec<_>>().join(", ");
        summary.push((label, right, secs / questions.len().max(1) as f64, to_brain, to_vision, kinds));
    }
    println!("{:<32} {:>8} {:>10} {:>12} {:>12}  by kind", "brain", "right", "s/question", "to brain s", "to vision s");
    for (label, right, s, tb, tv, kinds) in summary {
        println!("{:<32} {:>5}/{:<2} {:>10.1} {:>12.1} {:>12.1}  {kinds}", label, right, questions.len(), s, tb, tv);
    }
    drop(vault);
    dossier_core::ai::builtin::stop();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
