//! Tesseract 5 OCR (built from source and linked statically by tesseract-rs), with the fast
//! English and Thai models embedded in the binary. Used on macOS and Linux, and on Windows for
//! Thai when Windows has no Thai OCR pack.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::OnceLock;

use tesseract_rs::TesseractAPI;
use unicode_normalization::UnicodeNormalization;

use super::{OcrText, OcrWord};
use crate::error::{Error, Result};

/// The embedded models: Tesseract code and BCP-47 language.
const MODELS: &[(&str, &str)] = &[("eng", "en"), ("tha", "th")];

/// Languages Tesseract can read here (BCP-47).
pub fn languages() -> Vec<String> {
    MODELS.iter().filter(|(code, _)| tesseract_rs::get_embedded_tessdata(code).is_some()).map(|(_, tag)| tag.to_string()).collect()
}

/// `eng+tha` for the asked languages (BCP-47 tags or prefixes); all models when none match.
fn codes(langs: &[&str]) -> String {
    let picked: Vec<&str> = MODELS.iter().filter(|(_, tag)| langs.iter().any(|l| l.to_ascii_lowercase().starts_with(tag))).map(|(c, _)| *c).collect();
    if picked.is_empty() { MODELS.iter().map(|(c, _)| *c).collect::<Vec<_>>().join("+") } else { picked.join("+") }
}

fn terr(e: impl std::fmt::Display) -> Error {
    Error::Extract(format!("ocr: {e}"))
}

/// Tesseract reads models from a folder: write the embedded ones to the user's cache folder
/// once (they are public model files, not user data).
fn data_dir() -> Result<&'static PathBuf> {
    static DIR: OnceLock<std::result::Result<PathBuf, String>> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("dossier").join("tessdata-fast");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (code, _) in MODELS {
            let Some(data) = tesseract_rs::get_embedded_tessdata(code) else { continue };
            let path = dir.join(format!("{code}.traineddata"));
            if std::fs::metadata(&path).is_ok_and(|m| m.len() == data.len() as u64) {
                continue;
            }
            let part = dir.join(format!("{code}.traineddata.{}.part", std::process::id()));
            std::fs::write(&part, data).and_then(|_| std::fs::rename(&part, &path)).map_err(|e| e.to_string())?;
        }
        Ok(dir)
    })
    .as_ref()
    .map_err(|e| Error::Extract(format!("ocr models: {e}")))
}

thread_local! {
    /// One initialised engine per language set and thread (initialising takes a while).
    static ENGINES: RefCell<Vec<(String, TesseractAPI)>> = const { RefCell::new(Vec::new()) };
}

/// OCR of RGB pixels (rows top to bottom, no padding).
pub fn ocr_rgb(width: u32, height: u32, rgb: &[u8], langs: &[&str]) -> Result<OcrText> {
    if width == 0 || height == 0 {
        return Ok(OcrText::default());
    }
    let code = codes(langs);
    ENGINES.with(|cell| {
        let mut engines = cell.borrow_mut();
        let i = match engines.iter().position(|(c, _)| *c == code) {
            Some(i) => i,
            None => {
                let api = TesseractAPI::new();
                api.init(data_dir()?, &code).map_err(terr)?;
                engines.push((code.clone(), api));
                engines.len() - 1
            }
        };
        let api = &engines[i].1;
        api.set_image(rgb, width as i32, height as i32, 3, 3 * width as i32).map_err(terr)?;
        api.set_source_resolution(300).map_err(terr)?;
        let text = api.get_utf8_text().map_err(terr)?;
        let words = parse_tsv(&api.get_tsv_text(0).map_err(terr)?);
        Ok(OcrText { text: clean_thai(&text), words })
    })
}

/// Words from Tesseract's TSV output (level 5 rows: `... left top width height conf text`).
fn parse_tsv(tsv: &str) -> Vec<OcrWord> {
    tsv.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 12 || f[0] != "5" || f[11].trim().is_empty() {
                return None;
            }
            let n = |i: usize| f[i].parse::<u32>().ok();
            Some(OcrWord { text: clean_thai(f[11]), left: n(6)?, top: n(7)?, width: n(8)?, height: n(9)? })
        })
        .collect()
}

pub fn is_thai(c: char) -> bool {
    ('\u{0E01}'..='\u{0E5B}').contains(&c)
}

/// Tesseract's Thai output has a space between almost every Thai word or syllable (Thai is
/// written without them) and spells SARA AM as NIKHAHIT + SARA AA. Fix both, then NFC.
pub fn clean_thai(s: &str) -> String {
    let s = s.replace("\u{0E4D}\u{0E32}", "\u{0E33}");
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ' ' {
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if out.chars().last().is_some_and(is_thai) && chars.get(j).copied().is_some_and(is_thai) {
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thai_spaces_and_sara_am_are_fixed() {
        assert_eq!(clean_thai("บัตร ประจ\u{0E4D}\u{0E32} ตัว ประชาชน"), "บัตรประจำตัวประชาชน");
        // Spaces next to Latin text and digits stay.
        assert_eq!(clean_thai("ชื่อ Name นาย สมชาย 1234"), "ชื่อ Name นายสมชาย 1234");
        assert_eq!(clean_thai("Account 5550-1234\n"), "Account 5550-1234\n");
        // A line break between Thai lines is not a space.
        assert_eq!(clean_thai("ไทย\nไทย"), "ไทย\nไทย");
    }

    #[test]
    fn language_codes() {
        assert_eq!(codes(&[]), "eng+tha");
        assert_eq!(codes(&["en-US"]), "eng");
        assert_eq!(codes(&["th"]), "tha");
        assert_eq!(codes(&["fr"]), "eng+tha");
        assert_eq!(languages(), vec!["en".to_string(), "th".to_string()]);
    }

    #[test]
    fn tsv_words_have_boxes() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                   4\t1\t1\t1\t1\t0\t10\t10\t100\t20\t-1\t\n\
                   5\t1\t1\t1\t1\t1\t10\t12\t40\t18\t96.5\tNorthwind\n";
        assert_eq!(parse_tsv(tsv), vec![OcrWord { text: "Northwind".into(), left: 10, top: 12, width: 40, height: 18 }]);
    }

    /// A rendered bill page reads as English text.
    #[test]
    fn tesseract_reads_a_rendered_page() {
        let pdf = crate::locked_pdf::tests::bill_pdf(false);
        let page = super::super::pdfium::render_page(&pdf, 0, 1700, None).unwrap();
        let rgb: Vec<u8> = page.bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
        let t = ocr_rgb(page.width, page.height, &rgb, &["en"]).unwrap();
        assert!(t.text.contains("Northwind Electric"), "{}", t.text);
        assert!(t.words.iter().any(|w| w.text == "Northwind" && w.width > 0));
    }
}
