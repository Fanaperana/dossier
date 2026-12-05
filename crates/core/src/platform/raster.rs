//! Images on macOS and Linux: the decoded, upright pixels in memory, scaled, turned and encoded
//! with the `image` crate. (Windows keeps its WinRT image type with the same methods.)

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage, RgbaImage};

use crate::error::{Error, Result};

/// A decoded image, upright (EXIF or HEIF orientation applied).
pub struct Image {
    img: RgbaImage,
    pub width: u32,
    pub height: u32,
}

/// Pixels ready for OCR or JPEG encoding.
pub struct Bitmap(RgbaImage);

impl Bitmap {
    pub fn width(&self) -> u32 {
        self.0.width()
    }

    pub fn height(&self) -> u32 {
        self.0.height()
    }
}

impl Image {
    pub fn new(img: RgbaImage) -> Image {
        let (width, height) = img.dimensions();
        Image { img, width, height }
    }

    /// An image from opaque BGRA pixels (a rendered PDF page).
    pub fn from_bgra(width: u32, height: u32, bgra: &[u8]) -> Result<Image> {
        let rgba: Vec<u8> = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        RgbaImage::from_raw(width, height, rgba).map(Image::new).ok_or_else(|| Error::Extract("empty page image".into()))
    }

    /// A bitmap whose longest side is at most `max` pixels (never upscaled).
    pub fn bitmap(&self, max: u32) -> Result<Bitmap> {
        self.bitmap_turned(max, 0)
    }

    /// As `bitmap`, turned clockwise by `quarter_turns` x 90 degrees.
    pub fn bitmap_turned(&self, max: u32, quarter_turns: u8) -> Result<Bitmap> {
        let scale = (max as f64 / self.width.max(self.height) as f64).min(1.0);
        let small = if scale < 1.0 {
            let w = ((self.width as f64 * scale).round() as u32).max(1);
            let h = ((self.height as f64 * scale).round() as u32).max(1);
            imageops::resize(&self.img, w, h, FilterType::Triangle)
        } else {
            self.img.clone()
        };
        Ok(Bitmap(match quarter_turns % 4 {
            1 => imageops::rotate90(&small),
            2 => imageops::rotate180(&small),
            3 => imageops::rotate270(&small),
            _ => small,
        }))
    }

    pub fn jpeg(&self, max: u32) -> Result<Vec<u8>> {
        encode_jpeg(&self.bitmap(max)?)
    }

    pub fn jpeg_turned(&self, max: u32, quarter_turns: u8) -> Result<Vec<u8>> {
        encode_jpeg(&self.bitmap_turned(max, quarter_turns)?)
    }
}

/// RGB pixels with the alpha flattened onto white (JPEG and Tesseract have no alpha).
fn flatten(bmp: &Bitmap) -> RgbImage {
    let (w, h) = bmp.0.dimensions();
    let rgb = bmp
        .0
        .pixels()
        .flat_map(|p| {
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
            [mix(p[0]), mix(p[1]), mix(p[2])]
        })
        .collect();
    RgbImage::from_raw(w, h, rgb).unwrap_or_default()
}

pub fn rgb(bmp: &Bitmap) -> (u32, u32, Vec<u8>) {
    let img = flatten(bmp);
    (img.width(), img.height(), img.into_raw())
}

pub fn encode_jpeg(bmp: &Bitmap) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 88).encode_image(&flatten(bmp)).map_err(|e| Error::Extract(format!("encode jpeg: {e}")))?;
    Ok(out)
}

/// Decode with the `image` crate (JPEG, PNG, TIFF, WebP, BMP, GIF) and apply the EXIF orientation.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn decode_common(bytes: &[u8]) -> Result<RgbaImage> {
    let unreadable = || Error::Extract("this image is damaged or in a format Dossier cannot read".into());
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| unreadable())?;
    if reader.format().is_none() {
        return Err(unreadable());
    }
    let mut dec = reader.into_decoder().map_err(|_| unreadable())?;
    let orientation = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(|_| unreadable())?;
    img.apply_orientation(orientation);
    Ok(img.into_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 x 2 JPEG stored sideways with EXIF orientation 6 reads as 2 x 4.
    #[test]
    fn exif_orientation_is_applied() {
        let mut raw = Vec::new();
        JpegEncoder::new_with_quality(&mut raw, 95).encode_image(&RgbImage::from_pixel(4, 2, image::Rgb([200, 30, 30]))).unwrap();
        // Minimal EXIF APP1 after SOI: big-endian TIFF, one IFD entry, Orientation (0x0112) = 6.
        let tiff: [u8; 26] = [b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0];
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let mut jpg = raw[..2].to_vec();
        jpg.extend_from_slice(&[0xFF, 0xE1]);
        jpg.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        jpg.extend_from_slice(&app1);
        jpg.extend_from_slice(&raw[2..]);
        let img = Image::new(decode_common(&jpg).unwrap());
        assert_eq!((img.width, img.height), (2, 4));
        assert!(decode_common(b"not an image").unwrap_err().to_string().contains("damaged"));
    }

    #[test]
    fn bitmaps_scale_down_and_turn() {
        let img = Image::new(RgbaImage::from_pixel(400, 200, image::Rgba([0, 0, 0, 255])));
        let b = img.bitmap(100).unwrap();
        assert_eq!((b.width(), b.height()), (100, 50));
        let t = img.bitmap_turned(1000, 1).unwrap();
        assert_eq!((t.width(), t.height()), (200, 400), "never upscaled, turned");
        assert!(img.jpeg(50).unwrap().starts_with(&[0xFF, 0xD8]));
    }
}
