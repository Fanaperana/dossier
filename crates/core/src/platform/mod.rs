//! Reading files the same way on Windows, macOS and Linux: images (decoded upright), OCR and PDF
//! pages. Everything above this module uses only these functions and types.
//!
//! | | Windows | macOS | Linux |
//! | --- | --- | --- | --- |
//! | PDF pages | pdfium (WinRT when pdfium is missing) | pdfium | pdfium |
//! | Images | WinRT (HEIC with the Store codec) | ImageIO (HEIC built in) | `image` crate, HEIC through the system libheif |
//! | OCR | WinRT; Tesseract for Thai when the Thai OCR pack is missing | Tesseract | Tesseract |
//!
//! Why: `docs/decisions/cross-platform-reading.md`.

use std::path::PathBuf;

use crate::error::Result;

mod pdfium;
mod tesseract;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{Bitmap, Image};

#[cfg(not(windows))]
mod raster;
#[cfg(not(windows))]
pub use self::raster::{Bitmap, Image};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

pub use tesseract::clean_thai;

/// One word found by OCR, with its box in the bitmap's pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// What OCR read: the text (lines end with `\n`) and the words with their boxes.
#[derive(Clone, Debug, Default)]
pub struct OcrText {
    pub text: String,
    pub words: Vec<OcrWord>,
}

/// HEIC and HEIF photos (iPhone) start with an ISO-BMFF `ftyp` box naming a HEIF brand.
pub fn is_heif(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && matches!(&bytes[8..12], b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"avif")
}

/// Decode an image file (JPEG, PNG, HEIC, TIFF, BMP, WebP, GIF) upright: the EXIF or HEIF
/// orientation is applied.
pub fn decode_image(bytes: &[u8]) -> Result<Image> {
    #[cfg(windows)]
    {
        windows::decode(bytes)
    }
    #[cfg(target_os = "macos")]
    {
        macos::decode(bytes).map(Image::new)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::decode(bytes).map(Image::new)
    }
}

/// A JPEG of a bitmap (alpha flattened onto white).
pub fn encode_jpeg(bmp: &Bitmap) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        windows::encode_jpeg(bmp)
    }
    #[cfg(not(windows))]
    {
        raster::encode_jpeg(bmp)
    }
}

/// Languages OCR can read on this computer, as BCP-47 tags (`en-US`, `th-TH`, or `en`, `th` for
/// the built-in Tesseract models). On Windows, Thai is listed when Tesseract stands in for a
/// missing Windows Thai OCR pack.
pub fn ocr_languages() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut langs = windows::ocr_languages();
        if !langs.iter().any(|l| l.starts_with("th")) && tesseract::languages().iter().any(|l| l == "th") {
            langs.push("th".into());
        }
        langs
    }
    #[cfg(not(windows))]
    {
        tesseract::languages()
    }
}

/// Read the text in a bitmap. `langs` are BCP-47 tags or prefixes (`en`, `th-TH`); empty means
/// every installed language (the result with the most letters wins).
pub fn ocr(bmp: &Bitmap, langs: &[&str]) -> Result<OcrText> {
    #[cfg(windows)]
    {
        windows_ocr(bmp, langs)
    }
    #[cfg(not(windows))]
    {
        let (w, h, rgb) = raster::rgb(bmp);
        tesseract::ocr_rgb(w, h, &rgb, langs)
    }
}

/// One fast OCR pass in English (or the first language), to compare page orientations.
pub fn ocr_quick(bmp: &Bitmap) -> Result<OcrText> {
    #[cfg(windows)]
    {
        windows::ocr_quick(bmp)
    }
    #[cfg(not(windows))]
    {
        ocr(bmp, &["en"])
    }
}

/// Windows OCR, with Tesseract for Thai when Windows has no Thai OCR pack. Windows OCR without
/// Thai turns a Thai page into short Latin fragments; Tesseract's result is kept only when it
/// really reads as Thai.
#[cfg(windows)]
fn windows_ocr(bmp: &Bitmap, langs: &[&str]) -> Result<OcrText> {
    let native = windows::ocr_languages();
    let wanted: Vec<String> = if langs.is_empty() {
        native.iter().take(4).cloned().collect()
    } else {
        native.iter().filter(|n| langs.iter().any(|l| n.to_ascii_lowercase().starts_with(&l.to_ascii_lowercase()))).cloned().collect()
    };
    let mut read = if wanted.is_empty() { OcrText::default() } else { windows::ocr_with(bmp, &wanted)? };
    let thai_wanted = langs.is_empty() || langs.iter().any(|l| l.starts_with("th"));
    let thai_native = native.iter().any(|l| l.starts_with("th"));
    if thai_wanted && !thai_native && (wanted.is_empty() || thai_missed(&read.text)) {
        let (w, h, rgb) = windows::rgb(bmp)?;
        if let Ok(t) = tesseract::ocr_rgb(w, h, &rgb, &["en", "th"])
            && thai_share(&t.text) >= 0.2
        {
            read = t;
        }
    }
    Ok(read)
}

/// Could this Windows OCR text (read without a Thai pack) be a Thai page read as Latin? Such
/// text is mostly fragments: few of its letters are in real words.
#[cfg(windows)]
fn thai_missed(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count();
    letters < 40 || (word_letters(text) as f64) < letters as f64 * 0.75
}

/// Letters in word-like tokens (3 or more letters or digits).
pub fn word_letters(s: &str) -> usize {
    s.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| w.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && w.chars().all(|c| c.is_alphanumeric() || "-/.,:'".contains(c)))
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).count())
        .sum()
}

/// Thai characters as a share of all letters (0 when there are none).
pub fn thai_share(s: &str) -> f64 {
    let letters = s.chars().filter(|c| c.is_alphanumeric() || tesseract::is_thai(*c)).count();
    if letters == 0 {
        return 0.0;
    }
    s.chars().filter(|c| tesseract::is_thai(*c)).count() as f64 / letters as f64
}

/// Where the app bundle keeps pdfium (the Tauri resource folder). Call before the first PDF.
pub fn set_pdfium_dir(dir: PathBuf) {
    pdfium::set_dir(dir);
}

/// Is pdfium loaded (or loadable)?
pub fn pdfium_available() -> bool {
    pdfium::available()
}

/// Number of pages. Fails with `NeedsPassword` / `WrongPassword` for a protected PDF.
pub fn pdf_page_count(bytes: &[u8], password: Option<&str>) -> Result<u32> {
    #[cfg(windows)]
    if !pdfium::available() {
        return windows::render_pdf_with(bytes, password, 64, 0).map(|(n, _)| n);
    }
    pdfium::page_count(bytes, password)
}

/// One page (0-based) rendered `width` pixels wide.
pub fn render_pdf_page(bytes: &[u8], page: u32, width: u32, password: Option<&str>) -> Result<Image> {
    #[cfg(windows)]
    if !pdfium::available() {
        let (_, mut pages) = windows::render_pdf_with(bytes, password, width, page + 1)?;
        return match pages.pop() {
            Some(png) if pages.len() == page as usize => windows::decode(&png),
            _ => Err(crate::Error::Extract(format!("this PDF has no page {}", page + 1))),
        };
    }
    let r = pdfium::render_page(bytes, page, width, password)?;
    Image::from_bgra(r.width, r.height, &r.bgra)
}

/// The page count and the first `max_pages` pages rendered `width` pixels wide (one load).
pub fn render_pdf(bytes: &[u8], password: Option<&str>, width: u32, max_pages: u32) -> Result<(u32, Vec<Image>)> {
    #[cfg(windows)]
    if !pdfium::available() {
        let (n, pngs) = windows::render_pdf_with(bytes, password, width, max_pages)?;
        return Ok((n, pngs.iter().map(|p| windows::decode(p)).collect::<Result<_>>()?));
    }
    let (n, pages) = pdfium::render(bytes, password, width, max_pages)?;
    Ok((n, pages.iter().map(|r| Image::from_bgra(r.width, r.height, &r.bgra)).collect::<Result<_>>()?))
}

/// Render with the Windows PDF renderer (the fallback when pdfium is missing), for benchmarks.
#[cfg(windows)]
pub fn render_pdf_winrt(bytes: &[u8], password: Option<&str>, width: u32, max_pages: u32) -> Result<(u32, Vec<Vec<u8>>)> {
    windows::render_pdf_with(bytes, password, width, max_pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heif_is_detected_by_its_header() {
        let mut b = vec![0, 0, 0, 0x18];
        b.extend_from_slice(b"ftypheic\0\0\0\0mif1heic");
        assert!(is_heif(&b));
        assert!(!is_heif(b"\xFF\xD8\xFF\xE0\0\x10JFIF\0"));
        assert!(!is_heif(b"short"));
    }

    #[test]
    fn thai_share_counts_thai_letters() {
        assert_eq!(thai_share("hello"), 0.0);
        assert!(thai_share("บัตรประจำตัวประชาชน ID 1234") > 0.6);
        assert_eq!(thai_share(""), 0.0);
    }

    #[test]
    fn ocr_reads_both_languages_everywhere() {
        let langs = ocr_languages();
        assert!(langs.iter().any(|l| l.starts_with("en")), "{langs:?}");
        assert!(langs.iter().any(|l| l.starts_with("th")), "{langs:?}");
    }
}
