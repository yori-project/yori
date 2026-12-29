//! Check every declared range before the decoder can seek past EOF and
//! remember a metadata length. Frame chunks have a second RIFF chunk list.
use super::{
    Failure,
    decode::{Pixels, check, scaled},
};
use image::{DynamicImage, RgbImage, RgbaImage, metadata::Orientation};
use std::io::Cursor;

pub(super) fn decode(bytes: &[u8], side: u32) -> Result<Pixels, Failure> {
    let turn = validate(bytes).ok_or(Failure::Invalid)?;
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Failure::Invalid)?;
    decoder.set_memory_limit(crate::config::layout_files::MAX_BYTES as usize);
    let (w, h) = decoder.dimensions();
    check(w, h)?;
    let mut pixels = vec![0; decoder.output_buffer_size().ok_or(Failure::Large)?];
    decoder.read_image(&mut pixels).map_err(|_| Failure::Invalid)?;
    let image = if decoder.has_alpha() {
        DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, pixels).ok_or(Failure::Invalid)?)
    } else {
        DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, pixels).ok_or(Failure::Invalid)?)
    };
    Ok(scaled(image, turn, side))
}

pub(super) fn validate(bytes: &[u8]) -> Option<Orientation> {
    let mut chunks = webp_chunks(bytes)?;
    let mut exif = None;
    while !chunks.is_empty() {
        let (kind, body, next) = chunk(chunks)?;
        match kind {
            b"VP8X" if body.len() != 10 => return None,
            b"EXIF" if exif.is_none() => exif = Some(body),
            b"ANMF" => validate_frame(body)?,
            _ => {}
        }
        chunks = next;
    }
    Some(exif.and_then(Orientation::from_exif_chunk).unwrap_or(Orientation::NoTransforms))
}

fn webp_chunks(bytes: &[u8]) -> Option<&[u8]> {
    let (kind, body, tail) = chunk(bytes)?;
    if kind != b"RIFF" || !tail.is_empty() {
        return None;
    }
    body.strip_prefix(b"WEBP")
}

fn validate_frame(body: &[u8]) -> Option<()> {
    const FRAME_HEADER: usize = 16;
    let mut frame = body.get(FRAME_HEADER..)?;
    while !frame.is_empty() {
        frame = chunk(frame)?.2;
    }
    Some(())
}

// A lossy frame can disagree with the canvas. The decoder checks this
// after allocating the frame, so bound the keyframe dimensions here too.
fn check_lossy(frame: &[u8]) -> Option<()> {
    let [w0, w1, h0, h1] = *frame.get(6..10)?.as_array::<4>()?;
    let dimension = |lo, hi| u32::from(u16::from_le_bytes([lo, hi]) & 0x3fff);
    check(dimension(w0, w1), dimension(h0, h1)).ok()
}

type Chunk<'a> = (&'a [u8], &'a [u8], &'a [u8]);

fn chunk(bytes: &[u8]) -> Option<Chunk<'_>> {
    let (header, rest) = bytes.split_at_checked(8)?;
    let size = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
    let (body, tail) = rest.split_at_checked(size)?;
    if &header[..4] == b"VP8 " {
        check_lossy(body)?
    }
    Some((&header[..4], body, tail.get(size % 2..)?))
}
