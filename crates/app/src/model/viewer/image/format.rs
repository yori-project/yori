//! Which raster format a file's own bytes say it is, whatever its name.

use image::ImageFormat as DecoderFormat;
use std::path::Path;

/// Supported raster image formats decoded natively in the file viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// PNG raster image.
    Png,
    /// JPEG raster image.
    Jpeg,
    /// WebP raster image.
    Webp,
    /// GIF image (first frame rendered with total frame count).
    Gif,
    /// Windows BMP bitmap.
    Bmp,
    /// Windows ICO icon.
    Ico,
}

impl ImageFormat {
    /// Short uppercase format label for the viewer pane bar.
    pub fn label(self) -> &'static str {
        match self {
            ImageFormat::Png => "PNG",
            ImageFormat::Jpeg => "JPEG",
            ImageFormat::Webp => "WebP",
            ImageFormat::Gif => "GIF",
            ImageFormat::Bmp => "BMP",
            ImageFormat::Ico => "ICO",
        }
    }

    pub(super) fn decoder(self) -> DecoderFormat {
        match self {
            ImageFormat::Png => DecoderFormat::Png,
            ImageFormat::Jpeg => DecoderFormat::Jpeg,
            ImageFormat::Webp => DecoderFormat::WebP,
            ImageFormat::Gif => DecoderFormat::Gif,
            ImageFormat::Bmp => DecoderFormat::Bmp,
            ImageFormat::Ico => DecoderFormat::Ico,
        }
    }
}

/// What a file of each format that has a magic of its own starts with.
const MAGICS: [(&[u8], ImageFormat); 4] = [
    (b"\x89PNG\r\n\x1a\n", ImageFormat::Png),
    (&[0xFF, 0xD8, 0xFF], ImageFormat::Jpeg),
    (b"GIF87a", ImageFormat::Gif),
    (b"GIF89a", ImageFormat::Gif),
];

/// Sniff a supported raster image format from magic bytes (never trusting file
/// extension alone for non-image payloads).
pub fn sniff_format(path: &Path, bytes: &[u8]) -> Option<ImageFormat> {
    if let Some((_, format)) = MAGICS.iter().find(|(magic, _)| bytes.starts_with(magic)) {
        return Some(*format);
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12).is_some_and(|kind| kind == b"WEBP") {
        return Some(ImageFormat::Webp);
    }
    if has_bmp_header(bytes) {
        return Some(ImageFormat::Bmp);
    }
    has_ico_header(path, bytes).then_some(ImageFormat::Ico)
}

/// Whether `bytes` start as an icon's, whose magic is so plain that the file's
/// name or a count of pictures must say so too.
fn has_ico_header(path: &Path, bytes: &[u8]) -> bool {
    let Some(count) = bytes.get(4..6).filter(|_| bytes.starts_with(&[0x00, 0x00, 0x01, 0x00])) else { return false };
    let named_ico = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ico"));
    named_ico || count != [0, 0]
}

/// The length of a BMP's file header, which its bitmap (DIB) header follows.
const BMP_FILE_HEADER: u32 = 14;
/// The oldest bitmap header, whose fields after the sizes are narrower.
const BMP_CORE_HEADER: u32 = 12;

/// Whether `bytes` start with a BMP's two headers. Its magic is two letters
/// that text may start with too, so the sizes and the bit depth after it
/// must be a bitmap's.
fn has_bmp_header(bytes: &[u8]) -> bool {
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (true, Some(file_size), Some(pixels_at), Some(dib_size)) =
        (bytes.starts_with(b"BM"), u32_at(2), u32_at(10), u32_at(14))
    else {
        return false;
    };
    if !matches!(dib_size, BMP_CORE_HEADER | 16 | 40 | 52 | 56 | 64 | 108 | 124) {
        return false;
    }
    let headers = BMP_FILE_HEADER + dib_size;
    let depth = u16_at(if dib_size == BMP_CORE_HEADER { 24 } else { 28 });
    // Some writers leave the file's size as nothing.
    (file_size == 0 || file_size >= headers)
        && pixels_at >= headers
        && matches!(depth, Some(1 | 2 | 4 | 8 | 16 | 24 | 32))
}
