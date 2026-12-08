//! Drawing a session's chat panel (open, its people,
//! closed and expanded): where it goes beside
//! the panes ([`place`]), the panel itself, open or expanded ([`panel`]),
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
use crate::model::layout::Rect;
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;

/// An open panel's width.
pub const OPEN: f32 = 360.0;
/// What the panes keep beside an open or expanded panel: a window without
/// room for it closes the panel.
pub const PANES_KEEP: f32 = 360.0;
/// An expanded panel's column, at its widest.
pub const COLUMN: f32 = 760.0;

/// Where the panes and the chat panel shown go in `area` (the room the
/// panes would have alone): the panes' room, and the panel's place, or
/// that there is no room for it, if one shows.
pub fn place(w: &Workspace, theme: &Theme, area: Rect) -> (Rect, Option<PanelPlace>) {
    match w.chat_shown() {
        Some((_, panel)) => placed(panel.shows, theme.pane.gap, area),
        None => (area, None),
    }
}

/// [`place`] for a panel set to show as `shows`, `gap` from the panes.
fn placed(shows: Shows, gap: f32, area: Rect) -> (Rect, Option<PanelPlace>) {
    if area.w - OPEN - gap < PANES_KEEP {
        return (area, Some(PanelPlace::NoRoom));
    }
    let width = match shows {
        Shows::Open => OPEN,
        Shows::Expanded => area.w - PANES_KEEP - gap,
    };
    let panes = Rect::new(area.x, area.y, area.w - width - gap, area.h);
    let chat = Rect::new(panes.right() + gap, area.y, width, area.h);
    (panes, Some(PanelPlace::Beside(chat, shows)))
}

/// Draw the chat panel shown, where the geometry put it.
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts) {
    let Some(PanelPlace::Beside(rect, shows)) = w.win().geometry.and_then(|g| g.chat) else { return };
    let Some((key, panel)) = w.chat_shown() else { return };
    let Some(chat) = w.chats.get(&key) else { return };
    let mut canvas = super::canvas::Canvas { s, look, fonts };
    let ui = canvas.ui();
    canvas.s.rect(rect, ui.pane, look.theme.pane.radius);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_expanded_take_their_room_beside_the_panes() {
        let area = Rect::new(266.0, 56.0, 1164.0, 834.0);
        let (panes, chat) = placed(Shows::Open, 10.0, area);
        let beside = Rect::new(266.0 + 1164.0 - 360.0, 56.0, 360.0, 834.0);
        assert_eq!(chat, Some(PanelPlace::Beside(beside, Shows::Open)));
        assert_eq!(panes.w, 1164.0 - 370.0);
        let (panes, chat) = placed(Shows::Expanded, 10.0, area);
        assert_eq!(panes.w, 360.0, "the panes keep 360 px");
        assert!(matches!(chat, Some(PanelPlace::Beside(r, Shows::Expanded)) if r.w == 1164.0 - 370.0), "{chat:?}");
    }

    #[test]
    fn a_window_without_room_for_it_open_has_no_room_and_the_panes_take_it_all() {
        let narrow = Rect::new(0.0, 0.0, 729.0, 600.0);
        for shows in [Shows::Open, Shows::Expanded] {
            assert_eq!(placed(shows, 10.0, narrow), (narrow, Some(PanelPlace::NoRoom)), "{shows:?}");
        }
        let just = Rect::new(0.0, 0.0, 730.0, 600.0);
        assert!(matches!(placed(Shows::Open, 10.0, just).1, Some(PanelPlace::Beside(..))), "360 + 10 + 360");
    }
}
