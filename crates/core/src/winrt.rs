//! Windows built-ins: image decoding (JPEG, PNG, HEIC with the codec, TIFF, BMP, WebP), PDF page
//! rendering and OCR. No extra install is needed; OCR languages come from Windows language packs.

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode, SoftwareBitmap,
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
fn pdf_open_err(e: windows::core::Error) -> Error {
    const WRONG_PASSWORD: u32 = 0x8007_052B;
    if e.code().0 as u32 == WRONG_PASSWORD {
        Error::Extract("this PDF is protected with a password".into())
    } else if e.message().trim().is_empty() {
        Error::Extract("this PDF is damaged or not a real PDF".into())
    } else {
        Error::Extract(format!("render pdf: {}", e.message()))
    }
}

/// Decoding fails with "component not found" when no codec knows the bytes.
fn image_open_err(e: windows::core::Error) -> Error {
    const COMPONENT_NOT_FOUND: u32 = 0x8898_2F50;
    if e.code().0 as u32 == COMPONENT_NOT_FOUND {
        Error::Extract("this image is damaged or in a format Windows cannot read".into())
    } else {
        Error::Extract(format!("decode image: {}", e.message()))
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
}

pub fn decode(bytes: &[u8]) -> Result<Image> {
    ensure_init();
    let e = werr("decode image");
    let stream = to_stream(bytes)?;
    let decoder = BitmapDecoder::CreateAsync(&stream).and_then(|op| op.join()).map_err(image_open_err)?;
    let width = decoder.OrientedPixelWidth().map_err(&e)?;
    let height = decoder.OrientedPixelHeight().map_err(&e)?;
    Ok(Image { decoder, width, height })
}

impl Image {
    /// A BGRA bitmap whose longest side is at most `max` pixels (never upscaled).
    pub fn bitmap(&self, max: u32) -> Result<SoftwareBitmap> {
        let e = werr("scale image");
        let scale = (max as f64 / self.width.max(self.height) as f64).min(1.0);
        let t = BitmapTransform::new().map_err(&e)?;
        // The transform scales the raw (unrotated) frame, so scale the raw dimensions.
        let (pw, ph) = (self.decoder.PixelWidth().map_err(&e)?, self.decoder.PixelHeight().map_err(&e)?);
        t.SetScaledWidth(((pw as f64 * scale).round() as u32).max(1)).map_err(&e)?;
        t.SetScaledHeight(((ph as f64 * scale).round() as u32).max(1)).map_err(&e)?;
        t.SetInterpolationMode(BitmapInterpolationMode::Fant).map_err(&e)?;
        self.decoder
            .GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)
            .map_err(&e)?
            .join()
            .map_err(&e)
    }

    pub fn jpeg(&self, max: u32) -> Result<Vec<u8>> {
        encode_jpeg(&self.bitmap(max)?)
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
    ensure_init();
    let e = werr("ocr");
    let max = OcrEngine::MaxImageDimension().map_err(&e)?;
    let (w, h) = (bmp.PixelWidth().map_err(&e)? as u32, bmp.PixelHeight().map_err(&e)? as u32);
    if w.max(h) > max {
        return Err(Error::Extract(format!("image is larger than the OCR limit of {max} px")));
    }
    let mut best = String::new();
    let langs = ocr_languages();
    for tag in langs.iter().take(4) {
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
    ensure_init();
    let e = werr("render pdf");
    let stream = to_stream(bytes)?;
    let doc = PdfDocument::LoadFromStreamAsync(&stream).and_then(|op| op.join()).map_err(pdf_open_err)?;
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
