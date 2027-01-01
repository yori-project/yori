//! One thing a scene draws, in logical pixels: a rounded rectangle, text,
//! a glyph, a program's mark, a line, a triangle or a clip. Its own module
//! as the list `gpu` turns into pixels.

use crate::language::Shown;
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::ui::text::{Face, FontId};

/// One thing to draw, in logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Backdrop radii shared by the following boxes.
    Snapshot([f32; 2]),
    /// A layer in drawing order.
    Paint(std::sync::Arc<super::Painted>),
    /// A rectangle, rounded, with a border inside its edge.
    Rect {
        /// Where.
        rect: Rect,
        /// Inside.
        fill: Rgba,
        /// The border, drawn over the fill.
        border: Rgba,
        /// The border's width (0 for none).
        border_width: f32,
        /// Corner radius.
        radius: f32,
    },
    /// A run of text on a baseline.
    Text {
        /// Where the run starts.
        x: f32,
        /// Its baseline.
        baseline: f32,
        /// The face.
        face: Face,
        /// The size.
        size: f32,
        /// Space added after each glyph.
        spacing: f32,
        /// Its colour.
        colour: Rgba,
        /// The text.
        text: Shown,
    },
    /// One glyph, placed by the terminal on its cell.
    Glyph {
        /// The pen's x.
        x: f32,
        /// The row's baseline.
        baseline: f32,
        /// The font.
        font: FontId,
        /// The glyph.
        glyph: u16,
        /// The size.
        size: f32,
        /// Its colour; a colour glyph (emoji) keeps its own, at this alpha.
        colour: Rgba,
        /// Nothing of it is drawn outside this (a terminal's area).
        clip: Option<Rect>,
    },
    /// A filled triangle (the powerline shapes).
    Triangle {
        /// Its corners.
        points: [(f32, f32); 3],
        /// Its colour.
        colour: Rgba,
    },
    /// A straight line with round ends, for icons.
    Line {
        /// One end.
        from: (f32, f32),
        /// The other.
        to: (f32, f32),
        /// How thick.
        width: f32,
        /// Its colour.
        colour: Rgba,
    },
    /// From here on, nothing of a rectangle, line, triangle, text or mark
    /// is drawn outside this (`None`: everywhere again): the tab strip,
    /// scrolled sideways.
    Clip(Option<Rect>),
    /// A program's SVG or PNG mark, rasterised at the window's
    /// scale into the glyph atlas, once per size.
    Svg {
        /// Its box: the mark fits it, keeping its shape, centred.
        rect: Rect,
        /// The mark.
        svg: crate::model::icon::Icon,
        /// Dulled, as the pane bar draws marks.
        dulled: bool,
        /// Its opacity (a dimmed tab's).
        alpha: f32,
    },
    /// An uploaded BGRA8888 off-screen surface texture (e.g. an embedded Browser pane).
    Surface {
        /// Stable surface texture id (matches [`crate::model::browser::BrowserId`]).
        id: u64,
        /// Where the surface is drawn in logical pixels.
        rect: Rect,
        /// Bottom/outer corner rounding in logical pixels.
        radius: f32,
    },
}
