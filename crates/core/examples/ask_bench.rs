//! Import the fixtures, let the local AI file them, then ask questions with the assistant.
//!   cargo run -p dossier-core --example ask_bench -- tmp/fixtures
use std::sync::Arc;
use std::time::{Duration, Instant};

use dossier_core::ai::{Ai, AiConfig};
use dossier_core::change::Actor;
use dossier_core::jobs::Jobs;
use dossier_core::Vault;

const QUESTIONS: &[&str] = &[
    "When does my passport expire?",
    "Find my newest proof of address",
    "Am I ready for a visa application?",
    "What is the number on my Thai ID card?",
    "Which documents are expired or expire within 3 months?",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fixtures = std::env::args().nth(1).unwrap_or_else(|| "tmp/fixtures".into());
    let dir = std::env::temp_dir().join(format!("dossier-ask-{}", std::process::id()));
    let (vault, _) = Vault::create(&dir, "Ask", "benchmark passphrase")?;
    let vault = Arc::new(vault);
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
        if pending == 0 {
            break;
        }
    }
    jobs.stop();
    println!("filed {} documents in {:.1} s\n", vault.info()?.documents, t.elapsed().as_secs_f64());
    let ai = Ai::new(AiConfig::default())?;
    for q in QUESTIONS {
        let t = Instant::now();
        match dossier_core::assistant::ask(&vault, &ai, q) {
            Ok(a) => println!(
                "Q: {q}  ({:.1} s, tools: {})\nA: {}\n   docs: {}\n",
                t.elapsed().as_secs_f64(),
                a.steps.join(" ; "),
                a.answer.replace('\n', "\n   "),
                a.docs.iter().map(|d| d.title.as_str()).collect::<Vec<_>>().join(" | ")
            ),
            Err(e) => println!("Q: {q}\nERROR {e}\n"),
        }
    }
    drop(vault);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
