//! The previews a text file can have, drawn from its source: made off the
//! window's thread, when it is read, when it is shown again after an edit,
//! and when an SVG is looked at closer than it was rasterised for.

use super::markdown::{MarkdownDoc, is_markdown, parse_markdown};
use super::svg::{MAX_SVG_RASTER_SIDE, RasterSide, SvgFonts, SvgPreview, is_svg, render_svg};
use super::{Shown, Viewer};
use crate::language::Said;
use std::path::Path;

/// How many pixels sharper an SVG must be wanted before it is rasterised again.
const SHARPER_BY: u32 = 64;

/// A text file's preview, by its kind: none yet while it is being made the
/// first time, and why there is none when it can't be drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Preview {
    /// An `.svg` file, rasterised.
    Svg(Option<Result<SvgPreview, Said>>),
    /// A `.md` or `.markdown` file, parsed.
    Markdown(Option<Result<MarkdownDoc, Said>>),
}

impl Preview {
    /// The kind of preview a file called `path` has, not made yet.
    pub fn of(path: &Path) -> Option<Preview> {
        if is_svg(path) { Some(Preview::Svg(None)) } else { is_markdown(path).then_some(Preview::Markdown(None)) }
    }

    /// The same kind of preview, made from `source`.
    pub fn render(&self, source: &str, side: RasterSide, fonts: &SvgFonts) -> Preview {
        match self {
            Preview::Svg(_) => Preview::Svg(Some(render_svg(source, side, fonts))),
            Preview::Markdown(_) => Preview::Markdown(Some(parse_markdown(source))),
        }
    }

    /// The same kind of preview, which couldn't be made.
    pub fn failed(&self, why: Said) -> Preview {
        match self {
            Preview::Svg(_) => Preview::Svg(Some(Err(why))),
            Preview::Markdown(_) => Preview::Markdown(Some(Err(why))),
        }
    }

    /// Whether there is one to show.
    pub fn is_drawn(&self) -> bool {
        matches!(self, Preview::Svg(Some(Ok(_))) | Preview::Markdown(Some(Ok(_))))
    }

    /// Why there is none, once it was tried.
    pub fn error(&self) -> Option<&Said> {
        match self {
            Preview::Svg(Some(Err(why))) | Preview::Markdown(Some(Err(why))) => Some(why),
            _ => None,
        }
    }
}

/// A preview to make again off the window's thread.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewAsk {
    /// Which text of the viewer it is of.
    pub version: u64,
    /// Its kind.
    pub kind: Preview,
    /// What it is made from.
    pub source: String,
    /// How large an SVG is rasterised.
    pub side: RasterSide,
}

/// Which text a viewer's preview is of, and whether another is on its way.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PreviewState {
    /// Another for each text the viewer has had.
    version: u64,
    /// The text changed since the preview shown was made.
    stale: bool,
    asked: bool,
    /// The pixels an SVG's longer side has been looked at with.
    side: Option<u32>,
}

impl Viewer {
    /// The text changed: its preview is of what it was.
    pub(super) fn preview_is_stale(&mut self) {
        self.preview_state.version += 1;
        self.preview_state.stale = true;
    }

    /// A read brought the text with its preview made.
    pub(super) fn preview_is_fresh(&mut self) {
        self.preview_state.version += 1;
        self.preview_state.stale = false;
        self.measured = None;
    }

    /// The preview to make now, if the one in view is of an older text or
    /// too coarse, and none is being made.
    pub(crate) fn next_preview(&mut self) -> Option<PreviewAsk> {
        if self.preview_state.asked || !self.in_preview() {
            return None;
        }
        let doc = self.doc()?;
        let (kind, source) = (doc.preview.as_ref()?, doc.raw.as_ref()?);
        let coarse = match (kind, self.preview_state.side) {
            (Preview::Svg(Some(Ok(svg))), Some(side)) => side > svg.raster_w.max(svg.raster_h) + SHARPER_BY,
            _ => false,
        };
        if !self.preview_state.stale && !coarse {
            return None;
        }
        let side = self.preview_state.side.map_or(RasterSide::Natural, RasterSide::Longest);
        let ask = PreviewAsk { version: self.preview_state.version, kind: kind.clone(), source: source.clone(), side };
        self.preview_state.asked = true;
        Some(ask)
    }

    /// A preview asked for was made, of the text `version`: shown if that is
    /// still the text, and otherwise left for the next to replace.
    pub(crate) fn take_preview(&mut self, version: u64, made: Preview) {
        self.preview_state.asked = false;
        if version != self.preview_state.version {
            return;
        }
        self.preview_state.stale = false;
        self.measured = None;
        if let Shown::Doc(doc) = &mut self.shown {
            doc.preview = Some(made);
        }
        self.search_again();
    }

    /// An SVG preview is drawn in `view` at `dpi` pixels a point: note how
    /// sharp that needs it to be.
    pub fn look_at_svg(&mut self, view: (f32, f32), dpi: f32) {
        let Some(Ok(svg)) = self.svg_result() else { return };
        let scale = self.image_view.effective_scale(view, (svg.width, svg.height));
        let side = svg.width.max(svg.height) as f32 * scale * dpi.max(1.0);
        self.preview_state.side = Some((side.round() as u32).clamp(1, MAX_SVG_RASTER_SIDE));
    }
}
