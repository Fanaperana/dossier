//! Export a fake Word file with Thai and English text to a merged PDF, to check the embedded
//! font by eye (render it with `pdf_peek`) and measure the size.
//!   cargo run -p dossier-core --example thai_export -- tmp/thai
//!   cargo run -p dossier-core --example pdf_peek -- tmp/thai/export.pdf tmp/thai/page
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "tmp/thai".into()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("out dir");
    let (vault, _) = dossier_core::Vault::create(&out.join("vault"), "Example", "example passphrase only").expect("vault");
    let paras = [
        "House registration (fake data for a test)",
        "ทะเบียนบ้าน นายสมชาย ใจดี เลขที่ 99/1 ถนนสุขุมวิท แขวงคลองเตย เขตคลองเตย กรุงเทพมหานคร 10110",
        "ผู้ให้เช่าตกลงให้เช่าและผู้เช่าตกลงเช่าห้องชุดเลขที่ 12/345 ชั้น 8 อาคารตัวอย่าง เป็นระยะเวลาหนึ่งปี",
        "Tenant: Jane Fakeperson. Address: Café Łódź, 12 Main St. Rent: 15,000 THB – paid “monthly”.",
    ];
    let body: String = paras.iter().map(|p| format!("<w:p><w:r><w:t>{p}</w:t></w:r></w:p>")).collect();
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).expect("zip");
        z.write_all(format!(r#"<w:document xmlns:w="x"><w:body>{body}</w:body></w:document>"#).as_bytes()).expect("zip");
        z.finish().expect("zip");
    }
    let actor = dossier_core::change::Actor::User;
    let id = dossier_core::files::import_bytes(&vault, &actor, "registration.docx", buf.into_inner(), None).expect("import");
    let pdf = out.join("export.pdf");
    let r = dossier_core::export::export(&vault, &[(id, "Registration".into())], &pdf, "pdf").expect("export");
    let bytes = std::fs::read(&pdf).expect("read");
    let text = pdf_extract::extract_text_from_mem(&bytes).expect("extract");
    println!("{} pages, {} bytes, {} ms", r.pages, bytes.len(), r.millis);
    println!("question marks in the text: {}", text.matches('?').count());
    println!("{text}");
}
