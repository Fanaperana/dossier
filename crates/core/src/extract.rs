//! Turn a file into text, a thumbnail and page images for the vision model.

use std::io::Read;

use crate::error::{Error, Result};

pub const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "bmp", "webp", "gif"];
pub const PDF_EXTS: &[&str] = &["pdf"];
pub const OFFICE_EXTS: &[&str] = &["docx", "xlsx", "odt", "pptx"];
pub const TEXT_EXTS: &[&str] = &["txt", "md", "csv", "rtf"];
/// Browsers show these natively, so no converted copy is stored.
const WEB_IMAGES: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp"];

/// Longest side of the OCR bitmap. Larger finds small print; smaller is faster.
const OCR_PX: u32 = 2600;
const THUMB_PX: u32 = 360;
/// Longest side of the image sent to the vision model (about 1k image tokens).
const VISION_PX: u32 = 1024;
const VIEW_PX: u32 = 2000;
/// Pages read from a PDF (text, OCR and vision). Enough for IDs, bills and tax forms.
const MAX_PAGES: u32 = 5;

pub fn supported(ext: &str) -> bool {
    let e = ext.to_ascii_lowercase();
    [IMAGE_EXTS, PDF_EXTS, OFFICE_EXTS, TEXT_EXTS].iter().any(|l| l.contains(&e.as_str()))
}

pub fn mime_of(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "heic" | "heif" => "image/heic",
        "tif" | "tiff" => "image/tiff",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "txt" | "md" | "csv" => "text/plain",
        "rtf" => "application/rtf",
        _ => "application/octet-stream",
    }
}

#[derive(Default)]
pub struct Extracted {
    pub text: String,
    pub pages: i64,
    pub thumb: Option<Vec<u8>>,
    /// A JPEG copy for formats the browser cannot show (HEIC, TIFF).
    pub view: Option<Vec<u8>>,
    /// JPEG page images for the vision model (first pages only).
    pub page_images: Vec<Vec<u8>>,
    /// How the text was read: `ocr`, `pdf-text`, `office`, `plain`.
    pub method: &'static str,
}

pub fn extract(bytes: &[u8], ext: &str) -> Result<Extracted> {
    let ext = ext.to_ascii_lowercase();
    if IMAGE_EXTS.contains(&ext.as_str()) {
        image(bytes, &ext)
    } else if ext == "pdf" {
        pdf(bytes)
    } else if OFFICE_EXTS.contains(&ext.as_str()) {
        Ok(Extracted { text: office_text(bytes, &ext)?, pages: 1, method: "office", ..Default::default() })
    } else if TEXT_EXTS.contains(&ext.as_str()) {
        let text = String::from_utf8_lossy(bytes).chars().take(200_000).collect();
        Ok(Extracted { text, pages: 1, method: "plain", ..Default::default() })
    } else {
        Err(Error::Extract(format!(".{ext} files are not supported")))
    }
}

#[cfg(windows)]
fn image(bytes: &[u8], ext: &str) -> Result<Extracted> {
    use crate::winrt;
    let img = winrt::decode(bytes)?;
    let text = winrt::ocr(&img.bitmap(OCR_PX)?)?;
    Ok(Extracted {
        text,
        pages: 1,
        thumb: Some(img.jpeg(THUMB_PX)?),
        view: if WEB_IMAGES.contains(&ext) { None } else { Some(img.jpeg(VIEW_PX)?) },
        page_images: vec![img.jpeg(VISION_PX)?],
        method: "ocr",
    })
}

#[cfg(not(windows))]
fn image(_: &[u8], _: &str) -> Result<Extracted> {
    Err(Error::Extract("image reading needs Windows in this version".into()))
}

/// The text layer first; OCR of rendered pages when the text layer is thin (a scan).
fn pdf(bytes: &[u8]) -> Result<Extracted> {
    let layer = pdf_text_layer(bytes).unwrap_or_default();
    #[cfg(windows)]
    {
        use crate::winrt;
        let (count, pngs) = winrt::render_pdf(bytes, VISION_PX, MAX_PAGES)?;
        let mut page_images = Vec::new();
        let mut ocr_text = String::new();
        let thin = letters(&layer) < 60 * count.min(MAX_PAGES) as usize;
        let mut thumb = None;
        for (i, png) in pngs.iter().enumerate() {
            let img = winrt::decode(png)?;
            if i == 0 {
                thumb = Some(img.jpeg(THUMB_PX)?);
            }
            if i == 0 {
                page_images.push(img.jpeg(VISION_PX)?);
            }
            if thin {
                ocr_text.push_str(&winrt::ocr(&img.bitmap(OCR_PX)?)?);
                ocr_text.push('\n');
            }
        }
        // Rendering at 1280 px is too small for OCR of fine print: re-render big when needed.
        if thin && letters(&ocr_text) < 40 {
            let (_, big) = winrt::render_pdf(bytes, OCR_PX, MAX_PAGES)?;
            ocr_text.clear();
            for png in &big {
                ocr_text.push_str(&winrt::ocr(&winrt::decode(png)?.bitmap(OCR_PX)?)?);
                ocr_text.push('\n');
            }
        }
        let (text, method) = if thin && letters(&ocr_text) > letters(&layer) { (ocr_text, "ocr") } else { (layer, "pdf-text") };
        Ok(Extracted { text, pages: count as i64, thumb, view: None, page_images, method })
    }
    #[cfg(not(windows))]
    {
        Ok(Extracted { text: layer, pages: 1, method: "pdf-text", ..Default::default() })
    }
}

fn letters(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphanumeric()).count()
}

/// The PDF text layer. `pdf-extract` can panic on odd files, so it runs behind `catch_unwind`.
fn pdf_text_layer(bytes: &[u8]) -> Option<String> {
    let owned = bytes.to_vec();
    let r = std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem(&owned));
    match r {
        Ok(Ok(t)) => Some(t.chars().take(200_000).collect()),
        _ => None,
    }
}

/// Text from the XML parts of Office Open XML and OpenDocument files.
pub fn office_text(bytes: &[u8], ext: &str) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| Error::Extract(format!("not a valid {ext} file: {e}")))?;
    let names: Vec<String> = (0..zip.len()).filter_map(|i| zip.name_for_index(i).and_then(|r| r.ok()).map(|c| c.to_string())).collect();
    let parts: Vec<String> = match ext {
        "docx" => names.into_iter().filter(|n| n == "word/document.xml" || n.starts_with("word/header") || n.starts_with("word/footer")).collect(),
        "xlsx" => names.into_iter().filter(|n| n == "xl/sharedStrings.xml" || n.starts_with("xl/worksheets/sheet")).collect(),
        "pptx" => names.into_iter().filter(|n| n.starts_with("ppt/slides/slide")).collect(),
        "odt" => vec!["content.xml".into()],
        _ => vec![],
    };
    let mut out = String::new();
    for p in parts {
        let mut xml = String::new();
        if let Ok(f) = zip.by_name(&p) {
            f.take(20_000_000).read_to_string(&mut xml).map_err(|e| Error::Extract(e.to_string()))?;
        }
        xml_text(&xml, &mut out);
        if out.len() > 200_000 {
            break;
        }
    }
    Ok(out)
}

/// All text nodes, with a newline after paragraphs, rows and cells.
fn xml_text(xml: &str, out: &mut String) {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    loop {
        match r.read_event() {
            Ok(Event::Text(t)) => {
                let inner = t.into_inner();
                let raw: &str = &inner;
                out.push_str(&quick_xml::escape::unescape(raw).unwrap_or(std::borrow::Cow::Borrowed(raw)));
            }
            Ok(Event::End(e)) => {
                let name = e.local_name();
                let n: &str = name.into_inner();
                if n == "p" || n == "tr" || n == "row" || n == "si" {
                    out.push('\n');
                } else if n == "tc" || n == "c" {
                    out.push(' ');
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docx_text() {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, br#"<w:document xmlns:w="x"><w:body><w:p><w:r><w:t>Employment</w:t></w:r><w:r><w:t> verification</w:t></w:r></w:p><w:p><w:r><w:t>Line two</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
            z.finish().unwrap();
        }
        let t = office_text(buf.get_ref(), "docx").unwrap();
        assert_eq!(t, "Employment verification\nLine two\n");
    }

    #[test]
    fn support_table() {
        assert!(supported("JPG") && supported("pdf") && supported("docx"));
        assert!(!supported("exe"));
        assert_eq!(mime_of("HEIC"), "image/heic");
    }
}
