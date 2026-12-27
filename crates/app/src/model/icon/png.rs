//! Bounded PNG marks: decoded with the
//! `png` crate the app already pins, capped in file size, dimensions and
//! decoded memory, and area-averaged in premultiplied alpha so marks stay
//! sharp and halo-free at every scale.

use super::super::catalog::dull;
use super::super::theme::Rgba;
use std::io::Cursor;

/// The most bytes a PNG mark's file may have.
pub const MAX_PNG_BYTES: usize = 256 * 1024;
/// The widest or tallest a PNG mark may be, in pixels.
pub const MAX_PNG_DIM: u32 = 2048;
/// The most decoded bytes the PNG decoder may allocate (one 2048 × 2048 RGBA
/// frame plus working space).
const MAX_PNG_DECODED: usize = (MAX_PNG_DIM as usize) * (MAX_PNG_DIM as usize) * 4 + 64 * 1024;
/// The 8-byte PNG file signature.
const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// A decoded PNG mark, stored as straight RGBA8.
pub(super) struct ParsedPng {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Source-space rectangle and destination pixel area for [`ParsedPng::sample_box`].
struct SampleBox {
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    pixel_area: f32,
}

/// Decode `bytes` as a bounded PNG mark, or say why it isn't one.
pub(super) fn parse(bytes: &[u8]) -> Result<ParsedPng, String> {
    check_header(bytes)?;
    let (width, height, color, data) = decode_frame(bytes)?;
    let rgba = to_rgba(color, &data, width as usize * height as usize)?;
    if !rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0) {
        return Err("it draws nothing".into());
    }
    Ok(ParsedPng { width, height, rgba })
}

fn check_header(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_PNG_BYTES {
        return Err(format!(
            "{} KiB, past the {} KiB a PNG mark may be",
            bytes.len().div_ceil(1024),
            MAX_PNG_BYTES / 1024
        ));
    }
    if !bytes.starts_with(SIGNATURE) {
        return Err("not a PNG file".into());
    }
    Ok(())
}

fn decode_frame(bytes: &[u8]) -> Result<(u32, u32, png::ColorType, Vec<u8>), String> {
    let limits = png::Limits { bytes: MAX_PNG_DECODED };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("not a PNG file: {e}"))?;
    let (width, height) = check_dims(reader.info().width, reader.info().height)?;
    let buf_size = reader.output_buffer_size().ok_or_else(|| "PNG frame size overflow".to_string())?;
    if buf_size > MAX_PNG_DECODED {
        return Err("PNG frame is past the memory bound".into());
    }
    let mut buf = vec![0u8; buf_size];
    let frame = reader.next_frame(&mut buf).map_err(|e| format!("unreadable PNG: {e}"))?;
    buf.truncate(frame.buffer_size());
    Ok((width, height, frame.color_type, buf))
}

fn check_dims(width: u32, height: u32) -> Result<(u32, u32), String> {
    if width == 0 || height == 0 {
        return Err("it has no size".into());
    }
    if width > MAX_PNG_DIM || height > MAX_PNG_DIM {
        return Err(format!("{width}×{height} is past the {MAX_PNG_DIM}×{MAX_PNG_DIM} a PNG mark may be"));
    }
    Ok((width, height))
}

/// Convert expanded 8-bit PNG pixel data into straight RGBA8.
fn to_rgba(color: png::ColorType, src: &[u8], pixels: usize) -> Result<Vec<u8>, String> {
    let channels = match color {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return Err("unreadable PNG: unexpanded palette".into()),
    };
    if src.len() != pixels * channels {
        return Err("unreadable PNG: unexpected frame size".into());
    }
    Ok(expand_channels(color, src, pixels))
}

fn expand_channels(color: png::ColorType, src: &[u8], pixels: usize) -> Vec<u8> {
    if color == png::ColorType::Rgba {
        return src.to_vec();
    }
    let mut out = Vec::with_capacity(pixels * 4);
    match color {
        png::ColorType::Rgb => {
            for p in src.as_chunks::<3>().0 {
                out.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for p in src.as_chunks::<2>().0 {
                out.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in src {
                out.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::Rgba | png::ColorType::Indexed => {}
    }
    out
}

impl ParsedPng {
    pub(super) fn size(&self) -> (f32, f32) {
        (self.width as f32, self.height as f32)
    }

    /// The pixels it keeps, in bytes.
    pub(super) fn decoded_bytes(&self) -> usize {
        self.rgba.len()
    }

    /// Area-averaged resampling into `width` × `height` device pixels, keeping
    /// the image's aspect ratio and centring it. Averaging happens in
    /// premultiplied alpha so transparent borders never bleed into edges.
    pub(super) fn rasterise(&self, width: u32, height: u32, dulled: bool) -> Option<Vec<u8>> {
        if width == 0 || height == 0 {
            return None;
        }
        let (sw, sh) = (self.width as f32, self.height as f32);
        let k = (width as f32 / sw).min(height as f32 / sh);
        let (dw, dh) = (sw * k, sh * k);
        let (ox, oy) = ((width as f32 - dw) / 2.0, (height as f32 - dh) / 2.0);
        let pixel_area = 1.0 / (k * k);
        let mut out = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let (dy0, dy1) = ((y as f32).max(oy), (y as f32 + 1.0).min(oy + dh));
            for x in 0..width {
                let (dx0, dx1) = ((x as f32).max(ox), (x as f32 + 1.0).min(ox + dw));
                let mut c = if dx0 < dx1 && dy0 < dy1 {
                    let area = SampleBox {
                        x0: ((dx0 - ox) / k).clamp(0.0, sw),
                        x1: ((dx1 - ox) / k).clamp(0.0, sw),
                        y0: ((dy0 - oy) / k).clamp(0.0, sh),
                        y1: ((dy1 - oy) / k).clamp(0.0, sh),
                        pixel_area,
                    };
                    self.sample_box(&area)
                } else {
                    Rgba { r: 0, g: 0, b: 0, a: 0 }
                };
                if dulled {
                    c = dull(c);
                }
                out.extend_from_slice(&[c.r, c.g, c.b, c.a]);
            }
        }
        Some(out)
    }

    /// Premultiplied area average of `area` in source pixels.
    fn sample_box(&self, area: &SampleBox) -> Rgba {
        let (ix0, ix1) = (area.x0.floor() as u32, (area.x1.ceil() as u32).min(self.width));
        let (iy0, iy1) = (area.y0.floor() as u32, (area.y1.ceil() as u32).min(self.height));
        let (mut sr, mut sg, mut sb, mut sa) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for iy in iy0..iy1 {
            let wy = f64::from((iy as f32 + 1.0).min(area.y1) - (iy as f32).max(area.y0));
            let row = iy as usize * self.width as usize;
            for ix in ix0..ix1 {
                let wx = f64::from((ix as f32 + 1.0).min(area.x1) - (ix as f32).max(area.x0));
                let idx = (row + ix as usize) * 4;
                let wa = wx * wy * f64::from(self.rgba[idx + 3]);
                sr += f64::from(self.rgba[idx]) * wa;
                sg += f64::from(self.rgba[idx + 1]) * wa;
                sb += f64::from(self.rgba[idx + 2]) * wa;
                sa += wa;
            }
        }
        if sa <= 0.0 {
            return Rgba { r: 0, g: 0, b: 0, a: 0 };
        }
        let clamp = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        Rgba { r: clamp(sr / sa), g: clamp(sg / sa), b: clamp(sb / sa), a: clamp(sa / f64::from(area.pixel_area)) }
    }
}
