//! One bounded CPU batch, handed off by ownership, without a second copy.
use super::{Stamp, decode};
use image::RgbaImage;

const LONGEST: u32 = 4096;
pub(super) const MAX_MEMORY: u64 = 256 << 20;

// Split the budget between two complete generations, then equally among
// distinct pictures. Square levels use at most 4/3 of the top level.
pub(super) fn side(count: usize, limit: u32) -> u32 {
    // The separable blur walks each pixel a fixed number of times.
    const MAX_VARIANT_PIXELS: u64 = MAX_MEMORY / 2 * 3 / 16;
    let pixels = MAX_VARIANT_PIXELS / count.max(1) as u64;
    LONGEST.min(limit).min(pixels.isqrt() as u32)
}

pub(super) struct Mipmaps {
    pub delay: Option<std::time::Duration>,
    pub original: [f32; 2],
    pub stamp: Stamp,
    pub side: u32,
    pub levels: Vec<RgbaImage>,
}

impl Mipmaps {
    pub fn from_pixels(stamp: Stamp, source: decode::Pixels, side: u32, blur: f32) -> Self {
        let decode::Pixels { delay, original, pixels } = source;
        let mut levels = vec![super::soften::soften(pixels, blur)];
        while let Some(last) = levels.last().filter(|image| image.dimensions() != (1, 1)) {
            levels.push(image::imageops::thumbnail(last, (last.width() / 2).max(1), (last.height() / 2).max(1)));
        }
        Self { delay, original, stamp, side, levels }
    }

    pub fn bytes(&self) -> u64 {
        self.levels.iter().map(|p| p.as_raw().len() as u64).sum()
    }
}
