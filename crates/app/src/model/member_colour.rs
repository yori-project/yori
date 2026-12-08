//! Member colours: each person's colour, dulled for the
//! pane bar, and the colour of the initials on it, which must read on
//! both.

use super::theme::{Rgba, Theme};

/// One member colour: full where an avatar is drawn whole
/// (the sidebar, the ring), dulled a little in the pane bar (`#559BE6` for
/// `#5AA9FF`, brighter than the first dulled blue, `#4A7BAA`), and the
/// colour of the initials on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemberColour {
    /// The colour.
    pub colour: Rgba,
    /// Dulled, for the pane bar.
    pub dulled: Rgba,
    /// The initials drawn on it.
    pub text: Rgba,
}

/// The contrast of two colours, as WCAG reckons it: from 1 to 21.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let luminance = |c: Rgba| {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The contrast an avatar's initials need on it, full and dulled.
pub const INITIALS_CONTRAST: f32 = 4.5;

impl Theme {
    /// The colour of the initials on member colour `i`: its own `[members]`
    /// text where that reaches [`INITIALS_CONTRAST`] on both the colour and its
    /// dulled version, else the theme's own text colour when that reads better
    /// (Yori Light's white initials give way to its dark text).
    pub fn initials(&self, i: usize) -> Rgba {
        let m = self.members[i.min(self.members.len() - 1)];
        let least = |t: Rgba| contrast(t, m.colour).min(contrast(t, m.dulled));
        if least(m.text) >= INITIALS_CONTRAST || least(self.ui.text) <= least(m.text) { m.text } else { self.ui.text }
    }
}
