//! Terminals' default look, and the colours a pane's screen gets from it.

use super::Rgba;

/// Terminals' default look: what a program hasn't set itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// Default text.
    pub foreground: Rgba,
    /// Default background.
    pub background: Rgba,
    /// The cursor.
    pub cursor: Rgba,
    /// Text under a block cursor.
    pub cursor_text: Rgba,
    /// Selected text's background.
    pub selection: Rgba,
    /// The 16 basic colours, when the theme sets them.
    pub palette: Vec<Rgba>,
}

impl Look {
    /// The default colours and palette a pane's screen gets from this look:
    /// programs' own (OSC 4, 10, 11, 12) still win. A theme of 16 colours gets
    /// the usual 6×6×6 cube and grey ramp above them.
    pub fn default_colors(&self) -> yori_vt::DefaultColors {
        let rgb = |c: Rgba| yori_vt::Rgb::new(c.r, c.g, c.b);
        let palette = (!self.palette.is_empty()).then(|| {
            let mut out = [yori_vt::Rgb::default(); 256];
            for (i, slot) in out.iter_mut().enumerate() {
                *slot = match self.palette.get(i) {
                    Some(c) => rgb(*c),
                    None => standard_colour(i as u8),
                };
            }
            out
        });
        yori_vt::DefaultColors {
            foreground: Some(rgb(self.foreground)),
            background: Some(rgb(self.background)),
            cursor: Some(rgb(self.cursor)),
            palette,
        }
    }
}

/// Colour `i` of the 256 as terminals commonly number them: above the 16
/// basic ones, a 6×6×6 cube and then 24 greys.
fn standard_colour(i: u8) -> yori_vt::Rgb {
    match i {
        16..=231 => {
            let n = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            yori_vt::Rgb::new(level(n / 36), level((n / 6) % 6), level(n % 6))
        }
        232..=255 => {
            let v = 8 + (i - 232) * 10;
            yori_vt::Rgb::new(v, v, v)
        }
        // The basic 16 come from the theme; these only fill a short palette.
        _ => yori_vt::Rgb::new(0x80, 0x80, 0x80),
    }
}
