//! Render pages of a PDF to JPEG with Dossier's renderer (to check exports by eye).
//!   cargo run -p dossier-core --example pdf_peek -- in.pdf out-prefix
fn main() {
    let mut a = std::env::args().skip(1);
    let (input, prefix) = (a.next().expect("pdf"), a.next().expect("out prefix"));
    let (n, pages) = dossier_core::platform::render_pdf(&std::fs::read(&input).expect("read"), None, 700, 20).expect("render");
    for (i, p) in pages.iter().enumerate() {
        std::fs::write(format!("{prefix}-{}.jpg", i + 1), p.jpeg(700).expect("encode")).expect("write");
    }
    println!("{n} pages");
}
