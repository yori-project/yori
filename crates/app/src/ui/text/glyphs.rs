//! What shaping and rasterising give: a run of UI text's glyphs, a
//! terminal run's glyphs and a rasterised glyph's mask. Its own module as
//! the values drawing takes from the fonts.

use super::FontId;

/// A run of UI text, shaped: each glyph, the font it is in and where it
/// goes, in pixels at the size it was shaped at, from the run's start on
/// its baseline.
#[derive(Debug, Clone, Default)]
pub struct Shaped {
    /// The glyphs, in order.
    pub glyphs: Vec<TextGlyph>,
    /// The run's advance.
    pub width: f32,
    /// A character in it wasn't answered yet and draws the box for now
    /// ([`Fonts::font_for`]): the run isn't kept, and is shaped again.
    pub provisional: bool,
}

/// One glyph of a run of UI text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextGlyph {
    /// The font it is in: the run's face, or a fallback font for a
    /// character the face lacks.
    pub font: FontId,
    /// The glyph.
    pub id: u16,
    /// Its pen position.
    pub x: f32,
    /// See `x` (up is negative).
    pub y: f32,
    /// What its size is multiplied by: 1, but for a symbol drawn from a
    /// fallback font, enlarged so it stands as tall as the face's capitals
    /// (`⌘` beside `K`).
    pub scale: f32,
}

/// One glyph of a run shaped for the terminal: which, the byte of the
/// run's text it came from, its offset from the pen and its advance, in
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunGlyph {
    /// The glyph.
    pub id: u16,
    /// The first byte of its character in the run's text.
    pub cluster: u32,
    /// Offsets from the pen.
    pub dx: f32,
    /// See `dx` (up is negative).
    pub dy: f32,
    /// How far it moves the pen.
    pub advance: f32,
}

/// A rasterised glyph.
pub struct Mask {
    /// Left of the pen position.
    pub left: i32,
    /// Above the baseline.
    pub top: i32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Colour pixels (RGBA, straight alpha), else one byte of coverage each.
    pub colour: bool,
    /// The pixels.
    pub data: Vec<u8>,
}
