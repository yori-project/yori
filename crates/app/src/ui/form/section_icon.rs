//! A settings section's glyph before its name, in the section list and
//! the narrow menu and its button (the `Settings` and `SettingsNarrow`
//! boards: an 18 px column, 10 px before the name).

use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::SectionIcon;
use crate::ui::scene::{self, Scene};

/// From where the glyph's column starts to where the name does.
pub(super) const NAME_IN: f32 = COLUMN + 10.0;
/// The glyph's column.
const COLUMN: f32 = 18.0;
/// The glyph's box, in its column, as the boards' 13 px glyph.
const SIZE: f32 = 15.0;

/// `icon` in its column from `x`, centred on `row`'s height, in `colour`.
pub(super) fn draw(s: &mut Scene, icon: SectionIcon, x: f32, row: Rect, colour: Rgba) {
    let at = Rect::new(x + (COLUMN - SIZE) / 2.0, row.y + (row.h - SIZE) / 2.0, SIZE, SIZE);
    match icon {
        SectionIcon::Rings => scene::rings(s, at.x, at.y, SIZE, colour),
        SectionIcon::HalfDisc => scene::half_disc(s, at.x, at.y, SIZE, colour),
        SectionIcon::Layout => {
            s.boxed(at, Rgba::default(), colour, 1.4, 2.5);
            s.line((at.x + 5., at.y + 1.), (at.x + 5., at.bottom() - 1.), 1.4, colour);
            s.line((at.x + 5., at.y + 6.), (at.right() - 1., at.y + 6.), 1.4, colour);
        }
        SectionIcon::Terminal => crate::ui::files::terminal_icon(s, at.x, at.y, SIZE, colour),
        SectionIcon::Note => scene::note(s, at.x, at.y, SIZE, colour),
        SectionIcon::Screen => scene::screen(s, at.x, at.y, SIZE, colour),
        SectionIcon::Lines => {
            for (y, length) in [(2.5, 15.0), (7.5, 15.0), (12.5, 9.0)] {
                s.line((at.x, at.y + y), (at.x + length, at.y + y), 1.6, colour);
            }
        }
        SectionIcon::Bolt => {
            crate::ui::quick_actions::draw_glyph(s, crate::model::quick_actions::Glyph::Bolt, at, colour);
        }
        SectionIcon::Grid => grid(s, at, colour),
    }
}

fn grid(s: &mut Scene, at: Rect, colour: Rgba) {
    for (x, y) in [(0., 0.), (9., 0.), (0., 9.), (9., 9.)] {
        s.rect(Rect::new(at.x + x, at.y + y, 6., 6.), colour, 1.5);
    }
}
