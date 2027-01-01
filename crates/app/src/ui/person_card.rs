//! The person card over the window, and "+N"'s list: drawn at the avatar
//! (or "+N") it was opened from, wherever the scene drew that this frame,
//! below it and moved in where the window has no room; nothing when the
//! scene didn't draw it, and the card closes. A full-window target under
//! it takes every other click, which only closes it. [`card`] draws a
//! person's card, [`list`] the list.

mod card;
mod list;
#[cfg(test)]
pub(super) mod tests;

use super::App;
use super::scene::{Look, Scene, Target};
use super::text::Fonts;
use crate::model::layout::Rect;
use crate::model::person_card::{Hit, Open};
use crate::model::workspace::Workspace;

/// Its width.
const WIDTH: f32 = 280.0;
/// How far its content is from its edges.
const PAD: f32 = 16.0;
/// How far it keeps from the avatar and from the window's edges.
const GAP: f32 = 6.0;

/// Draw what is open of the window's person card: whether it was, so the
/// card closes when it wasn't (the place it is drawn at isn't drawn now).
pub(super) fn draw(s: &mut Scene, w: &Workspace, open: &Open, look: &Look, fonts: &mut Fonts) -> bool {
    let at = match open {
        Open::List { more } => more,
        Open::Card(card) => &card.at,
    };
    let at = Target::Person(at.clone());
    // A hit clipped to nothing (its row scrolled away but for an edge
    // the avatar isn't on) is no avatar drawn.
    let shown = |h: &&super::scene::Hit| h.target == at && h.rect.w > 0.0 && h.rect.h > 0.0;
    let Some(anchor) = s.hits.iter().find(shown).map(|h| h.rect) else { return false };
    let x = (anchor.x).min(s.size.0 - GAP - WIDTH).max(GAP);
    let mut body = Scene { size: s.size, ..Scene::default() };
    let drawn = match open {
        Open::List { more } => list::draw(&mut body, w, more, look, fonts, x),
        Open::Card(card) => card::draw(&mut body, w, card, look, fonts, x),
    };
    let Some(height) = drawn else { return false };
    let below = anchor.bottom() + GAP;
    let y = if below + height <= s.size.1 - GAP { below } else { (anchor.y - GAP - height).max(GAP) };
    super::share::shift::shift(&mut body, y);
    let ui = &look.theme.ui;
    s.unnamed_area(Rect::new(0.0, 0.0, s.size.0, s.size.1), Target::PersonCard(Hit::Outside));
    let card = Rect::new(x, y, WIDTH, height);
    s.boxed(card, ui.dialog, ui.dialog_border, 1.0, 12.0);
    s.unnamed_area(card, Target::PersonCard(Hit::Card));
    s.items.append(&mut body.items);
    s.hits.append(&mut body.hits);
    true
}

impl App {
    /// A click on something of the open card or list.
    pub(super) fn person_card_click(&mut self, hit: Hit) {
        match hit {
            Hit::Outside => self.workspace.close_person_card(),
            Hit::Card => {}
            Hit::Row(of) => self.workspace.open_person_from_list(of),
            Hit::Role(role) => self.workspace.person_card_set_role(role),
            Hit::Remove => self.workspace.person_card_ask_remove(),
            Hit::ConfirmRemove => self.workspace.person_card_remove(),
            Hit::Keep => {
                self.workspace.person_card_keep();
            }
        }
    }
}
