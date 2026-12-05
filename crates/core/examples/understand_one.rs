//! Run OCR + the local AI on one file and print what it found (or the error).
//!   cargo run -p dossier-core --example understand_one -- <file>
use dossier_core::ai::{Ai, AiConfig};

fn main() {
    let path = std::env::args().nth(1).expect("usage: understand_one <file>");
    let ext = std::path::Path::new(&path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let bytes = std::fs::read(&path).expect("read file");
    let t = std::time::Instant::now();
    let ex = dossier_core::extract::extract(&bytes, &ext).expect("extract");
    println!("read by {} in {} ms, {} chars, {} page images", ex.method, t.elapsed().as_millis(), ex.text.len(), ex.page_images.len());
    // `--text` prints what OCR read (use on test files only: it is the document text).
    if std::env::args().any(|a| a == "--text") {
        println!("--- text ---\n{}\n---", ex.text);
    }
    let ai = Ai::new(AiConfig::default()).expect("ai");
    let vision = Ai::needs_vision(&ex.text, ex.method == "ocr");
    let t = std::time::Instant::now();
    let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().into_owned();
    match ai.understand(&name, &ex.text, &ex.page_images, vision) {
        Ok(g) => println!("vision={vision} {} ms\n{}", t.elapsed().as_millis(), serde_json::to_string_pretty(&g).unwrap()),
        Err(e) => println!("vision={vision} {} ms ERROR {e}", t.elapsed().as_millis()),
    }
}
