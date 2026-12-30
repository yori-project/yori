//! Bounded off-thread decoding of raster images for the file viewer (`PNG`,
//! `JPEG`, `WebP`, `GIF`, `BMP`, `ICO`).

mod format;
mod gif_frames;

use crate::language::messages::files;
use crate::language::{Said, Theirs};
pub use format::{ImageFormat, sniff_format};
pub(crate) use gif_frames::gif_frames;
use image::{ImageReader, Limits};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum accepted image width or height in pixels.
pub const MAX_IMAGE_DIM: u32 = 16_384;
/// Maximum decoded pixel allocation in bytes (256 MiB).
pub const MAX_IMAGE_ALLOC: u64 = 256 << 20;
/// High bit reserving viewer textures in `Gpu::surfaces` separate from browser IDs.
pub const VIEWER_SURFACE_BIT: u64 = 1u64 << 63;

static NEXT_TEXTURE_ID: AtomicU64 = AtomicU64::new(1);

/// Allocate a fresh monotonic texture ID for a viewer image or SVG preview.
pub(crate) fn next_texture_id() -> u64 {
    NEXT_TEXTURE_ID.fetch_add(1, Ordering::Relaxed)
}

/// A decoded raster image ready for GPU upload as straight-alpha `BGRA8888`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageDoc {
    /// Stable viewer surface texture id (combined with [`VIEWER_SURFACE_BIT`]).
    pub texture_id: u64,
    /// Detected image format.
    pub format: ImageFormat,
    /// Decoded pixel width.
    pub width: u32,
    /// Decoded pixel height.
    pub height: u32,
    /// Frame count (`> 1` for animated GIFs).
    pub frames: u32,
    /// Whether any pixel has alpha `< 255` (shows checkerboard backdrop).
    pub has_alpha: bool,
    /// File size in bytes on disk.
    pub size: u64,
    /// Straight-alpha BGRA8888 pixels (`width * height * 4`).
    pub bgra: Arc<Vec<u8>>,
}

/// Decode `bytes` as a raster image if its magic header matches a supported
/// format. Returns `None` for non-image files.
pub fn decode_image(path: &Path, bytes: &[u8], size: u64, cut: bool) -> Option<Result<ImageDoc, Said>> {
    let format = sniff_format(path, bytes)?;
    if cut {
        return Some(Err(files::image_cut().into()));
    }
    Some(decode_bounded(format, bytes, size))
}

fn decode_bounded(format: ImageFormat, bytes: &[u8], size: u64) -> Result<ImageDoc, Said> {
    let reader = || ImageReader::with_format(Cursor::new(bytes), format.decoder());
    let (width, height) = reader().into_dimensions().map_err(undecoded)?;
    check_dimensions(width, height)?;
    let mut reader = reader();
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIM);
    limits.max_image_height = Some(MAX_IMAGE_DIM);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC);
    reader.limits(limits);
    let rgba = reader.decode().map_err(undecoded)?.into_rgba8();
    let (width, height) = rgba.dimensions();
    let frames = if format == ImageFormat::Gif { gif_frames(bytes).0 } else { 1 };
    let (bgra, has_alpha) = rgba_to_bgra(rgba.into_raw());
    Ok(ImageDoc { texture_id: next_texture_id(), format, width, height, frames, has_alpha, size, bgra: Arc::new(bgra) })
}

/// Refuse an image by the size its header gives it, before a pixel is
/// decoded. What it takes is counted as drawn, four bytes a pixel: a
/// greyscale or indexed file is a fraction of that.
fn check_dimensions(width: u32, height: u32) -> Result<(), Said> {
    let drawn = u64::from(width) * u64::from(height) * 4;
    if width == 0 || height == 0 || width > MAX_IMAGE_DIM || height > MAX_IMAGE_DIM || drawn > MAX_IMAGE_ALLOC {
        return Err(undecoded("image dimensions out of bounds"));
    }
    Ok(())
}

fn undecoded(why: impl ToString) -> Said {
    files::image_decode_failed(Theirs::error(why)).into()
}

/// `pixels` with red and blue exchanged, and whether any is see-through.
fn rgba_to_bgra(mut pixels: Vec<u8>) -> (Vec<u8>, bool) {
    let mut has_alpha = false;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        has_alpha |= pixel[3] < 255;
    }
    (pixels, has_alpha)
}
