//! The settings tab's drop-down list, drawn over
//! everything under its own row's button and as wide (above it where the window
//! has no room below): at most [`DROPDOWN_ROWS`] rows at once from its top, the
//! value set in the medium face, with a mark of how far the list is scrolled
//! when there are more. A click on a row picks it, on any drop-down button
//! opens that one's list (or closes its own), and anywhere else closes it.

use super::menu_look::{self, Lit};
use super::panemenu::{EDGE, PAD};
use super::scene::{Item, Look, Scene, Target, baseline};
use super::text::{Face, Fonts};
use crate::language::messages::settings;
use crate::model::layout::Rect;
use crate::model::workspace::{Choices, DROPDOWN_ROWS, Dropdown, Workspace};

/// A row of the list.
const ROW: f32 = 28.0;
/// Between the button and the list.
const GAP: f32 = 4.0;

/// Draw `list` over everything, with its hits on top. Nothing while its
/// row's button isn't drawn: settings shows another section, and the list
/// stays open out of view until a pick, Escape or a click outside.
pub fn draw(s: &mut Scene, w: &Workspace, list: &Dropdown, look: &Look, fonts: &mut Fonts) {
    let Some(button) = s.dropdown_buttons.iter().find(|(row, _)| *row == list.row).map(|(_, rect)| *rect) else {
        return;
    };
    let (ww, wh) = s.size;
    s.hit_area(Rect::new(0.0, 0.0, ww, wh), Target::DropdownOutside, "");
    // Every button stays clickable: its own closes the list, another's
    // opens that one's in its place.
    for (row, rect) in s.dropdown_buttons.clone() {
        s.hit_area(rect, Target::DropdownButton(row), "");
    }
    let choices = w.dropdown_choices(list.row);
    let shown = choices.count().min(DROPDOWN_ROWS);
    let height = PAD + shown as f32 * ROW + PAD;
    let below = button.bottom() + GAP;
    let y = if below + height + EDGE <= wh { below } else { (button.y - GAP - height).max(EDGE) };
    let card = Rect::new(button.x, y.round(), button.w, height);
    menu_look::card(s, &look.theme.ui, card);
    s.hit_area(card, Target::DropdownCard, "");
    let more = choices.count() > shown;
    let at = Rows { list, card, choices: &choices, more };
    rows(s, w, look, fonts, &at);
    if more {
        scroll_mark(s, look, &at);
    }
}

/// The rows a list shows, in its card.
struct Rows<'a> {
    list: &'a Dropdown,
    card: Rect,
    choices: &'a Choices<'a>,
    /// Whether some don't fit: the scroll mark takes room at the right.
    more: bool,
}

/// Each row shown, from the list's top: lit where the keys or the
/// pointer are, the value set in the medium face.
fn rows(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, at: &Rows) {
    let list = at.list;
    let ui = &look.theme.ui;
    let size = look.ui_size * 12.5 / 13.0;
    let set = w.dropdown_set(list.row);
    let room = at.card.w - 2.0 * PAD - if at.more { 6.0 } else { 0.0 };
    let shown = list.top..(list.top + DROPDOWN_ROWS).min(at.choices.count());
    for (i, (value, name)) in shown.filter_map(|i| Some((i, at.choices.get(i)?))) {
        let row = Rect::new(at.card.x + PAD, at.card.y + PAD + (i - list.top) as f32 * ROW, room, ROW);
        let target = Target::DropdownItem(i);
        let hovered = look.hover.as_ref() == Some(&target);
        menu_look::row(s, ui, row, Lit::of(list.selected == i, hovered));
        let (face, colour) = match (value == set, list.selected == i || hovered) {
            (true, _) => (Face::UiMedium, ui.text),
            (false, true) => (Face::Ui, ui.text),
            (false, false) => (Face::Ui, ui.secondary),
        };
        let label = fonts.fit_shown(face, size, look.languages.show(&name), (row.w - 20.0).max(0.0));
        s.items.push(Item::Text {
            x: row.x + 10.0,
            baseline: baseline(fonts, face, size, row.y, ROW),
            face,
            size,
            spacing: 0.0,
            colour,
            text: label,
        });
        s.hit_area(row, target, look.show(settings::option(list.row.name(), name)));
    }
}

/// How far the list is scrolled: a thumb at its card's right edge.
fn scroll_mark(s: &mut Scene, look: &Look, at: &Rows) {
    let (card, top, total) = (at.card, at.list.top, at.choices.count());
    let shown = total.min(DROPDOWN_ROWS);
    let track = card.h - 2.0 * PAD;
    let thumb = (track * shown as f32 / total as f32).max(16.0);
    let most = (total - shown) as f32;
    let at = card.y + PAD + (track - thumb) * top as f32 / most;
    s.rect(Rect::new(card.right() - PAD - 3.0, at, 3.0, thumb), look.theme.ui.dialog_border, 1.5);
}
