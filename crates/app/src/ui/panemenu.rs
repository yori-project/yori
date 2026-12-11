//! The pane menu: from a right click in a pane, "Copy",
//! "Paste", "Echo", "Stop echo" while the voice speaks, "Split
//! right" and "Split down"; or a pane's ports not drawn on its bar. No board: it takes the new-tab menu's look
//! (`newtab.rs`), the dialog's fill and border at radius 10, its
//! rows the sidebar's (30 px, radius 7, the selected fill), each with
//! its name and its key at the right; a dimmed row in the muted colour.
//! Its corner is at the pointer, moved to stay inside the window.

mod icons;

use super::menu_look::{self, Lit};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::model::layout::Rect;
use crate::model::workspace::{PaneMenu, Workspace};

/// The card's width.
pub const WIDTH: f32 = 236.0;
/// A row's height.
pub const ROW: f32 = 34.0;
/// A row's icon, and where its words start.
const ICON: f32 = 15.0;
const LABEL_X: f32 = 34.0;
/// The room a divider takes, the line in its middle.
pub(super) const DIVIDER: f32 = 9.0;
/// The card's padding.
pub(super) const PAD: f32 = 6.0;
/// The room kept between the card and the window's edge.
pub(super) const EDGE: f32 = 8.0;

/// Where the card goes: its corner at the pointer, moved left and up to
/// stay inside a window of `size`.
pub fn place(at: (f32, f32), height: f32, size: (f32, f32)) -> Rect {
    let x = at.0.min(size.0 - WIDTH - EDGE).max(EDGE);
    let y = at.1.min(size.1 - height - EDGE).max(EDGE);
    Rect::new(x.round(), y.round(), WIDTH, height)
}

/// Draw `menu` over everything, with its hits on top: a click on a row
/// picks it, a click outside closes it.
pub fn draw(s: &mut Scene, w: &Workspace, menu: &PaneMenu, look: &Look, fonts: &mut Fonts) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let (ww, wh) = s.size;
    s.hit_area(Rect::new(0.0, 0.0, ww, wh), Target::PaneMenuOutside, "");
    let items = w.pane_menu_items();
    let dividers = items.iter().filter(|i| i.divided).count();
    let height = PAD + items.len() as f32 * ROW + dividers as f32 * DIVIDER + PAD;
    let card = place(menu.at, height, (ww, wh));
    menu_look::card(s, ui, card);
    s.hit_area(card, Target::PaneMenuCard, "");

    let inner = card.x + PAD;
    let room = WIDTH - 2.0 * PAD;
    let mut y = card.y + PAD;
    for (i, item) in items.iter().enumerate() {
        if item.divided {
            let mid = (y + DIVIDER / 2.0).round();
            s.rect(Rect::new(inner + 8.0, mid, room - 16.0, 1.0), ui.dialog_border, 0.0);
            y += DIVIDER;
        }
        let row = Rect::new(inner, y, room, ROW);
        let target = Target::PaneMenuItem(i);
        let hovered = !item.dimmed && look.hover.as_ref() == Some(&target);
        menu_look::row(s, ui, row, Lit::of(!item.dimmed && menu.selected == Some(i), hovered));
        let (name, key) = if item.dimmed {
            (ui.muted.with_alpha(0.6), ui.muted.with_alpha(0.6))
        } else if menu.selected == Some(i) || hovered {
            (ui.text, ui.label)
        } else {
            (ui.secondary, ui.label)
        };
        let kx = if item.key.is_empty() {
            row.right()
        } else {
            menu_look::keycap(s, look, fonts, Rect::new(row.right() - 7.0, row.y + ROW / 2.0, 0.0, 0.0), &item.key)
        };
        icons::draw(s, item.action, Rect::new(row.x + 10.0, row.y + (ROW - ICON) / 2.0, ICON, ICON), key);
        let label = fonts.fit(Face::UiMedium, base, &item.action.label(), (kx - 8.0 - row.x - LABEL_X).max(0.0));
        text(s, fonts, Face::UiMedium, base, row.x + LABEL_X, row.y, if item.dimmed { key } else { name }, label);
        s.hit_area(row, target, item.name.as_str());
        y += ROW;
    }
}

/// One run of text in a row.
#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what (as `newtab`'s)
fn text(
    s: &mut Scene,
    fonts: &Fonts,
    face: Face,
    size: f32,
    x: f32,
    y: f32,
    colour: crate::model::theme::Rgba,
    t: String,
) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, ROW),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_opens_at_the_pointer_and_stays_inside_the_window() {
        let size = (800.0, 600.0);
        assert_eq!(place((100.0, 120.0), 200.0, size), Rect::new(100.0, 120.0, WIDTH, 200.0));
        // Near the right and bottom edges it moves left and up.
        let near = place((790.0, 590.0), 200.0, size);
        assert_eq!((near.right(), near.bottom()), (800.0 - EDGE, 600.0 - EDGE));
        // Never off the top-left either.
        assert_eq!(place((-5.0, -5.0), 200.0, size), Rect::new(EDGE, EDGE, WIDTH, 200.0));
    }
}
