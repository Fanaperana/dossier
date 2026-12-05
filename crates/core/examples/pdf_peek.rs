//! Render pages of a PDF to PNG with the Windows renderer (to check exports by eye).
//!   cargo run -p dossier-core --example pdf_peek -- in.pdf out-prefix
fn main() {
    let mut a = std::env::args().skip(1);
    let (input, prefix) = (a.next().expect("pdf"), a.next().expect("out prefix"));
    #[cfg(windows)]
    {
        let (n, pages) = dossier_core::winrt::render_pdf(&std::fs::read(&input).expect("read"), 700, 20).expect("render");
        for (i, p) in pages.iter().enumerate() {
            std::fs::write(format!("{prefix}-{}.png", i + 1), p).expect("write");
        }
        println!("{n} pages");
    }
}
