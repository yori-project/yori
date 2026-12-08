//! A cell's colours as the terminal draws them: asked for as inks, resolved
//! against the pane's colours only when drawn.

use crate::model::render::CellView;
use crate::model::theme::Rgba;
use yori_vt::Rgb;

/// A colour as a cell asks for it, resolved when drawn so a change of the
/// default colours (the theme, OSC 10 and 11) needs no shaping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    /// The default text colour.
    Fg,
    /// The default background.
    Bg,
    /// A colour of its own.
    Rgb(Rgb),
    /// An entry of the palette (an underline's colour).
    Palette(u8),
}

/// A cell's text and background inks, as drawn: inverse swaps them, with
/// the defaults the default background as text on the default text colour.
pub(super) fn inks(cell: &CellView) -> (Ink, Ink) {
    let fg = cell.fg.map_or(Ink::Fg, Ink::Rgb);
    let bg = cell.bg.map_or(Ink::Bg, Ink::Rgb);
    if cell.style.inverse { (bg, fg) } else { (fg, bg) }
}

/// `ink` in `colors`, at `alpha`.
pub(super) fn resolve(colors: &yori_vt::Colors, ink: Ink, alpha: f32) -> Rgba {
    let c = match ink {
        Ink::Fg => rgba(colors.foreground),
        Ink::Bg => rgba(colors.background),
        Ink::Palette(i) => rgba(colors.palette[usize::from(i)]),
        Ink::Rgb(c) => rgba(c),
    };
    if alpha < 1.0 { c.with_alpha(alpha) } else { c }
}

pub(super) fn rgba(c: Rgb) -> Rgba {
    Rgba::rgb(c.r, c.g, c.b)
}
