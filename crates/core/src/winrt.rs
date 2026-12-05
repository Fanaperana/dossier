//! Windows built-ins: image decoding (JPEG, PNG, HEIC with the codec, TIFF, BMP, WebP), PDF page
//! rendering and OCR. No extra install is needed; OCR languages come from Windows language packs.

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapRotation, BitmapTransform, ColorManagementMode, ExifOrientationMode, SoftwareBitmap,
};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::core::HSTRING;

use crate::error::{Error, Result};

fn ensure_init() {
    thread_local!(static INIT: () = {
        // Fails harmlessly when the thread is already initialized (for example the UI thread).
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    });
    INIT.with(|_| {});
}

fn werr(what: &str) -> impl Fn(windows::core::Error) -> Error + '_ {
    move |e| Error::Extract(format!("{what}: {}", e.message()))
}

/// Opening a PDF fails with a bare HRESULT for the two common cases; say what they mean.
fn pdf_open_err(e: windows::core::Error, with_password: bool) -> Error {
    const WRONG_PASSWORD: u32 = 0x8007_052B;
    if e.code().0 as u32 == WRONG_PASSWORD {
        if with_password { Error::WrongPassword } else { Error::NeedsPassword }
    } else if e.message().trim().is_empty() {
        Error::Extract("this PDF is damaged or not a real PDF".into())
    } else {
        Error::Extract(format!("render pdf: {}", e.message()))
    }
}

/// HEIC and HEIF photos (iPhone) start with an ISO-BMFF `ftyp` box naming a HEIF brand.
pub fn is_heif(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && matches!(&bytes[8..12], b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"avif")
}

pub const HEIF_MISSING: &str = "Install HEIF Image Extensions from the Microsoft Store to read iPhone photos";
const HEVC_MISSING: &str = "this iPhone photo could not be decoded. It may be damaged, or Windows may need HEVC Video Extensions from the Microsoft Store";

/// True when a HEIF image decoder (the Microsoft Store extension) is installed.
fn heif_codec_installed() -> bool {
    let Ok(id) = BitmapDecoder::HeifDecoderId() else { return false };
    BitmapDecoder::GetDecoderInformationEnumerator().is_ok_and(|all| all.into_iter().any(|d| d.CodecId().is_ok_and(|c| c == id)))
}

/// Decoding fails with "component not found" when no codec knows the bytes. For an iPhone photo
/// that means the HEIF extension is missing, which the user can fix.
fn image_error(code: u32, heif: bool, heif_codec: bool, system: &str) -> Error {
    const COMPONENT_NOT_FOUND: u32 = 0x8898_2F50;
    let not_found = code == COMPONENT_NOT_FOUND;
    match (heif, not_found || !heif_codec) {
        (true, true) => Error::Extract(HEIF_MISSING.into()),
        // The HEIF container is known but its HEVC pictures did not decode.
        (true, false) => Error::Extract(HEVC_MISSING.into()),
        (false, _) if not_found => Error::Extract("this image is damaged or in a format Windows cannot read".into()),
        (false, _) => Error::Extract(format!("decode image: {system}")),
    }
}

fn to_stream(bytes: &[u8]) -> Result<InMemoryRandomAccessStream> {
    let e = werr("stream");
    let s = InMemoryRandomAccessStream::new().map_err(&e)?;
    let w = DataWriter::CreateDataWriter(&s).map_err(&e)?;
    w.WriteBytes(bytes).map_err(&e)?;
    w.StoreAsync().map_err(&e)?.join().map_err(&e)?;
    w.FlushAsync().map_err(&e)?.join().map_err(&e)?;
    w.DetachStream().map_err(&e)?;
    s.Seek(0).map_err(&e)?;
    Ok(s)
}

fn read_all(s: &InMemoryRandomAccessStream) -> Result<Vec<u8>> {
    let e = werr("stream");
    let size = s.Size().map_err(&e)? as u32;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0).map_err(&e)?).map_err(&e)?;
    r.LoadAsync(size).map_err(&e)?.join().map_err(&e)?;
    let mut buf = vec![0u8; size as usize];
    r.ReadBytes(&mut buf).map_err(&e)?;
    Ok(buf)
}

/// A decoded image, upright (EXIF orientation applied).
pub struct Image {
    decoder: BitmapDecoder,
    pub width: u32,
    pub height: u32,
    heif: bool,
}

pub fn decode(bytes: &[u8]) -> Result<Image> {
    ensure_init();
    let stream = to_stream(bytes)?;
    let heif = is_heif(bytes);
    let open_err = |x: windows::core::Error| image_error(x.code().0 as u32, heif, heif && heif_codec_installed(), &x.message());
    let decoder = BitmapDecoder::CreateAsync(&stream).and_then(|op| op.join()).map_err(open_err)?;
    let width = decoder.OrientedPixelWidth().map_err(open_err)?;
    let height = decoder.OrientedPixelHeight().map_err(open_err)?;
    Ok(Image { decoder, width, height, heif })
}

impl Image {
    /// A BGRA bitmap whose longest side is at most `max` pixels (never upscaled).
    pub fn bitmap(&self, max: u32) -> Result<SoftwareBitmap> {
        self.bitmap_turned(max, 0)
    }

    /// As `bitmap`, turned clockwise by `quarter_turns` x 90 degrees (after EXIF orientation).
    pub fn bitmap_turned(&self, max: u32, quarter_turns: u8) -> Result<SoftwareBitmap> {
        let e = werr("scale image");
        let scale = (max as f64 / self.width.max(self.height) as f64).min(1.0);
        let t = BitmapTransform::new().map_err(&e)?;
        // The transform scales the raw (unrotated) frame, so scale the raw dimensions.
        let (pw, ph) = (self.decoder.PixelWidth().map_err(&e)?, self.decoder.PixelHeight().map_err(&e)?);
        t.SetScaledWidth(((pw as f64 * scale).round() as u32).max(1)).map_err(&e)?;
        t.SetScaledHeight(((ph as f64 * scale).round() as u32).max(1)).map_err(&e)?;
        t.SetInterpolationMode(BitmapInterpolationMode::Fant).map_err(&e)?;
        let rotation = match quarter_turns % 4 {
            1 => BitmapRotation::Clockwise90Degrees,
            2 => BitmapRotation::Clockwise180Degrees,
            3 => BitmapRotation::Clockwise270Degrees,
            _ => BitmapRotation::None,
        };
        t.SetRotation(rotation).map_err(&e)?;
        // The pixels are decoded here, so a missing HEVC codec shows up here, not in `decode`.
        let heif = self.heif;
        let pixel_err = |x: windows::core::Error| if heif { image_error(x.code().0 as u32, true, heif_codec_installed(), &x.message()) } else { e(x) };
        self.decoder
            .GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)
            .map_err(pixel_err)?
            .join()
            .map_err(pixel_err)
    }

    pub fn jpeg(&self, max: u32) -> Result<Vec<u8>> {
        encode_jpeg(&self.bitmap(max)?)
    }

    pub fn jpeg_turned(&self, max: u32, quarter_turns: u8) -> Result<Vec<u8>> {
        encode_jpeg(&self.bitmap_turned(max, quarter_turns)?)
    }
}

pub fn encode_jpeg(bmp: &SoftwareBitmap) -> Result<Vec<u8>> {
    ensure_init();
    let e = werr("encode jpeg");
    // JPEG has no alpha: flatten to an ignored-alpha bitmap first.
    let flat = SoftwareBitmap::ConvertWithAlpha(bmp, BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore).map_err(&e)?;
    let out = InMemoryRandomAccessStream::new().map_err(&e)?;
    let enc = BitmapEncoder::CreateAsync(BitmapEncoder::JpegEncoderId().map_err(&e)?, &out).map_err(&e)?.join().map_err(&e)?;
    enc.SetSoftwareBitmap(&flat).map_err(&e)?;
    enc.FlushAsync().map_err(&e)?.join().map_err(&e)?;
    read_all(&out)
}

/// OCR languages installed on this PC (BCP-47 tags such as `en-US`, `th-TH`).
pub fn ocr_languages() -> Vec<String> {
    ensure_init();
    OcrEngine::AvailableRecognizerLanguages()
        .map(|v| v.into_iter().filter_map(|l| l.LanguageTag().ok()).map(|t| t.to_string()).collect())
        .unwrap_or_default()
}

/// Run OCR with every installed language (up to 4) and keep the result with the most letters.
pub fn ocr(bmp: &SoftwareBitmap) -> Result<String> {
    ocr_with(bmp, &ocr_languages().into_iter().take(4).collect::<Vec<_>>())
}

/// One fast OCR pass (English when installed), to compare page orientations.
pub fn ocr_quick(bmp: &SoftwareBitmap) -> Result<String> {
    let langs = ocr_languages();
    let one = langs.iter().find(|l| l.starts_with("en")).or(langs.first()).cloned();
    ocr_with(bmp, one.as_slice())
}

fn ocr_with(bmp: &SoftwareBitmap, langs: &[String]) -> Result<String> {
    ensure_init();
    let e = werr("ocr");
    let max = OcrEngine::MaxImageDimension().map_err(&e)?;
    let (w, h) = (bmp.PixelWidth().map_err(&e)? as u32, bmp.PixelHeight().map_err(&e)? as u32);
    if w.max(h) > max {
        return Err(Error::Extract(format!("image is larger than the OCR limit of {max} px")));
    }
    let mut best = String::new();
    for tag in langs {
        let Ok(lang) = Language::CreateLanguage(&HSTRING::from(tag.as_str())) else { continue };
        let Ok(engine) = OcrEngine::TryCreateFromLanguage(&lang) else { continue };
        let result = engine.RecognizeAsync(bmp).map_err(&e)?.join().map_err(&e)?;
        let mut text = String::new();
        for line in result.Lines().map_err(&e)? {
            text.push_str(&line.Text().map_err(&e)?.to_string());
            text.push('\n');
        }
        if letters(&text) > letters(&best) {
            best = text;
        }
    }
    Ok(best)
}

fn letters(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphanumeric()).count()
}

/// Render PDF pages to PNG. Returns (page count, rendered pages).
pub fn render_pdf(bytes: &[u8], width: u32, max_pages: u32) -> Result<(u32, Vec<Vec<u8>>)> {
    render_pdf_with(bytes, None, width, max_pages)
}

/// As `render_pdf`, opening a protected PDF with `password` (kept in memory only).
pub fn render_pdf_with(bytes: &[u8], password: Option<&str>, width: u32, max_pages: u32) -> Result<(u32, Vec<Vec<u8>>)> {
    ensure_init();
    let e = werr("render pdf");
    let stream = to_stream(bytes)?;
    let doc = match password {
        Some(pw) => PdfDocument::LoadFromStreamWithPasswordAsync(&stream, &HSTRING::from(pw)).and_then(|op| op.join()),
        None => PdfDocument::LoadFromStreamAsync(&stream).and_then(|op| op.join()),
    }
    .map_err(|x| pdf_open_err(x, password.is_some()))?;
    let count = doc.PageCount().map_err(&e)?;
    let mut pages = Vec::new();
    for i in 0..count.min(max_pages) {
        let page = doc.GetPage(i).map_err(&e)?;
        let opts = PdfPageRenderOptions::new().map_err(&e)?;
        opts.SetDestinationWidth(width).map_err(&e)?;
        let out = InMemoryRandomAccessStream::new().map_err(&e)?;
        page.RenderWithOptionsToStreamAsync(&out, &opts).map_err(&e)?.join().map_err(&e)?;
        pages.push(read_all(&out)?);
    }
    Ok((count, pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A HEIF header with no picture after it: what an iPhone photo looks like to a PC without the codec.
    fn heic_header() -> Vec<u8> {
        let mut b = vec![0, 0, 0, 0x18];
        b.extend_from_slice(b"ftypheic\0\0\0\0mif1heic");
        b.extend_from_slice(&[0u8; 64]);
        b
    }

    #[test]
    fn heif_is_detected_by_its_header() {
        assert!(is_heif(&heic_header()));
        assert!(!is_heif(b"\xFF\xD8\xFF\xE0\0\x10JFIF\0"));
        assert!(!is_heif(b"short"));
    }

    #[test]
    fn a_missing_heif_codec_says_what_to_install() {
        let msg = image_error(0x8898_2F50, true, false, "The component cannot be found.").to_string();
        assert!(msg.contains(HEIF_MISSING), "{msg}");
        // No HEIF codec at all: whatever the error, the fix is the HEIF extension.
        assert!(image_error(0x8000_4005, true, false, "Unspecified error").to_string().contains(HEIF_MISSING));
        // The codec is there but the picture did not decode: damaged, or the HEVC codec is missing.
        assert!(image_error(0x8000_4005, true, true, "Unspecified error").to_string().contains("HEVC Video Extensions"));
        // Other images keep the generic messages.
        assert!(image_error(0x8898_2F50, false, false, "x").to_string().contains("damaged or in a format"));
        assert!(!image_error(0x8000_4005, false, true, "Unspecified error").to_string().contains("Microsoft Store"));
    }

    #[test]
    fn an_unreadable_heic_file_gets_an_actionable_message() {
        // With or without the HEIF extension on this PC, a broken iPhone photo never shows a raw HRESULT.
        let msg = decode(&heic_header()).and_then(|i| i.bitmap(64)).map(|_| ()).expect_err("cannot decode").to_string();
        assert!(msg.contains("Microsoft Store"), "{msg}");
    }

    #[test]
    fn pdf_password_errors_are_distinct() {
        let e = windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_052Bu32 as i32));
        assert!(matches!(pdf_open_err(e.clone(), false), Error::NeedsPassword));
        assert!(matches!(pdf_open_err(e, true), Error::WrongPassword));
    }
}
