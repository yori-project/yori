//! Bounded offline SVG rasterisation for the file viewer via `resvg`, its text
//! in the app's own fonts and zero external network/file loads.

mod bounds;
mod intermediates;

use super::image::next_texture_id;
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, ImageHrefResolver, Options, Tree};
use std::path::Path;
use std::sync::Arc;

/// Maximum SVG source size accepted for preview rendering (2 MiB).
pub const MAX_SVG_BYTES: usize = 2 << 20;
/// Maximum rasterised pixel side for an SVG preview.
pub const MAX_SVG_RASTER_SIDE: u32 = 4_096;
/// The largest side an SVG is first rasterised at, before anyone zooms in.
const DEFAULT_SVG_RASTER_SIDE: u32 = 2_048;

/// A rasterised SVG preview ready for GPU texture upload (straight-alpha BGRA8888).
#[derive(Debug, Clone, PartialEq)]
pub struct SvgPreview {
    /// Stable viewer surface texture id (combined with `VIEWER_SURFACE_BIT`).
    pub texture_id: u64,
    /// Natural SVG width in logical pixels.
    pub width: u32,
    /// Natural SVG height in logical pixels.
    pub height: u32,
    /// Rasterised bitmap width in pixels.
    pub raster_w: u32,
    /// Rasterised bitmap height in pixels.
    pub raster_h: u32,
    /// Straight-alpha BGRA8888 pixels (`raster_w * raster_h * 4`).
    pub bgra: Arc<Vec<u8>>,
}

/// Whether `path` has an `.svg` extension (case-insensitive).
pub fn is_svg(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

/// The fonts an SVG's text is drawn in: those the window has loaded, so no
/// preview reads the system's again.
#[derive(Clone, Default)]
pub struct SvgFonts(pub Arc<usvg::fontdb::Database>);

/// How large an SVG is rasterised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterSide {
    /// Twice its own size, for a dense screen, up to [`DEFAULT_SVG_RASTER_SIDE`].
    Natural,
    /// Its longer side this many pixels, up to [`MAX_SVG_RASTER_SIDE`].
    Longest(u32),
}

impl RasterSide {
    /// The pixels of the longer side of an SVG whose own is `natural`.
    fn pixels(self, natural: f32) -> f32 {
        let most = MAX_SVG_RASTER_SIDE as f32;
        match self {
            RasterSide::Natural => (natural * 2.0).min(DEFAULT_SVG_RASTER_SIDE as f32),
            RasterSide::Longest(side) => side as f32,
        }
        .clamp(1.0, most)
    }
}

/// Render SVG XML `source` offline, its text in `fonts`, within the bounds on
/// its size, its elements and what they cost ([`bounds`]). External hrefs are
/// refused, so previewing never touches the network or local filesystem.
/// Slow: never for the window's thread.
pub fn render_svg(source: &str, side: RasterSide, fonts: &SvgFonts) -> Result<SvgPreview, Said> {
    if source.len() > MAX_SVG_BYTES {
        return Err(fallback(format!("over {} MiB", MAX_SVG_BYTES >> 20)));
    }
    let xml = bounds::read_xml(source).map_err(fallback)?;
    let tree = Tree::from_xmltree(&xml, &svg_options(fonts)).map_err(fallback)?;
    bounds::check_tree(&tree).map_err(fallback)?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = side.pixels(width.max(height)) / width.max(height);
    let pixels = |length: f32| (length * scale).round().clamp(1.0, MAX_SVG_RASTER_SIDE as f32) as u32;
    let (raster_w, raster_h) = (pixels(width), pixels(height));
    let mut pixmap = Pixmap::new(raster_w, raster_h).ok_or_else(|| fallback("SVG bitmap allocation failed"))?;
    let fill = Transform::from_scale(raster_w as f32 / width, raster_h as f32 / height);
    resvg::render(&tree, fill, &mut pixmap.as_mut());
    Ok(SvgPreview {
        texture_id: next_texture_id(),
        width: width.round().max(1.0) as u32,
        height: height.round().max(1.0) as u32,
        raster_w,
        raster_h,
        bgra: Arc::new(premul_rgba_to_straight_bgra(pixmap.data())),
    })
}

fn svg_options(fonts: &SvgFonts) -> Options<'static> {
    Options {
        fontdb: fonts.0.clone(),
        image_href_resolver: ImageHrefResolver {
            resolve_data: ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    }
}

fn premul_rgba_to_straight_bgra(premul: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; premul.len()];
    for (dst, src) in out.as_chunks_mut::<4>().0.iter_mut().zip(premul.as_chunks::<4>().0) {
        let a = src[3];
        if a == 0 {
            dst.copy_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = 255;
        } else {
            let un = |c: u8| ((u16::from(c) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8;
            dst[0] = un(src[2]);
            dst[1] = un(src[1]);
            dst[2] = un(src[0]);
            dst[3] = a;
        }
    }
    out
}

fn fallback(why: impl ToString) -> Said {
    files::svg_fallback(Theirs::error(why)).into()
}

/// A layout drawing has no fonts or embedded pictures. Refuse nested
/// pictures before the renderer has a chance to parse another document.
pub(crate) fn background(source: &str, side: u32) -> Option<([f32; 2], Pixmap)> {
    let xml = bounds::read_xml(source).ok()?;
    if !xml.root_element().has_tag_name("svg") || xml.descendants().any(|n| n.has_tag_name("image")) {
        return None;
    }
    let options = Options {
        image_href_resolver: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    };
    let tree = Tree::from_xmltree(&xml, &options).ok()?;
    bounds::check_tree(&tree).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = side.min(MAX_SVG_RASTER_SIDE) as f32 / w.max(h);
    let transform = Transform::from_scale(scale, scale);
    intermediates::check(&tree, transform)?;
    let mut output = Pixmap::new((w * scale).round().max(1.0) as u32, (h * scale).round().max(1.0) as u32)?;
    resvg::render(&tree, transform, &mut output.as_mut());
    Some(([w, h], output))
}
