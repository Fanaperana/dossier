//! Turn a file into text, a thumbnail and page images for the vision model.

use std::io::Read;

use crate::error::{Error, Result};
use crate::platform;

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

fn image(bytes: &[u8], ext: &str) -> Result<Extracted> {
    let img = platform::decode_image(bytes)?;
    let mut text = platform::ocr(&img.bitmap(OCR_PX)?, &[])?.text;
    // A page photographed sideways or upside down (no EXIF tag, or a wrong one) reads as
    // fragments: try the other three ways up and keep the one that reads as words.
    let mut turns = 0;
    if let Some((t, better)) = best_turn(&img, word_score(&text))? {
        turns = t;
        text = better;
    }
    Ok(Extracted {
        text,
        pages: 1,
        thumb: Some(img.jpeg_turned(THUMB_PX, turns)?),
        view: if WEB_IMAGES.contains(&ext) && turns == 0 { None } else { Some(img.jpeg_turned(VIEW_PX, turns)?) },
        page_images: vec![img.jpeg_turned(VISION_PX, turns)?],
        method: "ocr",
    })
}

/// Longest side for the quick orientation passes.
const PROBE_PX: u32 = 1600;

/// The quarter turn (1-3) that reads clearly better than the image as it is (`upright` is the
/// word score of its OCR text), with its full OCR text. Windows OCR still reads some upside-down
/// text (about 60% of the words), so the margin is a ratio, not a floor.
fn best_turn(img: &platform::Image, upright: usize) -> Result<Option<(u8, String)>> {
    let mut best = (0u8, upright);
    for t in 1..4u8 {
        let s = word_score(&platform::ocr_quick(&img.bitmap_turned(PROBE_PX, t)?)?.text);
        if s > best.1 {
            best = (t, s);
        }
    }
    if best.0 == 0 || (best.1 as f64) < upright as f64 * 1.3 + 10.0 {
        return Ok(None);
    }
    let text = platform::ocr(&img.bitmap_turned(OCR_PX, best.0)?, &[])?.text;
    Ok((word_score(&text) > upright).then_some((best.0, text)))
}

/// Letters in word-like tokens (3 or more letters or digits). Text read from a turned page is
/// mostly short fragments and stray marks, so this tells an upright page from a turned one.
fn word_score(s: &str) -> usize {
    platform::word_letters(s)
}

/// The text layer first; OCR of rendered pages when the text layer is thin (a scan).
fn pdf(bytes: &[u8]) -> Result<Extracted> {
    // A password the user gave for this file (memory only; see `locked_pdf`).
    let password = crate::locked_pdf::password_for(bytes);
    let pw = password.as_ref().map(|p| p.as_str());
    let layer = pdf_text_layer(bytes, pw).unwrap_or_default();
    let (count, pages) = match platform::render_pdf(bytes, pw, VISION_PX, MAX_PAGES) {
        Ok(r) => r,
        Err(e @ (Error::NeedsPassword | Error::WrongPassword)) => return Err(e),
        // No renderer (or a page it cannot draw): the text layer is still worth keeping.
        Err(_) if letters(&layer) > 0 => return Ok(Extracted { text: layer, pages: 1, method: "pdf-text", ..Default::default() }),
        Err(e) => return Err(e),
    };
    let mut ocr_text = String::new();
    let thin = letters(&layer) < 60 * count.min(MAX_PAGES) as usize;
    let thumb = pages.first().map(|p| p.jpeg(THUMB_PX)).transpose()?;
    let page_images = pages.first().map(|p| p.jpeg(VISION_PX)).transpose()?.into_iter().collect();
    if thin {
        for img in &pages {
            ocr_text.push_str(&platform::ocr(&img.bitmap(OCR_PX)?, &[])?.text);
            ocr_text.push('\n');
        }
    }
    // Rendering at 1024 px is too small for OCR of fine print: re-render big when needed.
    if thin && letters(&ocr_text) < 40 {
        let (_, big) = platform::render_pdf(bytes, pw, OCR_PX, MAX_PAGES)?;
        ocr_text.clear();
        for img in &big {
            ocr_text.push_str(&platform::ocr(&img.bitmap(OCR_PX)?, &[])?.text);
            ocr_text.push('\n');
        }
    }
    let (text, method) = if thin && letters(&ocr_text) > letters(&layer) { (ocr_text, "ocr") } else { (layer, "pdf-text") };
    Ok(Extracted { text, pages: count as i64, thumb, view: None, page_images, method })
}

fn letters(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphanumeric()).count()
}

/// A photo whose OCR found fewer letters than this gets the vision pass.
const THIN_PHOTO: usize = 40;

/// The vision pass for photos where OCR found almost no text (blur, motion, low light, Thai on a
/// PC without the Thai OCR pack). The local vision model is asked once whether the photo is a
/// document and, if it is, to transcribe it; its text replaces the OCR text. Returns true when
/// it did. Any AI error leaves the OCR result as it was. Loopback Ollama only (see `ai`).
pub fn read_thin_photo(ai: &crate::ai::Ai, ext: &str, ex: &mut Extracted) -> bool {
    if !IMAGE_EXTS.contains(&ext.to_ascii_lowercase().as_str()) || letters(&ex.text) >= THIN_PHOTO {
        return false;
    }
    let Some(img) = ex.page_images.first() else { return false };
    let Ok((is_document, text)) = transcribe(ai, img) else { return false };
    if !is_document || letters(&text) <= letters(&ex.text) {
        return false;
    }
    ex.text = text.chars().take(200_000).collect();
    true
}

const TRANSCRIBE: &str = "Look at this photo. Is it a document: an ID card, passport, driving licence, letter, bill, \
bank statement, tax form, certificate, contract, receipt, insurance card, prescription or similar? \
If it is, transcribe all of its printed and handwritten text exactly as written, line by line, in its own \
language and script. Do not translate, summarise, correct or add anything. If it is not a document \
(a person, a place, a screenshot of an app, a picture), set is_document to false and leave text empty.";

/// Ask the vision model about one JPEG. Returns (is a document, transcribed text).
fn transcribe(ai: &crate::ai::Ai, jpeg: &[u8]) -> Result<(bool, String)> {
    use base64::Engine;
    use serde_json::{json, Value};
    let image = base64::engine::general_purpose::STANDARD.encode(jpeg);
    let mut body = json!({
        "model": ai.config().vision_model,
        "stream": false,
        "think": false,
        "format": {
            "type": "object",
            "properties": { "is_document": { "type": "boolean" }, "text": { "type": "string" } },
            "required": ["is_document", "text"],
        },
        "options": { "temperature": 0, "num_ctx": 8192, "num_predict": 1500 },
        "keep_alive": "15m",
        "messages": [{ "role": "user", "content": TRANSCRIBE, "images": [image] }],
    });
    let v = match ai.post("/api/chat", &body) {
        Err(Error::Ai(e)) if e.contains("think") => {
            body.as_object_mut().map(|o| o.remove("think"));
            ai.post("/api/chat", &body)?
        }
        r => r?,
    };
    let reply: Value = serde_json::from_str(v["message"]["content"].as_str().unwrap_or_default()).map_err(|_| Error::Ai("the vision model did not answer in JSON".into()))?;
    Ok((reply["is_document"].as_bool().unwrap_or(false), reply["text"].as_str().unwrap_or_default().to_string()))
}

/// The PDF text layer. `pdf-extract` can panic on odd files, so it runs behind `catch_unwind`.
fn pdf_text_layer(bytes: &[u8], password: Option<&str>) -> Option<String> {
    let owned = bytes.to_vec();
    let pw = password.map(|p| zeroize::Zeroizing::new(p.to_string()));
    let r = std::panic::catch_unwind(move || match &pw {
        Some(p) => pdf_extract::extract_text_from_mem_encrypted(&owned, p),
        None => pdf_extract::extract_text_from_mem(&owned),
    });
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
    fn word_score_counts_words_not_fragments() {
        assert_eq!(word_score("Electricity bill, Account 5550-1234"), 11 + 4 + 7 + 8);
        assert_eq!(word_score("l ' i. ~ :: ,1 ;"), 0);
    }

    /// A page photographed sideways (pixels turned, no EXIF tag) is read upright.
    #[test]
    fn a_sideways_photo_is_turned_upright() {
        let upright = platform::render_pdf_page(&crate::locked_pdf::tests::bill_pdf(false), 0, 1400, None).unwrap();
        for turn in [1u8, 2, 3] {
            let photo = platform::encode_jpeg(&upright.bitmap_turned(1400, turn).unwrap()).unwrap();
            let ex = extract(&photo, "jpg").unwrap();
            assert!(ex.text.contains("Northwind Electric"), "turn {turn}: {}", ex.text);
            // The thumbnail is upright too: portrait like the page, not landscape.
            let thumb = platform::decode_image(ex.thumb.as_ref().unwrap()).unwrap();
            assert!(thumb.height > thumb.width, "turn {turn}");
        }
    }

    /// A photo of a page is read by OCR; a PDF with a text layer keeps it and gets a thumbnail.
    #[test]
    fn a_page_photo_is_read_and_a_pdf_gets_a_thumbnail() {
        let page = platform::render_pdf_page(&crate::locked_pdf::tests::bill_pdf(false), 0, 1700, None).unwrap();
        let ex = extract(&page.jpeg(1700).unwrap(), "jpg").unwrap();
        assert!(ex.text.contains("Account 5550-1234"), "{}", ex.text);
        let pdf = extract(&crate::locked_pdf::tests::bill_pdf(false), "pdf").unwrap();
        assert_eq!((pdf.method, pdf.pages), ("pdf-text", 1));
        assert!(pdf.thumb.is_some() && pdf.page_images.len() == 1);
    }

    /// The vision pass runs only for thin photos, and reads the page when Ollama is running.
    #[test]
    fn a_thin_photo_is_transcribed_by_the_vision_model() {
        let ai = crate::ai::Ai::new(crate::ai::AiConfig::default()).unwrap();
        let page = platform::render_pdf_page(&crate::locked_pdf::tests::bill_pdf(false), 0, 1024, None).unwrap();
        let photo = page.jpeg(1024).unwrap();
        // Enough OCR text, or not a photo: no AI call, nothing changes.
        let mut plenty = Extracted { text: "Northwind Electric Company electricity bill account".into(), page_images: vec![photo.clone()], ..Default::default() };
        assert!(!read_thin_photo(&ai, "jpg", &mut plenty));
        let mut pdf = Extracted { page_images: vec![photo.clone()], ..Default::default() };
        assert!(!read_thin_photo(&ai, "pdf", &mut pdf));
        if !ai.reachable() {
            eprintln!("skipped: Ollama is not running");
            return;
        }
        // Ollama runs but cannot answer (model not pulled, out of memory): nothing to check here.
        if let Err(e) = transcribe(&ai, &photo) {
            eprintln!("skipped: {e}");
            return;
        }
        let mut thin = Extracted { text: "l ' i.".into(), page_images: vec![photo], method: "ocr", ..Default::default() };
        assert!(read_thin_photo(&ai, "JPG", &mut thin), "{}", thin.text);
        assert!(thin.text.contains("Northwind Electric"), "{}", thin.text);
    }

    #[test]
    fn support_table() {
        assert!(supported("JPG") && supported("pdf") && supported("docx"));
        assert!(!supported("exe"));
        assert_eq!(mime_of("HEIC"), "image/heic");
    }
}
