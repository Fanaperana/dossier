//! Linux (and other Unix): images through the `image` crate, HEIC/HEIF through the system
//! libheif when it is installed. libheif is loaded at run time, so it stays an optional package
//! (it is LGPL and its HEVC decoder carries patents) and any version from 1.12 works.

use image::RgbaImage;

use crate::error::Result;

/// What a HEIC photo needs when libheif is not installed.
pub const HEIF_MISSING: &str = "HEIC photos need libheif: install it (for example `sudo apt install libheif1`) to read iPhone photos";

pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    if super::is_heif(bytes) {
        #[cfg(feature = "heif")]
        {
            return heif::decode(bytes);
        }
        #[cfg(not(feature = "heif"))]
        {
            return Err(crate::error::Error::Extract(HEIF_MISSING.into()));
        }
    }
    super::raster::decode_common(bytes)
}

#[cfg(feature = "heif")]
mod heif {
    use std::ffi::{c_char, c_int, c_void};
    use std::ptr::{null, null_mut};
    use std::sync::OnceLock;

    use image::RgbaImage;
    use libloading::Library;

    use super::HEIF_MISSING;
    use crate::error::{Error, Result};

    const HEVC_FAILED: &str = "this iPhone photo could not be decoded. It may be damaged, or libheif may need its HEVC decoder (libde265)";

    /// `struct heif_error`, returned by value.
    #[repr(C)]
    struct HeifError {
        code: c_int,
        subcode: c_int,
        message: *const c_char,
    }

    // Values from libheif's heif.h (stable since 1.0).
    const COLORSPACE_RGB: c_int = 1;
    const CHROMA_INTERLEAVED_RGBA: c_int = 11;
    const CHANNEL_INTERLEAVED: c_int = 10;

    type Ptr = *mut c_void;

    struct Api {
        context_alloc: unsafe extern "C" fn() -> Ptr,
        context_free: unsafe extern "C" fn(Ptr),
        read_from_memory: unsafe extern "C" fn(Ptr, *const c_void, usize, *const c_void) -> HeifError,
        primary_handle: unsafe extern "C" fn(Ptr, *mut Ptr) -> HeifError,
        handle_release: unsafe extern "C" fn(Ptr),
        decode_image: unsafe extern "C" fn(Ptr, *mut Ptr, c_int, c_int, *const c_void) -> HeifError,
        image_width: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        image_height: unsafe extern "C" fn(Ptr, c_int) -> c_int,
        plane: unsafe extern "C" fn(Ptr, c_int, *mut c_int) -> *const u8,
        image_release: unsafe extern "C" fn(Ptr),
        _lib: Library,
    }

    fn load() -> Option<Api> {
        for name in ["libheif.so.1", "libheif.so"] {
            // SAFETY: loading the system libheif; its initialisers have no preconditions.
            let Ok(lib) = (unsafe { Library::new(name) }) else { continue };
            // SAFETY: each symbol is looked up with the signature heif.h declares for it.
            let api = unsafe {
                // libheif 1.13+ wants heif_init before use (it loads the decoder plugins).
                if let Ok(init) = lib.get::<unsafe extern "C" fn(*const c_void) -> HeifError>(b"heif_init\0") {
                    let _ = init(null());
                }
                Api {
                    context_alloc: *lib.get(b"heif_context_alloc\0").ok()?,
                    context_free: *lib.get(b"heif_context_free\0").ok()?,
                    read_from_memory: *lib.get(b"heif_context_read_from_memory_without_copy\0").ok()?,
                    primary_handle: *lib.get(b"heif_context_get_primary_image_handle\0").ok()?,
                    handle_release: *lib.get(b"heif_image_handle_release\0").ok()?,
                    decode_image: *lib.get(b"heif_decode_image\0").ok()?,
                    image_width: *lib.get(b"heif_image_get_width\0").ok()?,
                    image_height: *lib.get(b"heif_image_get_height\0").ok()?,
                    plane: *lib.get(b"heif_image_get_plane_readonly\0").ok()?,
                    image_release: *lib.get(b"heif_image_release\0").ok()?,
                    _lib: lib,
                }
            };
            return Some(api);
        }
        None
    }

    fn api() -> Option<&'static Api> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(load).as_ref()
    }

    /// Frees what libheif allocated, whatever path the decode takes.
    struct Owned<'a>(&'a Api, Ptr, Ptr, Ptr);

    impl Drop for Owned<'_> {
        fn drop(&mut self) {
            // SAFETY: each pointer is null or was returned by the matching libheif allocator.
            unsafe {
                if !self.3.is_null() {
                    (self.0.image_release)(self.3);
                }
                if !self.2.is_null() {
                    (self.0.handle_release)(self.2);
                }
                if !self.1.is_null() {
                    (self.0.context_free)(self.1);
                }
            }
        }
    }

    /// The primary picture, upright (libheif applies the HEIF rotation and mirror boxes).
    pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
        let Some(a) = api() else { return Err(Error::Extract(HEIF_MISSING.into())) };
        let damaged = || Error::Extract(HEVC_FAILED.into());
        // SAFETY: libheif's documented call sequence; `bytes` outlives the context (freed by
        // `Owned` before this function returns) and the plane is copied before release.
        unsafe {
            let mut o = Owned(a, (a.context_alloc)(), null_mut(), null_mut());
            if o.1.is_null() || (a.read_from_memory)(o.1, bytes.as_ptr().cast(), bytes.len(), null()).code != 0 {
                return Err(damaged());
            }
            if (a.primary_handle)(o.1, &mut o.2).code != 0 || (a.decode_image)(o.2, &mut o.3, COLORSPACE_RGB, CHROMA_INTERLEAVED_RGBA, null()).code != 0 {
                return Err(damaged());
            }
            let (w, h) = ((a.image_width)(o.3, CHANNEL_INTERLEAVED), (a.image_height)(o.3, CHANNEL_INTERLEAVED));
            let mut stride: c_int = 0;
            let plane = (a.plane)(o.3, CHANNEL_INTERLEAVED, &mut stride);
            if plane.is_null() || w <= 0 || h <= 0 || (stride as i64) < w as i64 * 4 {
                return Err(damaged());
            }
            let (w, h, stride) = (w as usize, h as usize, stride as usize);
            let mut px = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                px.extend_from_slice(std::slice::from_raw_parts(plane.add(y * stride), w * 4));
            }
            RgbaImage::from_raw(w as u32, h as u32, px).ok_or_else(damaged)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A HEIF header with no picture after it.
    fn heic_header() -> Vec<u8> {
        let mut b = vec![0, 0, 0, 0x18];
        b.extend_from_slice(b"ftypheic\0\0\0\0mif1heic");
        b.extend_from_slice(&[0u8; 64]);
        b
    }

    #[test]
    fn an_unreadable_heic_file_gets_an_actionable_message() {
        let msg = decode(&heic_header()).map(|_| ()).expect_err("cannot decode").to_string();
        // Without libheif: how to install it. With it: what went wrong.
        assert!(msg.contains("libheif"), "{msg}");
    }

    /// A real HEIC photo when one is given (`DOSSIER_TEST_HEIC=path`) and libheif is installed.
    #[cfg(feature = "heif")]
    #[test]
    fn a_heic_photo_decodes_when_libheif_is_installed() {
        let Some(path) = std::env::var_os("DOSSIER_TEST_HEIC") else { return };
        let img = match decode(&std::fs::read(path).unwrap()) {
            Err(e) if e.to_string() == format!("cannot read this file: {HEIF_MISSING}") => return,
            r => r.unwrap(),
        };
        assert!(img.width() > 0 && img.height() > 0);
    }
}
