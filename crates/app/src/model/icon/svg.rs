//! Bounded SVG marks:
//! paths, basic shapes, gradients, clip paths, bounded masks and safe
//! filter primitives rasterised by resvg (default features off: no text, no
//! fonts, no images).

mod allowlist;
mod tree;
mod xml;

use super::super::catalog::dull;
use super::super::theme::Rgba;
use resvg::tiny_skia;
use resvg::usvg;

pub use allowlist::{ATTRIBUTES, ELEMENTS};
pub(in crate::model) use tree::check_filter_primitives;
#[cfg(test)]
pub(in crate::model::icon) use tree::check_tree;

/// The most bytes an SVG mark's file may have.
pub const MAX_BYTES: usize = 64 * 1024;
/// How deep a mark's elements may nest.
pub const MAX_DEPTH: usize = 32;
/// The most elements of a mark that may have a `clip-path`.
pub const MAX_CLIPPED: usize = 16;
/// How deep clip paths may go in what resvg read.
pub const MAX_CLIP_DEPTH: usize = 2;
/// The most elements of a mark that may have a `mask`.
pub const MAX_MASKED: usize = 8;
/// The most elements of a mark that may have a `filter`.
pub const MAX_FILTERED: usize = 16;
/// The most primitives one `<filter>` may hold.
pub const MAX_FILTER_PRIMITIVES: usize = 16;
/// The most filter primitives a mark may have in all.
pub const MAX_TOTAL_FILTER_PRIMITIVES: usize = 64;
/// The largest blur standard deviation a filter primitive may use, in SVG
/// user units.
pub const MAX_BLUR_STD_DEV: f32 = 64.0;
/// The most moves, arcs and closings a mark's path may have in a row.
pub const MAX_RUN: usize = 64;
/// How far a mark may draw from its own box, in multiples of its size.
pub const REACH: f32 = 8.0;
/// The side, in pixels, a mark is drawn at once when it is read, to see
/// that it draws something.
const TRIAL: u32 = 16;

pub(super) struct ParsedSvg {
    tree: usvg::Tree,
}

/// Parse `bytes` as a bounded SVG mark, or say why it isn't one.
pub(super) fn parse(bytes: &[u8]) -> Result<ParsedSvg, String> {
    let text = check_text(bytes)?;
    let options = usvg::roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc =
        usvg::roxmltree::Document::parse_with_options(text, options).map_err(|e| format!("not an SVG file: {e}"))?;
    xml::check_xml(&doc)?;
    let tree = usvg::Tree::from_xmltree(&doc, &usvg::Options::default()).map_err(|e| format!("unreadable: {e}"))?;
    check_size(tree.size())?;
    tree::check_tree(&tree)?;
    let parsed = ParsedSvg { tree };
    let trial = parsed.rasterise(TRIAL, TRIAL, false).unwrap_or_default();
    if !trial.chunks(4).any(|p| p[3] > 0) {
        return Err("it draws nothing".into());
    }
    Ok(parsed)
}

fn check_text(bytes: &[u8]) -> Result<&str, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!("{} KiB, past the {} KiB a mark may be", bytes.len().div_ceil(1024), MAX_BYTES / 1024));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_string())?;
    xml::check_doctype(text)?;
    Ok(text)
}

fn check_size(size: usvg::Size) -> Result<(), String> {
    let (w, h) = (size.width(), size.height());
    if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { Ok(()) } else { Err("it has no size".into()) }
}

impl ParsedSvg {
    pub(super) fn size(&self) -> (f32, f32) {
        (self.tree.size().width(), self.tree.size().height())
    }

    pub(super) fn rasterise(&self, width: u32, height: u32, dulled: bool) -> Option<Vec<u8>> {
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        let size = self.tree.size();
        let k = (width as f32 / size.width()).min(height as f32 / size.height());
        let (dx, dy) = ((width as f32 - size.width() * k) / 2.0, (height as f32 - size.height() * k) / 2.0);
        resvg::render(&self.tree, tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy), &mut pixmap.as_mut());
        let mut out = Vec::with_capacity(width as usize * height as usize * 4);
        for p in pixmap.pixels() {
            let c = p.demultiply();
            let c = Rgba { r: c.red(), g: c.green(), b: c.blue(), a: c.alpha() };
            let c = if dulled { dull(c) } else { c };
            out.extend_from_slice(&[c.r, c.g, c.b, c.a]);
        }
        Some(out)
    }
}
