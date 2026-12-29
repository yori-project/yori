//! Drawing a session's chat panel (open, its people,
//! closed and expanded): the panel itself, open or expanded ([`panel`]),
//! and a pane bar's chat button with its unread count ([`button`]).
//! Everything it shows is the model's (`model::chat`); its colours,
//! spacing and type are the Float look's.

pub(super) mod button;
mod cards;
mod composer;
pub(super) mod count_pill;
mod icons;
mod keys;
mod links;
mod list;
mod panel;
mod people;
mod runs;

use super::scene::{Look, Scene};
use super::text::Fonts;
use crate::model::chat::panel::{PanelPlace, Shows};
use crate::model::workspace::Workspace;

/// An expanded panel's column, at its widest.
pub const COLUMN: f32 = 760.0;

/// Draw the chat panel shown, where the geometry put it.
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(PanelPlace::Beside(rect, shows)) = w.win().geometry.and_then(|g| g.chat) else { return };
    let Some((key, panel)) = w.chat_shown() else { return };
    let Some(chat) = w.chats.get(&key) else { return };
    let mut canvas = super::canvas::Canvas { s, look, fonts };
    let ui = canvas.ui();
    if look.replaces_fill() {
        canvas.s.node_background(look, rect, look.theme.pane.radius)
    } else {
        canvas.s.rect(rect, ui.pane, look.theme.pane.radius);
    }
    let place = panel::Place { w, key: &key, chat, panel, rect };
    panel::draw(&mut canvas, &place, shows == Shows::Expanded);
}

/// The sizes a panel is drawn at, from the UI's base size (13 px by
/// default).
#[derive(Clone, Copy)]
struct Sizes {
    k: f32,
}

impl Sizes {
    fn of(look: &Look) -> Sizes {
        Sizes { k: look.ui_size / 13.0 }
    }

    /// `px` at a 13 px base size, scaled to this base size.
    fn px(self, px: f32) -> f32 {
        px * self.k
    }
}
