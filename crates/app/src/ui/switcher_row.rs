//! A stack's row of names, which turns it to one of its nodes.

use super::scene::{Look, Scene, Target, baseline};
use super::sidebar::{text, text_size};
use super::text::{Face, Fonts};
use crate::language::{Said, Theirs};
use crate::model::blocks::{Place, Places};
use crate::model::layout::Rect;

/// Between a name and the ends of its button.
const PADDING: f32 = 12.0;
/// Between the row's top and foot and its buttons.
const INSET: f32 = 3.0;

/// The names of `stack`'s nodes in its row, the one shown lit.
pub(super) fn draw(s: &mut Scene, look: &Look, fonts: &mut Fonts, places: &Places, stack: &Place) {
    let Some(row) = stack.switcher else { return };
    let ui = &look.theme.ui;
    let size = text_size(look);
    let mut x = row.x;
    for place in places.drawn.iter().filter(|place| places.is_in(place, stack)) {
        let name = look.show(name(place));
        let left = row.right() - x;
        if left < 2.0 * PADDING {
            break;
        }
        let name = fonts.fit_shown(Face::UiMedium, size, name, left - 2.0 * PADDING);
        let width = fonts.measure(Face::UiMedium, size, name.text()) + 2.0 * PADDING;
        let button = Rect::new(x, row.y + INSET, width, (row.h - 2.0 * INSET).max(0.0));
        let target = Target::TurnStack(stack.id.clone(), place.id.clone());
        let shown = place.spot.is_some();
        if shown || look.hover.as_ref() == Some(&target) {
            let fill = if shown { ui.selected } else { ui.selected.with_alpha(0.5) };
            s.rect(button, fill, button.h / 2.0);
        }
        let colour = if shown { ui.text } else { ui.label };
        let b = baseline(fonts, Face::UiMedium, size, button.y, button.h);
        text(s, x + PADDING, b, Face::UiMedium, size, colour, name.clone());
        s.hit_area(button, target, name);
        x += width + INSET;
    }
}

/// What a node is called: its block, or for rows and columns its own name.
fn name(place: &Place) -> Said {
    place.block.map_or_else(|| Theirs::name(place.id.as_str()).into(), |block| block.title().into())
}
