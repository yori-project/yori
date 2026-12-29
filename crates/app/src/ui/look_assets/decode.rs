//! Check dimensions before allocating pixels. Keep the oriented original
//! size apart from the texture size, so a smaller copy has the same scale.
use super::{Failure, webp};
use crate::model::viewer::{
    image::{MAX_IMAGE_ALLOC, MAX_IMAGE_DIM, sniff_format},
    svg,
};
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader, Limits, RgbaImage};
use std::{io::Cursor, path::Path};

#[derive(Clone)]
pub(super) struct Pixels {
    pub original: [f32; 2],
    pub pixels: RgbaImage,
}

pub(super) fn decode(bytes: &[u8], side: u32) -> Result<Pixels, Failure> {
    if let Some(format) = sniff_format(Path::new(""), bytes) {
        if format == crate::model::viewer::image::ImageFormat::Webp {
            return webp::decode(bytes, side);
        }
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format.decoder());
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_IMAGE_DIM);
        limits.max_image_height = Some(MAX_IMAGE_DIM);
        limits.max_alloc = Some(MAX_IMAGE_ALLOC);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().map_err(invalid)?;
        let (w, h) = decoder.dimensions();
        check(w, h)?;
        if decoder.total_bytes() > MAX_IMAGE_ALLOC {
            return Err(Failure::Large);
        }
        let turn = decoder.orientation().map_err(invalid)?;
        let image = DynamicImage::from_decoder(decoder).map_err(invalid)?;
        return Ok(scaled(image, turn, side));
    }
    decode_svg(bytes, side)
}

fn decode_svg(bytes: &[u8], side: u32) -> Result<Pixels, Failure> {
    if bytes.len() > svg::MAX_SVG_BYTES {
        return Err(Failure::Large);
    }
    let source = std::str::from_utf8(bytes).map_err(|_| Failure::Invalid)?;
    let (size, pixmap) = svg::background(source, side).ok_or(Failure::Invalid)?;
    let pixels = RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.take()).ok_or(Failure::Invalid)?;
    Ok(Pixels { original: size, pixels })
}

fn invalid(error: image::ImageError) -> Failure {
    match error {
        image::ImageError::Limits(_) => Failure::Large,
        _ => Failure::Invalid,
    }
}

pub(super) fn check(w: u32, h: u32) -> Result<(), Failure> {
    if w == 0 || h == 0 || w > MAX_IMAGE_DIM || h > MAX_IMAGE_DIM || u64::from(w) * u64::from(h) > MAX_IMAGE_ALLOC / 4 {
        return Err(Failure::Large);
    }
    Ok(())
}

pub(super) fn scaled(image: DynamicImage, turn: image::metadata::Orientation, side: u32) -> Pixels {
    let (w, h) = image.dimensions();
    let original = if turn.to_exif() >= 5 { [h as f32, w as f32] } else { [w as f32, h as f32] };
    // Keep opaque photographs in their compact format until after filtering.
    let image =
        if image.color().has_alpha() { DynamicImage::ImageRgba8(premultiplied(image.into_rgba8())) } else { image };
    let mut small = if w.max(h) > side { image.thumbnail(side, side) } else { image };
    small.apply_orientation(turn);
    Pixels { original, pixels: small.into_rgba8() }
}

fn premultiplied(mut pixels: RgbaImage) -> RgbaImage {
    for pixel in pixels.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for c in &mut pixel.0[..3] {
            *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
        }
    }
    pixels
}

#[cfg(test)]
mod tests;
