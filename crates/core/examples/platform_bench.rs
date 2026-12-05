//! Time the platform layer on real files.
//!
//!   cargo run --release -p dossier-core --example platform_bench -- pdf tmp/fixtures/**/*.pdf
//!   cargo run --release -p dossier-core --example platform_bench -- ocr <images...>
//!
//! `pdf`: ms per document for the first 5 pages at 1024 px wide, as `extract` uses them (rendered
//! and ready to scale or encode), median of 5 runs; on Windows also the WinRT renderer (PNG, then
//! decoded), which pdfium replaced. `ocr`: letters read, Thai share and ms for each image, with
//! every language and (on Windows) with Windows OCR alone.
use std::time::Instant;

use dossier_core::platform;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn time(runs: usize, mut f: impl FnMut() -> Result<(), String>) -> Result<f64, String> {
    f()?; // warm-up
    let mut t = Vec::new();
    for _ in 0..runs {
        let s = Instant::now();
        f()?;
        t.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    Ok(median(t))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, files) = args.split_first().expect("pdf|ocr files...");
    match mode.as_str() {
        "pdf" => {
            println!("{:<44} {:>5} {:>10} {:>10}", "file", "pages", "pdfium ms", "winrt ms");
            for f in files {
                let bytes = std::fs::read(f).expect("read");
                let name: String = std::path::Path::new(f).file_name().unwrap().to_string_lossy().chars().take(43).collect();
                let pages = platform::pdf_page_count(&bytes, None).map(|n| n.to_string()).unwrap_or_else(|e| e.to_string());
                let pdfium = time(5, || platform::render_pdf(&bytes, None, 1024, 5).map(|_| ()).map_err(|e| e.to_string()));
                #[cfg(windows)]
                let winrt = time(5, || {
                    let (_, pngs) = platform::render_pdf_winrt(&bytes, None, 1024, 5).map_err(|e| e.to_string())?;
                    pngs.iter().try_for_each(|p| platform::decode_image(p).map(|_| ()).map_err(|e| e.to_string()))
                });
                #[cfg(not(windows))]
                let winrt: Result<f64, String> = Err("-".into());
                let show = |r: &Result<f64, String>| r.as_ref().map(|v| format!("{v:.1}")).unwrap_or_else(|e| e.chars().take(30).collect());
                println!("{name:<44} {pages:>5} {:>10} {:>10}", show(&pdfium), show(&winrt));
            }
        }
        "ocr" => {
            println!("{:<44} {:>8} {:>6} {:>6} {:>7} | {:>8} {:>6}", "file", "letters", "thai", "words", "ms", "en only", "words");
            for f in files {
                let img = platform::decode_image(&std::fs::read(f).expect("read")).expect("decode");
                let bmp = img.bitmap(2600).expect("bitmap");
                let name: String = std::path::Path::new(f).file_name().unwrap().to_string_lossy().chars().take(43).collect();
                let t = Instant::now();
                let all = platform::ocr(&bmp, &[]).expect("ocr").text;
                let ms = t.elapsed().as_millis();
                let en = platform::ocr(&bmp, &["en"]).expect("ocr").text;
                let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
                let ratio = |s: &str| platform::word_letters(s) as f64 / letters(s).max(1) as f64;
                println!(
                    "{name:<44} {:>8} {:>6.2} {:>6.2} {:>7} | {:>8} {:>6.2}",
                    letters(&all),
                    platform::thai_share(&all),
                    ratio(&all),
                    ms,
                    letters(&en),
                    ratio(&en)
                );
                if std::env::var_os("SHOW").is_some() {
                    println!("{}", all.chars().take(400).collect::<String>());
                }
            }
        }
        _ => panic!("mode: pdf or ocr"),
    }
}
