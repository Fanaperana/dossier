//! macOS: images through ImageIO, which reads JPEG, PNG, TIFF, WebP, GIF, BMP and HEIC with the
//! system codecs and applies the EXIF orientation. The pixels are then handled like on Linux.

use image::RgbaImage;
use objc2_core_foundation::{CFData, CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo};
use objc2_image_io::{kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize, CGImageSource};

use crate::error::{Error, Result};

const HEIC_FAILED: &str = "this iPhone photo could not be decoded. It may be damaged";
/// Longest side decoded; larger photos are scaled down to this while decoding.
const MAX_PX: i32 = 8192;

pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    let heif = super::is_heif(bytes);
    let fail = || Error::Extract(if heif { HEIC_FAILED } else { "this image is damaged or in a format macOS cannot read" }.into());
    let data = CFData::from_bytes(bytes);
    // SAFETY: ImageIO reads the CFData it was given; the options dictionary holds CF values.
    let src = unsafe { CGImageSource::with_data(&data, None) }.ok_or_else(fail)?;
    let yes = CFNumber::new_i32(1);
    let px = CFNumber::new_i32(MAX_PX);
    // SAFETY: the keys are ImageIO's exported constant strings.
    let keys: [&CFString; 3] = unsafe { [kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize] };
    let vals: [&CFType; 3] = [yes.as_ref(), yes.as_ref(), px.as_ref()];
    let opts = CFDictionary::<CFString, CFType>::from_slices(&keys, &vals);
    // A "thumbnail" with the transform applied is the whole picture, upright.
    let img = unsafe { src.thumbnail_at_index(0, Some(opts.as_opaque())) }.ok_or_else(fail)?;
    let (w, h) = (CGImage::width(Some(&img)), CGImage::height(Some(&img)));
    if w == 0 || h == 0 {
        return Err(fail());
    }
    let mut buf = vec![0u8; w * h * 4];
    let space = CGColorSpace::new_device_rgb().ok_or_else(fail)?;
    // SAFETY: `buf` holds `h` rows of `w * 4` bytes and outlives the context, dropped below.
    let ctx = unsafe { CGBitmapContextCreate(buf.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&space), CGImageAlphaInfo::PremultipliedLast.0) }.ok_or_else(fail)?;
    let rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w as f64, h as f64));
    // White first, so transparent pixels come out white and the alpha is 255 everywhere.
    CGContext::set_rgb_fill_color(Some(&ctx), 1.0, 1.0, 1.0, 1.0);
    CGContext::fill_rect(Some(&ctx), rect);
    CGContext::draw_image(Some(&ctx), rect, Some(&img));
    drop(ctx);
    RgbaImage::from_raw(w as u32, h as u32, buf).ok_or_else(fail)
}
