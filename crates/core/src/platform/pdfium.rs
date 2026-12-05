//! PDF pages through pdfium (the PDF engine in Chrome), loaded at run time from the library the
//! app bundles (`scripts/fetch-pdfium.mjs`). Faster than the Windows renderer, and it opens
//! AES-256 PDFs, which Windows cannot.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use pdfium_render::prelude::*;

use crate::error::{Error, Result};

/// What a PDF needs when pdfium could not be loaded (outside Windows, which falls back to WinRT).
pub const MISSING: &str = "PDF pages cannot be shown because the pdfium library is missing";

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static PDFIUM: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();

pub fn set_dir(dir: PathBuf) {
    if let Ok(mut d) = DIR.lock() {
        *d = Some(dir);
    }
}

/// Folders that may hold the library, in order: `DOSSIER_PDFIUM_DIR` (dev and tests, set by
/// `.cargo/config.toml`), the app's resource folder, then the usual places next to the program
/// in a Windows install, a macOS bundle (Contents/Frameworks) and a Linux package.
fn candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = std::env::var_os("DOSSIER_PDFIUM_DIR") {
        dirs.push(PathBuf::from(d));
    }
    if let Ok(d) = DIR.lock()
        && let Some(d) = d.clone()
    {
        dirs.push(d);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin) = exe.parent()
    {
        for rel in ["", "pdfium", "resources/pdfium", "../Frameworks", "../Resources/pdfium", "../lib/Dossier/pdfium", "../lib/dossier/pdfium"] {
            dirs.push(bin.join(rel));
        }
    }
    dirs
}

fn pdfium() -> Result<&'static Pdfium> {
    PDFIUM
        .get_or_init(|| {
            let mut why = "not found".to_string();
            for dir in candidates() {
                let lib = Pdfium::pdfium_platform_library_name_at_path(&dir);
                if !lib.is_file() {
                    continue;
                }
                match Pdfium::bind_to_library(&lib) {
                    Ok(b) => return Ok(Pdfium::new(b)),
                    Err(e) => why = format!("{e:?}"),
                }
            }
            Err(why)
        })
        .as_ref()
        .map_err(|why| Error::Extract(format!("{MISSING} ({why})")))
}

pub fn available() -> bool {
    pdfium().is_ok()
}

fn open<'a>(p: &'a Pdfium, bytes: &'a [u8], password: Option<&str>) -> Result<PdfDocument<'a>> {
    p.load_pdf_from_byte_slice(bytes, password).map_err(|e| open_error(&e, password.is_some()))
}

/// The password cases become the errors the UI offers "Enter password…" for.
fn open_error(e: &PdfiumError, with_password: bool) -> Error {
    match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            if with_password {
                Error::WrongPassword
            } else {
                Error::NeedsPassword
            }
        }
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError | PdfiumInternalError::FileError) => Error::Extract("this PDF is damaged or not a real PDF".into()),
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::SecurityError) => Error::Extract("this PDF uses an encryption that cannot be opened".into()),
        other => Error::Extract(format!("render pdf: {other:?}")),
    }
}

/// Opaque BGRA pixels, rows top to bottom, no padding.
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

fn raster(bmp: &PdfBitmap) -> Result<Raster> {
    let (w, h) = (bmp.width().max(0) as usize, bmp.height().max(0) as usize);
    let raw = bmp.as_raw_bytes();
    if w == 0 || h == 0 || raw.len() < w * h * 4 {
        return Err(Error::Extract("render pdf: empty page".into()));
    }
    let stride = raw.len() / h;
    let mut bgra = Vec::with_capacity(w * h * 4);
    for row in raw.chunks_exact(stride).take(h) {
        bgra.extend_from_slice(&row[..w * 4]);
    }
    Ok(Raster { width: w as u32, height: h as u32, bgra })
}

fn config(width: u32) -> PdfRenderConfig {
    // A very tall page (a receipt) is capped at three widths high rather than using huge memory.
    PdfRenderConfig::new().set_target_width(width as Pixels).set_maximum_height((width * 3) as Pixels).render_form_data(true)
}

pub fn page_count(bytes: &[u8], password: Option<&str>) -> Result<u32> {
    let doc = open(pdfium()?, bytes, password)?;
    Ok(doc.pages().len() as u32)
}

pub fn render(bytes: &[u8], password: Option<&str>, width: u32, max_pages: u32) -> Result<(u32, Vec<Raster>)> {
    let doc = open(pdfium()?, bytes, password)?;
    let pages = doc.pages();
    let count = pages.len() as u32;
    let cfg = config(width);
    let mut out = Vec::new();
    for page in pages.iter().take(max_pages as usize) {
        let bmp = page.render_with_config(&cfg).map_err(|e| Error::Extract(format!("render pdf: {e:?}")))?;
        out.push(raster(&bmp)?);
    }
    Ok((count, out))
}

pub fn render_page(bytes: &[u8], page: u32, width: u32, password: Option<&str>) -> Result<Raster> {
    let doc = open(pdfium()?, bytes, password)?;
    let pages = doc.pages();
    if page >= pages.len() as u32 {
        return Err(Error::Extract(format!("this PDF has no page {}", page + 1)));
    }
    let p = pages.get(page as PdfPageIndex).map_err(|e| Error::Extract(format!("render pdf: {e:?}")))?;
    let bmp = p.render_with_config(&config(width)).map_err(|e| Error::Extract(format!("render pdf: {e:?}")))?;
    raster(&bmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_errors_map_to_the_ui_errors() {
        let pw = PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError);
        assert!(matches!(open_error(&pw, false), Error::NeedsPassword));
        assert!(matches!(open_error(&pw, true), Error::WrongPassword));
        let bad = PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError);
        assert!(open_error(&bad, false).to_string().contains("damaged"));
    }

    #[test]
    fn pages_render_at_the_asked_width() {
        let pdf = crate::locked_pdf::tests::bill_pdf(false);
        assert_eq!(page_count(&pdf, None).unwrap(), 1);
        let r = render_page(&pdf, 0, 612, None).unwrap();
        assert_eq!((r.width, r.height), (612, 792));
        assert_eq!(r.bgra.len(), 612 * 792 * 4);
        // The page is white with dark text.
        assert_eq!(&r.bgra[..4], &[255, 255, 255, 255]);
        assert!(r.bgra.as_chunks::<4>().0.iter().any(|p| p[0] < 80));
        assert!(render_page(&pdf, 1, 100, None).is_err());
    }

    /// AES-256 (PDF 2.0, revision 6): the Windows renderer cannot open these at all.
    #[test]
    fn an_aes256_pdf_opens_with_its_password() {
        use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
        let mut doc = lopdf::Document::load_mem(&crate::locked_pdf::tests::bill_pdf(false)).unwrap();
        let filter: std::sync::Arc<dyn CryptFilter> = std::sync::Arc::new(Aes256CryptFilter);
        let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V5 {
            encrypt_metadata: true,
            crypt_filters: std::collections::BTreeMap::from([(b"StdCF".to_vec(), filter)]),
            file_encryption_key: &[7u8; 32],
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: "owner-aes",
            user_password: "user-aes",
            permissions: lopdf::Permissions::all(),
        })
        .unwrap();
        doc.encrypt(&state).unwrap();
        let mut pdf = Vec::new();
        doc.save_to(&mut pdf).unwrap();
        assert!(matches!(page_count(&pdf, None), Err(Error::NeedsPassword)));
        assert!(matches!(page_count(&pdf, Some("guess")), Err(Error::WrongPassword)));
        let r = render_page(&pdf, 0, 300, Some("user-aes")).unwrap();
        assert!(r.bgra.as_chunks::<4>().0.iter().any(|p| p[0] < 80), "the text is drawn");
        #[cfg(windows)]
        assert!(super::super::windows::render_pdf_with(&pdf, Some("user-aes"), 300, 1).is_err(), "WinRT cannot open AES-256");
    }

    #[test]
    fn a_locked_pdf_asks_for_its_password() {
        let pdf = crate::locked_pdf::tests::locked_pdf();
        assert!(matches!(page_count(&pdf, None), Err(Error::NeedsPassword)));
        assert!(matches!(page_count(&pdf, Some("guess")), Err(Error::WrongPassword)));
        assert_eq!(page_count(&pdf, Some(crate::locked_pdf::tests::PASSWORD)).unwrap(), 1);
    }
}
