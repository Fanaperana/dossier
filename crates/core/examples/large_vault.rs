//! A large vault: 5,000 fake text documents (varied types, dates, holders and tags; no AI),
//! made through the core API, and the times of what a user does with it.
//!
//!   cargo run --release -p dossier-core --example large_vault [-- --docs 5000] [--keep DIR | --open DIR]
//!
//! `--keep DIR` makes the vault in DIR and leaves it there; `--open DIR` skips the making and
//! measures that vault (for before/after numbers of an index change on the same data).
//!
//! Prints: create, unlock, keyword search p50/p95 over 50 queries, list and facets, pack checks,
//! backup and restore (time and size), and a second sweep of an unchanged 5,000-file source.
//! Everything is written to a temp folder and removed at the end (unless `--keep`).
use std::path::Path;
use std::time::{Duration, Instant};

use dossier_core::docs::{self, NewDoc};
use dossier_core::model::{DocFilter, Guess};
use dossier_core::{Vault, backup, packs, scan, search};

const PASS: &str = "large vault benchmark passphrase";
const TYPES: &[&str] = &["passport", "national_id", "drivers_license", "visa", "lease", "utility_bill", "bank_statement", "tax_form", "insurance", "certificate", "contract", "receipt", "payslip", "medical", "other"];
const COUNTRIES: &[&str] = &["US", "TH", "FR", "DE", "GB", "JP", "CA", "AU"];
const TAGS: &[&str] = &["home", "travel", "tax", "work", "health", "car", "family", "bank", "school", "rent", "insurance", "2025", "2026", "kids", "pets"];
const FIRST: &[&str] = &["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliet", "Kilo", "Lima"];
const LAST: &[&str] = &["Fakeholder", "Testperson", "Sampleton", "Mockley", "Dummy", "Placeholder"];
const WORDS: &[&str] = &["statement", "account", "balance", "amount", "due", "invoice", "policy", "coverage", "premium", "employer", "wages", "renewal", "address", "street", "city", "number", "issued", "valid", "until", "holder", "signature", "office", "reference", "period", "total"];

/// A small deterministic generator (no extra dependency, the same vault every run).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a>(&mut self, xs: &'a [&'a str]) -> &'a str {
        xs[(self.next() % xs.len() as u64) as usize]
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn date(r: &mut Rng, from: i32, years: u64) -> String {
    format!("{}-{:02}-{:02}", from + r.below(years) as i32, 1 + r.below(12), 1 + r.below(28))
}

fn body(r: &mut Rng, ty: &str, holder: &str, n: usize, words: usize) -> String {
    let mut s = format!("{} {} document {n} for {holder}. ", ty.replace('_', " ").to_uppercase(), r.pick(COUNTRIES));
    for _ in 0..words {
        s.push_str(r.pick(WORDS));
        s.push(' ');
        if r.below(9) == 0 {
            s.push_str(&format!("{} ", r.below(100_000)));
        }
    }
    s
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

fn dir_size(p: &Path) -> u64 {
    walkdir::WalkDir::new(p).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()).filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: usize = args.iter().position(|a| a == "--docs").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(5000);
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    let (keep, open) = (opt("--keep"), opt("--open"));
    let root = keep.clone().or(open.clone()).unwrap_or_else(|| std::env::temp_dir().join(format!("dossier-large-{}", std::process::id())));
    let dir = root.join("vault");
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    if open.is_none() {
    let _ = std::fs::remove_dir_all(&root);

    // 1. Create the vault and 5,000 documents through the core API.
    let t = Instant::now();
    let (v, _) = Vault::create(&dir, "Large", PASS)?;
    let created_vault = t.elapsed();
    let t = Instant::now();
    let mut blob_time = Duration::ZERO;
    for i in 0..n {
        let ty = r.pick(TYPES);
        let holder = format!("{} {}", r.pick(FIRST), r.pick(LAST));
        let words = 40 + r.below(400) as usize;
        let text = body(&mut r, ty, &holder, i, words);
        let ntags = r.below(4) as usize;
        let tags = (0..ntags).map(|_| r.pick(TAGS).to_string()).collect();
        let expires = matches!(ty, "passport" | "national_id" | "drivers_license" | "visa" | "insurance").then(|| date(&mut r, 2022, 10));
        let g = Guess {
            is_document: true,
            doc_type: ty.into(),
            title: format!("{} {} {i}", ty.replace('_', " "), holder),
            country: Some(r.pick(COUNTRIES).into()),
            holder: Some(holder.clone()),
            doc_number: Some(format!("N{:07}", r.below(10_000_000))),
            issue_date: Some(date(&mut r, 2015, 12)),
            expiry_date: expires,
            tags,
            summary: format!("Fake {ty} number {i}"),
            confidence: 0.9,
            source: "ai".into(),
            ..Default::default()
        };
        // The encrypted file write on its own (insert then finds it there), to split the time.
        let tb = Instant::now();
        v.blobs.put(text.as_bytes())?;
        blob_time += tb.elapsed();
        docs::insert(&v, NewDoc { file_name: format!("doc-{i:05}.txt"), ext: "txt".into(), mime: "text/plain".into(), bytes: text.clone().into_bytes(), thumb: None, view: None, pages: 1, text, source_path: None, guess: Some(g) })?;
    }
    let created_docs = t.elapsed();
    drop(v);
    println!("documents                 {n}");
    println!("create vault              {}", ms(created_vault));
    println!("add {n} documents        {:.1} s ({:.2} ms each)", created_docs.as_secs_f64(), created_docs.as_secs_f64() * 1000.0 / n as f64);
    println!("  of which encrypted file writes {:.1} s ({:.2} ms each)", blob_time.as_secs_f64(), blob_time.as_secs_f64() * 1000.0 / n as f64);
    println!("vault on disk             {:.1} MB", dir_size(&dir) as f64 / 1e6);
    }

    // 2. Unlock (Argon2id dominates; the index opens and checks its schema).
    let t = Instant::now();
    let v = Vault::unlock(&dir, PASS)?;
    println!("unlock                    {} (schema {} now)", ms(t.elapsed()), v.info()?.schema);
    let t = Instant::now();
    drop(v);
    let v = Vault::unlock(&dir, PASS)?;
    println!("unlock again              {} (drop + unlock)", ms(t.elapsed()));
    let t = Instant::now();
    let info = v.info()?;
    println!("vault info (card)         {} ({} documents)", ms(t.elapsed()), info.documents);

    // 3. Keyword search: 50 queries (words, holders, numbers, types, #tags), no AI.
    // Its own seed: the same 50 queries whether the vault was made in this run or not.
    let mut r = Rng(0x2545_F491_4F6C_DD1D);
    let mut queries: Vec<String> = Vec::new();
    for i in 0..50 {
        queries.push(match i % 5 {
            0 => r.pick(WORDS).to_string(),
            1 => r.pick(LAST).to_string(),
            2 => format!("{} {}", r.pick(FIRST), r.pick(LAST)),
            3 => format!("#{}", r.pick(TAGS)),
            _ => format!("{} {}", r.pick(TYPES).replace('_', " "), r.pick(WORDS)),
        });
    }
    let mut times = Vec::new();
    let mut hits = 0;
    for q in &queries {
        let t = Instant::now();
        let ids = search::search(&v, q, None)?;
        let f = DocFilter { only: Some(ids), ..Default::default() };
        hits += docs::list(&v, &f)?.len();
        times.push(t.elapsed());
    }
    times.sort();
    println!("keyword search + list     p50 {}, p95 {}, max {} ({} results on average)", ms(percentile(&times, 0.5)), ms(percentile(&times, 0.95)), ms(*times.last().unwrap()), hits / queries.len());

    // 4. The Documents screen: the full list and the facets.
    let t = Instant::now();
    let all = docs::list(&v, &DocFilter::default())?;
    let list_t = t.elapsed();
    let t = Instant::now();
    let f = docs::facets(&v)?;
    let facets_t = t.elapsed();
    println!("list all ({})            {}", all.len(), ms(list_t));
    println!("facets ({} total)        {}", f.total, ms(facets_t));
    let t = Instant::now();
    let tagged = docs::list(&v, &DocFilter { tag: Some("travel".into()), ..Default::default() })?;
    println!("list tag #travel ({})    {}", tagged.len(), ms(t.elapsed()));

    // 5. Every pack's check.
    let pk = packs::list(&v)?;
    let t = Instant::now();
    for p in &pk {
        packs::check(&v, &p.id, None)?;
    }
    let pt = t.elapsed();
    println!("pack checks ({})          {} total, {} each", pk.len(), ms(pt), ms(pt / pk.len().max(1) as u32));

    // 6. Backup and restore.
    let out = root.join("large.dossier");
    let _ = std::fs::remove_file(&out);
    let t = Instant::now();
    let rep = backup::export(&v, &out)?;
    println!("backup                    {:.2} s, {:.1} MB, {} entries", t.elapsed().as_secs_f64(), rep.bytes as f64 / 1e6, rep.files);
    let dest = root.join("restored");
    let _ = std::fs::remove_dir_all(&dest);
    let t = Instant::now();
    backup::restore(&out, &dest)?;
    let restore_t = t.elapsed();
    let t = Instant::now();
    let rv = Vault::unlock(&dest, PASS)?;
    println!("restore                   {:.2} s (+ first unlock {})", restore_t.as_secs_f64(), ms(t.elapsed()));
    assert_eq!(rv.info()?.documents as usize, n);
    drop(rv);

    // 7. Sweep a source of 5,000 files, then again with nothing changed.
    let src = root.join("source");
    let _ = std::fs::remove_dir_all(&src);
    for i in 0..n {
        let d = src.join(format!("folder-{:02}", i % 40));
        std::fs::create_dir_all(&d)?;
        let words = 300;
        std::fs::write(d.join(format!("file-{i:05}.txt")), body(&mut r, "letter", "Lima Dummy", i, words))?;
    }
    if !scan::sources(&v)?.iter().any(|s| Path::new(&s.path) == src) {
        scan::add_source(&v, &src.display().to_string())?;
    }
    let t = Instant::now();
    let first = scan::sweep(&v, &|| false, |_| {})?;
    println!("first sweep               {:.2} s ({} seen, {} queued)", t.elapsed().as_secs_f64(), first.files_seen, first.new_or_changed);
    let t = Instant::now();
    let again = scan::sweep(&v, &|| false, |_| {})?;
    println!("sweep, nothing changed    {:.2} s ({} seen, {} queued)", t.elapsed().as_secs_f64(), again.files_seen, again.new_or_changed);
    drop(v);

    if keep.is_some() || open.is_some() {
        let _ = std::fs::remove_dir_all(&dest);
        let _ = std::fs::remove_dir_all(&src);
        println!("kept in {}", root.display());
    } else {
        let _ = std::fs::remove_dir_all(&root);
    }
    Ok(())
}
