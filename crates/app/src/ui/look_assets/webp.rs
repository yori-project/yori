//! Check every declared range before the decoder can seek past EOF and
//! remember a metadata length. Frame chunks have a second RIFF chunk list.
use super::{
    Failure,
    decode::{Pixels, check, scaled},
};
use image::{DynamicImage, RgbImage, RgbaImage, metadata::Orientation};
use std::io::Cursor;

pub(super) fn decode(bytes: &[u8], side: u32) -> Result<Pixels, Failure> {
    validate(bytes).ok_or(Failure::Invalid)?;
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Failure::Invalid)?;
    decoder.set_memory_limit(crate::config::layout_files::MAX_BYTES as usize);
    let (w, h) = decoder.dimensions();
    check(w, h)?;
    let turn = decoder
        .exif_metadata()
        .map_err(|_| Failure::Invalid)?
        .as_deref()
        .and_then(Orientation::from_exif_chunk)
        .unwrap_or(Orientation::NoTransforms);
    let mut pixels = vec![0; decoder.output_buffer_size().ok_or(Failure::Large)?];
    decoder.read_image(&mut pixels).map_err(|_| Failure::Invalid)?;
    let image = if decoder.has_alpha() {
        DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, pixels).ok_or(Failure::Invalid)?)
    } else {
        DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, pixels).ok_or(Failure::Invalid)?)
    };
    Ok(scaled(image, turn, side))
}

fn validate(bytes: &[u8]) -> Option<()> {
    let (kind, body, tail) = chunk(bytes)?;
    if kind != b"RIFF" || !tail.is_empty() {
        return None;
    }
    let mut chunks = body.strip_prefix(b"WEBP")?;
    while !chunks.is_empty() {
        let (kind, body, next) = chunk(chunks)?;
        match kind {
            b"VP8X" if body.len() != 10 => return None,
            b"ANMF" => {
                let mut frame = body.get(16..)?;
                while !frame.is_empty() {
                    frame = chunk(frame)?.2;
                }
            }
            _ => {}
        }
        chunks = next;
    }
    Some(())
}

type Chunk<'a> = (&'a [u8], &'a [u8], &'a [u8]);

fn chunk(bytes: &[u8]) -> Option<Chunk<'_>> {
    let (header, rest) = bytes.split_at_checked(8)?;
    let size = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
    let (body, tail) = rest.split_at_checked(size)?;
    Some((&header[..4], body, tail.get(size % 2..)?))
}
