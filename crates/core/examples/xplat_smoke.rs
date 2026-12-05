//! Smoke test of reading on this OS: a new vault, a fixtures folder as its source, one sweep (with
//! the AI when Ollama runs), then per file its Inbox state and what reading it gives: letters,
//! Thai share and whether a thumbnail was made.
//!
//!   node scripts/fixtures/make.mjs
//!   cargo run --release -p dossier-core --example xplat_smoke -- tmp/fixtures
//!
//! Exits non-zero unless a JPEG has OCR text, a PDF has a thumbnail and a Thai image has Thai text.
use std::sync::Arc;
use std::time::{Duration, Instant};

use dossier_core::jobs::Jobs;
use dossier_core::{Vault, inbox, platform};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let src = std::env::args().nth(1).unwrap_or_else(|| "tmp/fixtures".into());
    let src = std::fs::canonicalize(src)?.display().to_string().trim_start_matches(r"\\?\").to_string();
    println!("OCR languages: {:?}; pdfium: {}", platform::ocr_languages(), platform::pdfium_available());
    let dir = std::env::temp_dir().join(format!("dossier-smoke-{}", std::process::id()));
    let (vault, _) = Vault::create(&dir, "Smoke", "smoke test passphrase")?;
    let vault = Arc::new(vault);
    dossier_core::change::apply(&vault, &dossier_core::change::Actor::User, dossier_core::change::Change::AddSource { path: src })?;
    let start = Instant::now();
    let jobs = Jobs::start(vault.clone(), Arc::new(|_| {}));
    jobs.sweep_now();
    std::thread::sleep(Duration::from_millis(500));
    while !(jobs.progress().phase == "idle" && inbox::counts(&vault)?.queued == 0 && start.elapsed() > Duration::from_secs(2)) {
        std::thread::sleep(Duration::from_millis(300));
    }
    jobs.stop();
    let (mut jpeg_text, mut pdf_thumb, mut thai) = (false, false, false);
    println!("{:<44} {:<9} {:>7} {:>5} {:>5}", "file", "state", "letters", "thai", "thumb");
    for state in ["pending", "not_doc", "duplicate", "error"] {
        for c in inbox::list(&vault, state, 1000)? {
            let ex = dossier_core::extract::extract(&std::fs::read(&c.path)?, &c.ext);
            let (text, thumb) = ex.as_ref().map(|e| (e.text.clone(), e.thumb.is_some())).unwrap_or_default();
            let letters = text.chars().filter(|ch| ch.is_alphanumeric()).count();
            let share = platform::thai_share(&text);
            jpeg_text |= c.ext == "jpg" && letters > 100;
            pdf_thumb |= c.ext == "pdf" && thumb;
            thai |= share > 0.3 && c.ext != "pdf";
            println!("{:<44} {:<9} {:>7} {:>5.2} {:>5}", c.file_name.chars().take(43).collect::<String>(), c.state, letters, share, thumb);
            if let Some(r) = &c.reason {
                println!("    reason: {r}");
            }
        }
    }
    println!("{:.1} s; JPEG has OCR text: {jpeg_text}; PDF has a thumbnail: {pdf_thumb}; Thai image has Thai text: {thai}", start.elapsed().as_secs_f64());
    drop(vault);
    let _ = std::fs::remove_dir_all(&dir);
    if !(jpeg_text && pdf_thumb && thai) {
        std::process::exit(1);
    }
    Ok(())
}
