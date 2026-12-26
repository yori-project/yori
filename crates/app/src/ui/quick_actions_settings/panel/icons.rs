//! The icon of a snippet's action or a group: one of the app's glyphs in a
//! colour, or the person's own.

use super::super::Hit;
use super::super::controls::{Shades, faded, hit, is_over, plus};
use super::form::{caption, note};
use crate::model::layout::Rect;
use crate::model::quick_actions::{ChosenIcon, Glyph, QuickActionDraft, Tint};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::ui::canvas::Canvas;
use crate::ui::quick_actions::{draw_glyph, draw_user_icon};

/// A tile.
const TILE: f32 = 30.0;
/// The least between two tiles.
const BETWEEN: f32 = 4.0;

/// Where tile after tile goes, in rows over the whole width.
struct Tiles {
    at: Rect,
    in_row: usize,
    drawn: usize,
}

impl Tiles {
    fn in_width(at: Rect) -> Tiles {
        Tiles { at, in_row: (((at.w + BETWEEN) / (TILE + BETWEEN)).floor() as usize).max(2), drawn: 0 }
    }

    fn next(&mut self) -> Rect {
        let (row, column) = (self.drawn / self.in_row, self.drawn % self.in_row);
        self.drawn += 1;
        let step = (self.at.w - TILE) / (self.in_row - 1) as f32;
        Rect::new(self.at.x + column as f32 * step, self.at.y + row as f32 * (TILE + BETWEEN), TILE, TILE)
    }

    fn bottom(&self) -> f32 {
        self.at.y + self.drawn.div_ceil(self.in_row) as f32 * (TILE + BETWEEN) - BETWEEN
    }
}

/// Draw the choice in `at`, from its top, for an action that has it: where it
/// ends, with the room under it.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, draft: &QuickActionDraft, at: Rect) -> f32 {
    let Some((icon, tint)) = draft.look() else { return at.y };
    let colour = tint.colour(c.ui());
    let y = caption(c, at, "Icon");
    let mut tiles = Tiles::in_width(Rect { y, ..at });
    for glyph in Glyph::ALL {
        let (at, on) = (tiles.next(), *icon == ChosenIcon::Glyph(*glyph));
        let mark = tile(c, at, on, (Hit::Glyph(*glyph), &format!("Icon: {}", glyph.word())), colour);
        draw_glyph(c.s, *glyph, at.inset(7.0, 7.0, 7.0, 7.0), mark);
    }
    for own in &w.quick_actions.icons {
        let (at, on) = (tiles.next(), *icon == ChosenIcon::File(own.file.clone()));
        tile(c, at, on, (Hit::CustomIcon(own.file.clone()), &format!("Custom icon: {}", own.file)), colour);
        draw_user_icon(c, &own.icon, at.inset(6.0, 6.0, 6.0, 6.0), false);
    }
    let at_add = tiles.next();
    let mark = tile(c, at_add, false, (Hit::AddIconFile, "Add your own SVG or PNG"), colour);
    plus(c, at_add.x + TILE / 2.0, at_add.y + TILE / 2.0, 11.0, mark);
    let own = matches!(icon, ChosenIcon::File(_));
    let y = faded(c, if own { 0.3 } else { 1.0 }, |c| {
        tints(c, Rect { y: tiles.bottom() + 14.0, ..at }, (!own).then_some(tint))
    });
    let own_note = "Your own icon keeps its own colours.";
    let y = if own { note(c, Rect { y: y + 7.0, ..at }, own_note, c.ui().label) } else { y };
    y + 18.0
}

/// One tile, and the colour of what goes in it.
fn tile(c: &mut Canvas, at: Rect, on: bool, (does, label): (Hit, &str), colour: Rgba) -> Rgba {
    let ui = c.ui();
    let lit = is_over(c, &does);
    if on {
        c.s.boxed(at, colour.with_alpha(0.18), colour, 1.5, 8.0);
    } else if lit {
        c.s.rect(at, Shades::of(ui).tile, 8.0);
    }
    hit(c, at, does, label);
    match (on, lit) {
        (true, _) => colour,
        (false, true) => ui.text,
        (false, false) => ui.muted,
    }
}

fn tints(c: &mut Canvas, at: Rect, chosen: Option<Tint>) -> f32 {
    const DOT: f32 = 20.0;
    for (i, tint) in Tint::ALL.iter().enumerate() {
        let dot = Rect::new(at.x + 3.0 + i as f32 * (DOT + 10.0), at.y, DOT, DOT);
        let colour = tint.colour(c.ui());
        if chosen == Some(*tint) {
            c.s.boxed(dot.inset(-4.5, -4.5, -4.5, -4.5), Rgba::default(), colour, 2.0, DOT / 2.0 + 4.5);
        }
        c.s.rect(dot, colour, DOT / 2.0);
        if chosen.is_some() {
            hit(c, dot.inset(-4.0, -4.0, -4.0, -4.0), Hit::Tint(*tint), format!("Tint: {}", tint.word()));
        }
    }
    at.y + DOT
}
