//! Search quality: hit@1 and MRR of `evals/search.jsonl` on the fixtures, for keyword-only
//! search and for hybrid search with each embedding model, plus the embedding alone.
//!
//!   node scripts/fixtures/make.mjs
//!   cargo run --release -p dossier-core --example search_eval -- tmp/fixtures [--embed builtin,ollama] [--file-with builtin|ollama]
//!
//! The documents are filed once (by `--file-with`, default: the automatic backend), so every
//! embedding model ranks the same titles, types and tags. Each query lists the file names
//! that count as a right answer. hit@1: the first result is one of them. MRR: 1/rank of the
//! first right one (0 when none is found).
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dossier_core::Vault;
use dossier_core::ai::{Ai, AiConfig};
use dossier_core::change::{Actor, Change, apply};
use dossier_core::jobs::Jobs;
use serde_json::Value;

/// One query's result: right at rank 1, reciprocal rank, the first result's file name.
type Scored = (bool, f64, String);

fn cfg(backend: &str) -> AiConfig {
    AiConfig { backend: (backend != "auto").then(|| backend.to_string()), ..Default::default() }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let fixtures = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && (*i == 0 || !args[i - 1].starts_with("--"))).map(|(_, a)| a.clone()).unwrap_or_else(|| "tmp/fixtures".into());
    let evals = opt("--evals").unwrap_or_else(|| "evals/search.jsonl".into());
    let embeds: Vec<String> = opt("--embed").unwrap_or_else(|| "builtin,ollama".into()).split(',').map(String::from).collect();
    let file_with = opt("--file-with").unwrap_or_else(|| "auto".into());
    let queries: Vec<Value> = std::fs::read_to_string(&evals)?.lines().filter(|l| !l.trim().is_empty()).map(serde_json::from_str).collect::<Result<_, _>>()?;

    let dir = std::env::temp_dir().join(format!("dossier-search-eval-{}", std::process::id()));
    let (vault, _) = Vault::create(&dir, "Search eval", "benchmark passphrase")?;
    let vault = Arc::new(vault);
    apply(&vault, &Actor::User, Change::SetSetting { key: "ai".into(), value: serde_json::to_string(&cfg(&file_with))? })?;
    for e in walkdir::WalkDir::new(&fixtures).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "truth.json" || name.starts_with("IMG_2041") || name.starts_with("Screenshot") {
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
    let filer = Ai::new(cfg(&file_with))?;
    println!("filed {} documents with {} in {:.0} s", vault.info()?.documents, filer.backend().as_str(), t.elapsed().as_secs_f64());

    let names: HashMap<String, String> = {
        let conn = vault.conn()?;
        let mut st = conn.prepare("SELECT id, file_name FROM documents")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?
    };
    let ids: Vec<String> = names.keys().cloned().collect();
    let score = |ranked: &[String], expect: &[&str]| -> Scored {
        let pos = ranked.iter().position(|id| names.get(id).is_some_and(|n| expect.contains(&n.as_str())));
        let top: String = ranked.first().and_then(|id| names.get(id)).cloned().unwrap_or_else(|| "-".into());
        (pos == Some(0), pos.map_or(0.0, |p| 1.0 / (p + 1) as f64), top)
    };

    // (label, per-query (hit, rr, top))
    let mut runs: Vec<(String, Vec<Scored>)> = Vec::new();
    let kw: Vec<_> = queries.iter().map(|q| score(&dossier_core::search::search(&vault, q["q"].as_str().unwrap_or_default(), None).unwrap_or_default(), &expect(q))).collect();
    runs.push(("keywords only".into(), kw));
    for e in &embeds {
        let ai = Ai::new(cfg(e))?;
        if ai.backend().as_str() != e || !ai.status().embed_ready {
            println!("{e}: no embedding model ready ({}), skipped", ai.status().error.unwrap_or_default());
            continue;
        }
        let t = Instant::now();
        let mut ok = true;
        for id in &ids {
            if let Err(err) = dossier_core::jobs::embed_doc(&vault, &ai, id) {
                println!("{e}: embedding failed ({err}), skipped");
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        let per_doc = t.elapsed().as_secs_f64() / ids.len().max(1) as f64;
        let t = Instant::now();
        let hybrid: Vec<_> = queries.iter().map(|q| score(&dossier_core::search::search(&vault, q["q"].as_str().unwrap_or_default(), Some(&ai)).unwrap_or_default(), &expect(q))).collect();
        let per_query = t.elapsed().as_secs_f64() / queries.len().max(1) as f64;
        let alone: Vec<_> = queries
            .iter()
            .map(|q| {
                let qv = ai.embed(q["q"].as_str().unwrap_or_default(), true).unwrap_or_default();
                score(&dossier_core::search::semantic(&vault, &qv, 50, (-1.0, 2.0)).unwrap_or_default(), &expect(q))
            })
            .collect();
        println!("{e}: {} ({:.2} s per document embedded, {:.2} s per hybrid query)", ai.embed_key(), per_doc, per_query);
        runs.push((format!("hybrid + {}", ai.embed_key()), hybrid));
        runs.push((format!("{} alone", ai.embed_key()), alone));
    }

    println!();
    print!("{:<40}", "query");
    for (label, _) in &runs {
        print!(" | {:<24}", label.chars().take(24).collect::<String>());
    }
    println!();
    for (i, q) in queries.iter().enumerate() {
        print!("{:<40}", q["q"].as_str().unwrap_or_default().chars().take(40).collect::<String>());
        for (_, r) in &runs {
            let (hit, rr, top) = &r[i];
            print!(" | {} {:.2} {:<17}", if *hit { "ok" } else { "--" }, rr, top.chars().take(17).collect::<String>());
        }
        println!();
    }
    println!();
    println!("{:<48} {:>6} {:>6}", "run", "hit@1", "MRR");
    for (label, r) in &runs {
        let n = r.len().max(1) as f64;
        println!("{:<48} {:>5.0}% {:>6.3}", label, 100.0 * r.iter().filter(|x| x.0).count() as f64 / n, r.iter().map(|x| x.1).sum::<f64>() / n);
    }
    drop(vault);
    dossier_core::ai::builtin::stop();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

fn expect(q: &Value) -> Vec<&str> {
    q["expect"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}
