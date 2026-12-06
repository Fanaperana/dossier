//! Export: one merged PDF (scans become pages, PDFs are appended) or a zip of the originals
//! with clear names. This is the only place where plaintext leaves the vault, and only to a
//! path the user chose.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::vault::Vault;

mod font;

#[derive(Clone, Debug, Serialize)]
pub struct ExportReport {
    pub path: String,
    pub files: usize,
    pub pages: usize,
    pub skipped: Vec<String>,
    pub millis: u128,
}

/// A4 in points, with a 24 pt margin for image pages.
const PAGE_W: f64 = 595.0;
const PAGE_H: f64 = 842.0;
const MARGIN: f64 = 24.0;

/// The documents a pack export uses, in checklist order: every picked document of an item, best
/// first (missing items are left out).
pub fn pack_docs(vault: &Vault, pack_id: &str) -> Result<Vec<(String, String)>> {
    let check = crate::packs::check(vault, pack_id, None)?;
    let mut out = Vec::new();
    for i in check.items {
        let many = i.chosen_all.len() > 1;
        for (n, d) in i.chosen_all.into_iter().enumerate() {
            out.push((d.id, if many { format!("{} ({})", i.item.label, n + 1) } else { i.item.label.clone() }));
        }
    }
    Ok(out)
}

pub fn export(vault: &Vault, docs: &[(String, String)], out: &Path, format: &str) -> Result<ExportReport> {
    let start = Instant::now();
    if docs.is_empty() {
        return Err(Error::Invalid("there is nothing to export".into()));
    }
    let mut report = match format {
        "pdf" => merged_pdf(vault, docs, out)?,
        "zip" => zip(vault, docs, out)?,
        f => return Err(Error::Invalid(format!("unknown export format {f}"))),
    };
    report.millis = start.elapsed().as_millis();
    crate::change::audit(&*vault.conn()?, &crate::change::Actor::User, "export", Some(&out.display().to_string()), Some(&format!("{} files as {format}", report.files)))?;
    Ok(report)
}

/// Write one original file to a path the user chose.
pub fn save_original(vault: &Vault, id: &str, out: &Path) -> Result<()> {
    let (blob, _, _, _) = crate::docs::blob_names(vault, id)?;
    std::fs::write(out, &*vault.blobs.get(&blob)?)?;
    crate::change::audit(&*vault.conn()?, &crate::change::Actor::User, "export.original", Some(id), Some(&out.display().to_string()))
}

fn safe_name(s: &str) -> String {
    let s: String = s.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    s.trim().trim_end_matches('.').chars().take(80).collect()
}

fn zip(vault: &Vault, docs: &[(String, String)], out: &Path) -> Result<ExportReport> {
    let file = std::fs::File::create(out)?;
    let mut z = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut used = std::collections::HashSet::new();
    for (i, (id, label)) in docs.iter().enumerate() {
        let d = crate::docs::get(vault, id)?;
        let (blob, _, _, _) = crate::docs::blob_names(vault, id)?;
        let mut name = format!("{:02} {} - {}.{}", i + 1, safe_name(label), safe_name(&d.doc.title), d.doc.ext);
        if !used.insert(name.clone()) {
            name = format!("{:02} {}.{}", i + 1, &id[..8], d.doc.ext);
        }
        z.start_file(name, opts).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        z.write_all(&vault.blobs.get(&blob)?)?;
    }
    z.finish().map_err(|e| Error::Io(std::io::Error::other(e)))?;
    Ok(ExportReport { path: out.display().to_string(), files: docs.len(), pages: 0, skipped: vec![], millis: 0 })
}

fn merged_pdf(vault: &Vault, docs: &[(String, String)], out: &Path) -> Result<ExportReport> {
    let mut parts = Vec::new();
    let mut skipped = Vec::new();
    for (id, _) in docs {
        let d = crate::docs::get(vault, id)?;
        let (blob, _, view, _) = crate::docs::blob_names(vault, id)?;
        let bytes = vault.blobs.get(view.as_deref().unwrap_or(&blob))?;
        let part = if d.doc.ext == "pdf" {
            Document::load_mem(&bytes).map_err(|e| e.to_string()).and_then(|doc| if doc.is_encrypted() { Err("the PDF is password protected".into()) } else { Ok(doc) })
        } else if crate::extract::IMAGE_EXTS.contains(&d.doc.ext.as_str()) {
            upright_jpeg(&bytes).and_then(|j| image_doc(&j))
        } else if !d.text.trim().is_empty() {
            // Office and text files: their text on plain pages. The zip export keeps the original.
            text_doc(&d.doc.title, &d.text)
        } else {
            Err(format!(".{} files without text cannot become PDF pages; use a zip export", d.doc.ext))
        };
        match part {
            Ok(doc) => parts.push(doc),
            Err(why) => skipped.push(format!("{}: {why}", d.doc.title)),
        }
    }
    if parts.is_empty() {
        return Err(Error::Invalid(format!("no document could be added to the PDF ({})", skipped.join("; "))));
    }
    let files = parts.len();
    let mut merged = merge(parts)?;
    let pages = merged.get_pages().len();
    merged.save(out).map_err(|e| Error::Io(std::io::Error::other(e)))?;
    Ok(ExportReport { path: out.display().to_string(), files, pages, skipped, millis: 0 })
}

fn upright_jpeg(bytes: &[u8]) -> std::result::Result<Vec<u8>, String> {
    crate::platform::decode_image(bytes).and_then(|i| i.jpeg(2400)).map_err(|e| e.to_string())
}

/// Width, height and colour components of a JPEG, from its SOF marker.
fn jpeg_info(b: &[u8]) -> Option<(u32, u32, u8)> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC {
            let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
            let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
            return Some((w, h, b[i + 9]));
        }
        i += 2 + len;
    }
    None
}

/// A one-page PDF with the image fitted on an A4 page.
fn image_doc(jpeg: &[u8]) -> std::result::Result<Document, String> {
    let (w, h, comps) = jpeg_info(jpeg).ok_or("not a JPEG image")?;
    let cs = match comps {
        1 => "DeviceGray",
        4 => "DeviceCMYK",
        _ => "DeviceRGB",
    };
    let mut doc = Document::with_version("1.5");
    let img = doc.add_object(Stream::new(
        dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => cs, "BitsPerComponent" => 8, "Filter" => "DCTDecode" },
        jpeg.to_vec(),
    ));
    let scale = ((PAGE_W - 2.0 * MARGIN) / w as f64).min((PAGE_H - 2.0 * MARGIN) / h as f64);
    let (dw, dh) = (w as f64 * scale, h as f64 * scale);
    let (x, y) = ((PAGE_W - dw) / 2.0, PAGE_H - MARGIN - dh);
    let content = format!("q {dw:.2} 0 0 {dh:.2} {x:.2} {y:.2} cm /Im0 Do Q");
    let contents = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    let pages_id = doc.new_object_id();
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), PAGE_W.into(), PAGE_H.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => img } }, "Contents" => contents,
    });
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    Ok(doc)
}

/// Text on A4 pages, 10 pt, in the embedded Unicode font (Latin and Thai; other characters
/// print as `?`). Lines wrap by measured width; long runs without spaces (Thai) break between
/// characters, never before a zero-width mark. The original file is in the zip export.
fn text_doc(title: &str, text: &str) -> std::result::Result<Document, String> {
    const LINE: f64 = 13.0;
    const SIZE: f64 = 10.0;
    const LEFT: f64 = 48.0;
    let mut font = font::TextFont::new();
    let lines = wrap(&font, title, text, SIZE, PAGE_W - 2.0 * LEFT);
    let per_page = ((PAGE_H - 2.0 * 48.0) / LINE) as usize;
    let mut doc = Document::with_version("1.5");
    let mut streams = Vec::new();
    for chunk in lines.chunks(per_page.max(1)) {
        let mut content = format!("BT /F1 {SIZE} Tf {LINE} TL {LEFT} {:.2} Td ", PAGE_H - 48.0);
        for l in chunk {
            content.push_str(&font.encode(l));
            content.push_str(" Tj T* ");
        }
        content.push_str("ET");
        streams.push(content);
    }
    let font_id = font.embed(&mut doc)?;
    let pages_id = doc.new_object_id();
    let mut kids = Vec::new();
    for content in streams {
        let contents = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        kids.push(Object::Reference(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), PAGE_W.into(), PAGE_H.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } }, "Contents" => contents,
        })));
    }
    let count = kids.len() as i64;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    Ok(doc)
}

/// The title, a blank line, then the text wrapped to `max_w` points.
fn wrap(font: &font::TextFont, title: &str, text: &str, size: f64, max_w: f64) -> Vec<String> {
    let width = |s: &str| s.chars().map(|c| font.width(c, size)).sum::<f64>();
    let mut lines = Vec::new();
    for para in [title, ""].into_iter().chain(text.lines()) {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let joined = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if width(&joined) <= max_w {
                cur = joined;
                continue;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            // A word wider than the line: break between characters, keeping marks with their base.
            for c in word.chars() {
                let w = font.width(c, size);
                if !cur.is_empty() && w > 0.0 && width(&cur) + w > max_w {
                    lines.push(std::mem::take(&mut cur));
                }
                cur.push(c);
            }
        }
        lines.push(cur);
    }
    lines
}

/// Keys a page can inherit from its parent page tree.
const INHERITED: &[&[u8]] = &[b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

/// Merge documents in order. Pages keep inherited resources and boxes from their old tree.
fn merge(docs: Vec<Document>) -> Result<Document> {
    let mut out = Document::with_version("1.5");
    let mut max_id = 1;
    let mut pages: Vec<(ObjectId, lopdf::Dictionary)> = Vec::new();
    for mut doc in docs {
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        for (_, pid) in doc.get_pages() {
            let Ok(mut dict) = doc.get_dictionary(pid).cloned() else { continue };
            for key in INHERITED {
                if dict.has(key) {
                    continue;
                }
                let mut parent = dict.get(b"Parent").and_then(Object::as_reference).ok();
                while let Some(p) = parent {
                    let Ok(pd) = doc.get_dictionary(p) else { break };
                    if let Ok(v) = pd.get(key) {
                        dict.set(*key, v.clone());
                        break;
                    }
                    parent = pd.get(b"Parent").and_then(Object::as_reference).ok();
                }
            }
            pages.push((pid, dict));
        }
        for (id, obj) in doc.objects {
            let t = obj.type_name().unwrap_or(b"");
            if t != b"Catalog" && t != b"Pages" && t != b"Page" && t != b"Outlines" && t != b"Outline" {
                out.objects.insert(id, obj);
            }
        }
    }
    let pages_id: ObjectId = (max_id, 0);
    let kids: Vec<Object> = pages.iter().map(|(id, _)| Object::Reference(*id)).collect();
    let count = pages.len() as i64;
    for (id, mut dict) in pages {
        dict.set("Parent", pages_id);
        out.objects.insert(id, Object::Dictionary(dict));
    }
    out.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog_id: ObjectId = (max_id + 1, 0);
    out.objects.insert(catalog_id, Object::Dictionary(dictionary! { "Type" => "Catalog", "Pages" => pages_id }));
    out.trailer.set("Root", catalog_id);
    out.max_id = max_id + 1;
    out.renumber_objects();
    out.compress();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_jpeg() -> Vec<u8> {
        // SOI, SOF0 (8-bit, 2x3, 3 components), EOI: enough for the header parser and lopdf.
        vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x03, 0x00, 0x02, 0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xFF, 0xD9]
    }

    #[test]
    fn jpeg_header() {
        assert_eq!(jpeg_info(&tiny_jpeg()), Some((2, 3, 3)));
        assert_eq!(jpeg_info(b"nope"), None);
    }

    #[test]
    fn merge_keeps_page_order_and_count() {
        let a = image_doc(&tiny_jpeg()).unwrap();
        let b = image_doc(&tiny_jpeg()).unwrap();
        let c = image_doc(&tiny_jpeg()).unwrap();
        let mut m = merge(vec![a, b, c]).unwrap();
        assert_eq!(m.get_pages().len(), 3);
        let mut buf = Vec::new();
        m.save_to(&mut buf).unwrap();
        assert_eq!(Document::load_mem(&buf).unwrap().get_pages().len(), 3);
    }

    #[test]
    fn text_pages_flow_and_escape() {
        let long = "word (x) ".repeat(2000);
        let doc = text_doc("Letter", &long).unwrap();
        assert!(doc.get_pages().len() >= 2);
        let mut m = merge(vec![doc]).unwrap();
        let mut buf = Vec::new();
        m.save_to(&mut buf).unwrap();
        assert!(Document::load_mem(&buf).is_ok());
    }

    /// A fake Word file with the given paragraphs.
    pub(crate) fn fake_docx(paras: &[&str]) -> Vec<u8> {
        let body: String = paras.iter().map(|p| format!("<w:p><w:r><w:t>{p}</w:t></w:r></w:p>")).collect();
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(format!(r#"<w:document xmlns:w="x"><w:body>{body}</w:body></w:document>"#).as_bytes()).unwrap();
        z.finish().unwrap();
        buf.into_inner()
    }

    #[test]
    fn office_text_keeps_thai_and_latin() {
        let (dir, v) = crate::vault::test_vault();
        let thai = "ทะเบียนบ้าน นายสมชาย ใจดี เลขที่ 99/1 ถนนสุขุมวิท กรุงเทพมหานคร";
        let docx = fake_docx(&["House registration for a fake person", thai, "Café déjà vu, Łódź – “quoted”"]);
        let id = crate::files::import_bytes(&v, &crate::change::Actor::User, "registration.docx", docx, None).unwrap();
        let out = dir.path().join("out.pdf");
        let r = export(&v, &[(id, "Registration".into())], &out, "pdf").unwrap();
        assert_eq!((r.files, r.pages), (1, 1), "skipped: {:?}", r.skipped);
        let bytes = std::fs::read(&out).unwrap();
        let text = pdf_extract::extract_text_from_mem(&bytes).unwrap();
        let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        assert!(squash(&text).contains(&squash(thai)), "Thai lost: {text}");
        assert!(text.contains("Łódź") && text.contains("“quoted”"), "Latin lost: {text}");
        assert!(!text.contains('?'), "replacement characters: {text}");
        // The font is a subset: far smaller than the 47 KB bundled file.
        assert!(bytes.len() < 30_000, "PDF is {} bytes", bytes.len());
    }

    #[test]
    fn long_thai_runs_wrap_inside_the_page() {
        let font = font::TextFont::new();
        let run = "กรุงเทพมหานครอมรรัตนโกสินทร์".repeat(20);
        let lines = wrap(&font, "T", &run, 10.0, 499.0);
        assert!(lines.len() > 3);
        for l in &lines {
            assert!(l.chars().map(|c| font.width(c, 10.0)).sum::<f64>() <= 499.0 + 0.01);
            // No line starts with a zero-width mark.
            assert!(l.chars().next().is_none_or(|c| font.width(c, 10.0) > 0.0), "{l}");
        }
        assert_eq!(lines[2..].concat(), run);
    }

    #[test]
    fn names_are_safe() {
        assert_eq!(safe_name("W-2: 2023/Acme?"), "W-2_ 2023_Acme_");
    }
}
