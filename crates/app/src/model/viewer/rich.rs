//! Rich viewer modes and controls for raster images, SVG previews, and
//! Markdown previews (Preview vs Source, and what each shows).

use super::image::{ImageDoc, VIEWER_SURFACE_BIT};
use super::image_view::ImageZoom;
use super::markdown::MarkdownDoc;
use super::preview::Preview;
use super::svg::SvgPreview;
use super::{Doc, Shown, Viewer};
use crate::language::Said;

/// Active view mode for rich text formats (SVG and Markdown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewerMode {
    /// Rendered preview (default on open when preview is available).
    Preview,
    /// Editable syntax-highlighted source text.
    #[default]
    Source,
}

/// GPU surface info for an image or SVG currently shown by a viewer.
#[derive(Debug, Clone, Copy)]
pub struct ViewerSurface<'a> {
    /// Texture key for `Gpu::surfaces` (already OR'd with `VIEWER_SURFACE_BIT`).
    pub surface_id: u64,
    /// Natural logical width.
    pub width: u32,
    /// Natural logical height.
    pub height: u32,
    /// Rasterised texture width in pixels.
    pub raster_w: u32,
    /// Rasterised texture height in pixels.
    pub raster_h: u32,
    /// Whether the image has transparency (shows checkerboard).
    pub has_alpha: bool,
    /// Pixel buffer (straight-alpha BGRA8888).
    pub bgra: &'a [u8],
}

impl Viewer {
    /// The [`ViewerMode`] `doc` opens in, the first time it is read: its
    /// preview if it has one, or its source at the line it was opened at.
    pub(super) fn init_mode_for(&mut self, doc: &Doc) {
        if matches!(self.shown, Shown::Doc(_)) {
            return;
        }
        let previews = doc.preview.as_ref().is_some_and(Preview::is_drawn);
        let at_a_line = self.pending_location.is_some();
        self.mode = if previews && !at_a_line { ViewerMode::Preview } else { ViewerMode::Source };
    }

    /// Whether this viewer holds a raster image (decoded or decode error).
    pub fn is_image(&self) -> bool {
        matches!(&self.shown, Shown::Doc(d) if d.image.is_some())
    }

    /// Decoded raster image if this viewer shows one.
    pub fn image_doc(&self) -> Option<&ImageDoc> {
        match &self.shown {
            Shown::Doc(d) => d.image.as_ref().and_then(|r| r.as_ref().ok()),
            _ => None,
        }
    }

    /// Raster image decode/cut refusal message if opening an image failed.
    pub fn image_error(&self) -> Option<&Said> {
        match &self.shown {
            Shown::Doc(d) => d.image.as_ref().and_then(|r| r.as_ref().err()),
            _ => None,
        }
    }

    /// The preview this viewer's file has, if it is of a kind that has one.
    pub fn preview(&self) -> Option<&Preview> {
        self.doc().and_then(|d| d.preview.as_ref())
    }

    /// Parsed Markdown preview AST when this viewer shows Markdown.
    pub fn markdown_doc(&self) -> Option<&MarkdownDoc> {
        match self.preview() {
            Some(Preview::Markdown(Some(Ok(md)))) => Some(md),
            _ => None,
        }
    }

    /// Rasterised SVG preview (or why there is none) when this viewer shows SVG.
    pub fn svg_result(&self) -> Option<&Result<SvgPreview, Said>> {
        match self.preview() {
            Some(Preview::Svg(Some(svg))) => Some(svg),
            _ => None,
        }
    }

    /// Whether this file supports toggling between Preview and Source modes.
    pub fn has_preview_toggle(&self) -> bool {
        self.preview().is_some()
    }

    /// Whether this viewer is currently rendering a rich Preview (SVG or Markdown).
    pub fn in_preview(&self) -> bool {
        self.mode == ViewerMode::Preview && self.has_preview_toggle()
    }

    /// Whether this viewer currently renders an image-like canvas (raster image or SVG preview).
    pub fn shows_image_canvas(&self) -> bool {
        self.image_doc().is_some() || (self.in_preview() && self.svg_result().is_some_and(Result::is_ok))
    }

    /// Whether this viewer currently renders the native Markdown preview.
    pub fn shows_markdown_preview(&self) -> bool {
        self.in_preview() && self.markdown_doc().is_some()
    }

    /// The GPU surface payload to upload and display for this viewer, if any.
    pub fn active_surface(&self) -> Option<ViewerSurface<'_>> {
        if let Some(img) = self.image_doc() {
            return Some(ViewerSurface {
                surface_id: VIEWER_SURFACE_BIT | img.texture_id,
                width: img.width,
                height: img.height,
                raster_w: img.width,
                raster_h: img.height,
                has_alpha: img.has_alpha,
                bgra: &img.bgra,
            });
        }
        if self.in_preview()
            && let Some(Ok(svg)) = self.svg_result()
        {
            return Some(ViewerSurface {
                surface_id: VIEWER_SURFACE_BIT | svg.texture_id,
                width: svg.width,
                height: svg.height,
                raster_w: svg.raster_w,
                raster_h: svg.raster_h,
                has_alpha: true,
                bgra: &svg.bgra,
            });
        }
        None
    }

    /// Switch between Preview and Source modes for SVG and Markdown files.
    pub fn toggle_preview(&mut self) {
        self.set_mode(match self.mode {
            ViewerMode::Preview => ViewerMode::Source,
            ViewerMode::Source => ViewerMode::Preview,
        });
    }

    /// Set the viewer mode explicitly (`Preview` or `Source`). What is looked
    /// for is looked for in what is then shown.
    pub fn set_mode(&mut self, mode: ViewerMode) {
        if self.has_preview_toggle() && self.mode != mode {
            self.mode = mode;
            self.search_again();
        }
    }

    /// Scroll the Markdown preview vertically by `delta` logical pixels.
    pub fn scroll_markdown(&mut self, delta: f32) {
        self.md_scroll = (self.md_scroll + delta).clamp(0.0, self.md_max_scroll.max(0.0));
    }

    /// Human-readable zoom label (`Fit` or e.g. `125%`).
    pub fn zoom_label(&self) -> Option<String> {
        self.active_surface()?;
        match self.image_view.zoom {
            ImageZoom::Fit => None,
            ImageZoom::Scale(s) => Some(format!("{}%", (s * 100.0).round() as u32)),
        }
    }
}
