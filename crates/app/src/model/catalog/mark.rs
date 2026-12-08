//! A program's mark: our own letters on a rounded square, or its official icon, and how the pane bar dulls it.

use crate::model::theme::Rgba;

/// A program's mark: our own, one or two letters on a rounded
/// square, as the Workspace board's placeholders; or the SVG file its
/// entry's `icon` names, when that is within the bounds,
/// drawn in place of the square and its letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The letters, one or two.
    pub letters: String,
    /// The square's colour. An SVG mark is drawn at its alpha (a dimmed
    /// tab's).
    pub background: Rgba,
    /// The letters' colour.
    pub foreground: Rgba,
    /// The SVG or PNG mark, drawn instead of the letters on the square.
    pub icon: Option<crate::model::icon::Icon>,
    /// Dulled, as the pane bar draws it ([`Mark::dulled`]; the tabs draw it
    /// full since 2026-11-12): a mark's pixels are dulled as it is rasterised.
    pub dulled: bool,
}

impl Mark {
    /// Our own mark: `letters` in `foreground` on a `background` square.
    pub fn own(letters: &str, background: Rgba, foreground: Rgba) -> Mark {
        Mark { letters: letters.into(), background, foreground, icon: None, dulled: false }
    }

    /// Our generic agent mark: what a
    /// program outside the catalog that reports its status shows, our
    /// spark in the sidebar's quiet grey (`#A3ABB6`), where a catalog
    /// agent's is in its own colour.
    pub fn generic() -> Mark {
        let grey = Rgba { r: 0xA3, g: 0xAB, b: 0xB6, a: 0xFF };
        Mark::own("", grey, grey)
    }

    /// The mark as the pane bar draws it, "small and
    /// desaturated" (client.md, Pane bar): each colour at 63% of its
    /// saturation and 72.5% of its brightness, which is how the board's
    /// pane-bar placeholder (`#8A5E50` on `#1A0B06`) comes from its
    /// sidebar one (`#D9775A` on `#2A0E05`). An SVG mark's every pixel
    /// alike.
    pub fn dulled(&self) -> Mark {
        Mark {
            letters: self.letters.clone(),
            background: dull(self.background),
            foreground: dull(self.foreground),
            icon: self.icon.clone(),
            dulled: true,
        }
    }
}

/// `c` dulled as the pane bar dulls a mark ([`Mark::dulled`]).
pub fn dull(c: Rgba) -> Rgba {
    let (r, g, b) = (c.r as f32, c.g as f32, c.b as f32);
    let grey = 0.299 * r + 0.587 * g + 0.114 * b;
    let f = |x: f32| ((grey + (x - grey) * 0.63) * 0.725).round().clamp(0.0, 255.0) as u8;
    Rgba { r: f(r), g: f(g), b: f(b), a: c.a }
}
