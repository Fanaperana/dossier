//! The built-in AI's models from the command line (the same code as the app's Settings).
//!
//!   cargo run --release -p dossier-core --example models -- list
//!   cargo run --release -p dossier-core --example models -- download qwen3-vl-8b-instruct
//!   cargo run --release -p dossier-core --example models -- import <file.gguf>   (copy + check)
//!   cargo run --release -p dossier-core --example models -- link <file.gguf>     (check, use in place)
//!   cargo run --release -p dossier-core --example models -- delete <id>
//!
//! Models go to the app's folder (`<local data>/io.sparsecore.dossier/models`) or `DOSSIER_MODELS_DIR`.
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use dossier_core::ai::models;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let no = AtomicBool::new(false);
    let gb = |b: u64| b as f64 / 1e9;
    match args.first().map(String::as_str) {
        Some("download") => {
            let id = args.get(1).ok_or("which model?")?;
            let t = Instant::now();
            let mut last = Instant::now();
            models::download(id, &no, &mut |have, total| {
                if last.elapsed().as_secs() >= 5 {
                    last = Instant::now();
                    let s = t.elapsed().as_secs_f64();
                    println!("{id}: {:.2}/{:.2} GB ({:.0} MB/s)", gb(have), gb(total), have as f64 / 1e6 / s.max(0.1));
                }
            })?;
            println!("{id}: downloaded and checked in {:.0} s", t.elapsed().as_secs_f64());
        }
        Some(op @ ("import" | "link")) => {
            let p = args.get(1).ok_or("which file?")?;
            let t = Instant::now();
            let id = if op == "link" { models::link(Path::new(p), &no)? } else { models::import(Path::new(p), &no)? };
            println!("{op}ed {p} as {id} in {:.0} s", t.elapsed().as_secs_f64());
        }
        Some("delete") => models::delete(args.get(1).ok_or("which model?")?)?,
        _ => {}
    }
    println!("models folder: {}", models::dir().display());
    println!("helper: {}", dossier_core::ai::builtin::helper_path().map(|p| p.display().to_string()).unwrap_or_else(|| "not found".into()));
    for m in models::list() {
        println!("{:<24} {:<16} {:>6.2} GB  {}{}", m.id, m.roles.join(","), gb(m.size), if m.installed { "installed" } else { "-" }, if m.linked { " (linked)" } else { "" });
    }
    Ok(())
}
