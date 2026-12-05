# Decision: how Dossier reads files on Windows, macOS and Linux

Date: 2026-12-05. Status: accepted.

## Context

Dossier read files through WinRT only (`crates/core/src/winrt.rs`): OCR, image decoding and PDF page
rendering. The app must run on Windows, macOS and Linux. Each candidate was measured on the fake fixtures
(10 OCR pages: 7 Latin, 2 Thai, 1 blank; 6 PDFs; JPEG/HEIC test images) in WSL Ubuntu 22.04 and on Windows
with an RTX 3060. Scripts and raw results: `E:\CODE\Agent\tmp-xplat` and `~/xplat-eval` in WSL.

## Measurements (summary)

OCR (CER = edit distance / length after normalising; recall = share of reference words found):

| Backend | Latin CER / recall | Thai CER / recall | ms per page Latin / Thai |
| --- | --- | --- | --- |
| WinRT (this PC has only en-US OCR) | 0.254 / 0.95 | 0.711 / 0.42 | 411 / 416 |
| ocrs 0.14 (pure Rust) | 0.207 / 0.89 | Latin only | 326 / 305 |
| Tesseract 5.5.5 static (tesseract-rs), tessdata_fast eng+tha | 0.222 / 0.86 | 0.134 / 0.88 | 203 / 133 |
| qwen3-vl:8b-instruct transcription, 1024 px | 0.007 / 0.99 | 0.072 / 0.97 | 2,707 / 3,860 |

PDF rendering, ms per document at 1024 px (WinRT includes its PNG encoding): pdfium 4-70, hayro 2-75,
WinRT 116-1,586. WinRT cannot open AES-256 PDFs at all and returns 0x80048040 for password-protected
AES-256 PDFs; pdfium and hayro render the first and report the password for the second.

Images: the `image` crate decodes JPEG/PNG/TIFF/WebP/BMP in 1-5 ms per 1.3 MP and applies EXIF
orientation. HEIC needs libheif (LGPL, HEVC patents) on Linux; macOS ImageIO and Windows WinRT decode HEIC
with OS-licensed codecs.

## Decision

| Area | Windows | macOS | Linux |
| --- | --- | --- | --- |
| PDF render | pdfium-render + bundled pdfium (replaces WinRT: faster, handles AES-256) | same | same |
| Images | WinRT (HEIC through the OS codec) | ImageIO (objc2-image-io; HEIC through the OS) | `image` crate; HEIC through system libheif ≥ 1.17 if present, else a clear message |
| OCR | WinRT; if the th-TH OCR pack is missing and Thai is likely, Tesseract | Tesseract | Tesseract 5.5.5 static (tesseract-rs), tessdata_fast eng+tha embedded |
| Thin or Thai text | qwen3-vl transcription pass (already installed, best accuracy) | same | same |
| PDF text layer | pdf-extract (unchanged) | same | same |

All of this sits behind one `platform` module in `dossier-core` with the same three functions on every OS
(`ocr`, `decode_image`, `render_pdf_page`), so nothing above it changes.

Why not Apple Vision on macOS: Apple does not document Thai support, a regression was reported in 26.7,
and it cannot be run here. Tesseract gives the same results on macOS and Linux and is checked in CI.
Apple Vision can be added later behind the same function, with a runtime language check.

Why not ocrs: no Thai. Why not MuPDF or Poppler: AGPL and GPL. Why not hayro as the main renderer: its
README warns of timeouts and out-of-memory on hostile files; it stays a possible pure-Rust fallback.

## Consequences

- pdfium (4 MB compressed per platform) is bundled as a Tauri resource per OS and loaded from the resource
  folder; on macOS it goes in Contents/Frameworks and is signed with the app.
- Tesseract adds about 5 MB of code and 5 MB of language data (embedded), and a C++ build step.
- Tesseract's Thai output needs a clean-up pass (spaces between Thai characters, "ํา" to "ำ").
- Renderers run with a time limit; AI calls retry once on a transient Ollama error.
- CI runs build and tests on Windows, macOS and Linux. Linux is also run for real in WSL.

## Implementation notes (2026-12-05)

- libheif is loaded at run time (`dlopen` of `libheif.so.1`) instead of linked through libheif-rs:
  libheif-rs needs libheif 1.17 at build time, Ubuntu 22.04 ships 1.12, and linking would make
  libheif a hard dependency. Any libheif from 1.12 decodes HEIC this way (checked in WSL with 1.12).
- Windows without the Thai OCR pack: Windows OCR skips Thai lines and keeps the Latin ones cleanly,
  so its text cannot tell that Thai was missed. Tesseract therefore reads every page too and wins
  when at least 20% of its letters are Thai (Thai house book: 46 Latin letters before, 211 after).
- The time limit on renderers is not implemented yet.
