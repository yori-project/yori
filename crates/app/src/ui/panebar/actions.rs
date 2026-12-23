//! The bar's buttons on one rounded track, close rightmost: zoom (only in
//! a tab of more than one pane, or zoomed), or in a solo
//! session's split the way out to a tab of its own; split; invite; and leftmost
//! the chat button, which never drops.

use super::icons::{cross, invite_icon, split_icon, to_tab_icon, zoom_icon};
use super::{Drawing, PAD};
use crate::model::chat::panel::Button as ChatButton;
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::panebar::Piece;
use crate::model::shells::Button as ShellsButton;
use crate::model::theme::Rgba;
use crate::ui::chat::button as chat_button;
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::shells::button as shells_button;
use crate::ui::text::Fonts;

/// A round button.
pub(super) const BUTTON: f32 = 26.0;
/// The track's padding around its buttons.
const TRACK_PAD: f32 = 2.0;
/// An icon in its button.
const ICON: f32 = 12.0;

type DrawIcon = fn(&mut Scene, f32, f32, f32, Rgba);

/// One button: what it does, how it's drawn and named, and whether it's
/// lit (zoomed: the arrows in the title's colour).
struct Button {
    target: Target,
    icon: DrawIcon,
    name: String,
    lit: bool,
}

/// The track's width with close and the chat button (`chat` wide, 0 for
/// none) alone: what never drops.
pub(super) fn fixed_width(chat: f32) -> f32 {
    BUTTON + chat + 2.0 * TRACK_PAD
}

/// How wide `chat`, a pane's chat button, is on the track.
pub(super) fn chat_width(fonts: &mut Fonts, look: &Look, chat: &ChatButton) -> f32 {
    chat_button::width(fonts, look, chat, BUTTON)
}

/// How wide `shells`, a pane's helper shells button, is on the track.
pub(super) fn shells_width(fonts: &mut Fonts, look: &Look, shells: &ShellsButton) -> f32 {
    shells_button::width(fonts, look, shells, BUTTON)
}

/// Draw the track at the bar's right: where it starts.
pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, d: &Drawing) -> f32 {
    let buttons = shown(d);
    let ui = d.ui();
    let chat_w = d.chat.map_or(0.0, |(_, w)| w);
    let shells_w = d.shells.map_or(0.0, |(_, w)| w);
    let width = buttons.len() as f32 * BUTTON + chat_w + shells_w + 2.0 * TRACK_PAD;
    let height = BUTTON + 2.0 * TRACK_PAD;
    let track = Rect::new(d.at.right() - PAD.1 - width, d.mid() - height / 2.0, width, height);
    s.rect(track, over(ui.text.with_alpha(0.035), ui.pane), height / 2.0);
    let mut x = track.right() - TRACK_PAD;
    for b in buttons {
        let at = Rect::new(x - BUTTON, track.y + TRACK_PAD, BUTTON, BUTTON);
        let hovered = d.hovered(&b.target);
        if hovered {
            s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), BUTTON / 2.0);
        }
        let colour = if hovered || b.lit { ui.pane_bar_title } else { ui.pane_bar_action };
        (b.icon)(s, at.x + BUTTON / 2.0, at.y + BUTTON / 2.0, ICON, colour);
        s.hit_area(at, b.target, b.name);
        x = at.x;
    }
    if let Some((chat, w)) = d.chat {
        let at = Rect::new(x - w, track.y + TRACK_PAD, w, BUTTON);
        chat_button::draw(s, fonts, d.look, at, (d.pane, chat, named(d, Command::Chat, "Chat")));
        x = at.x;
    }
    if let Some((shells, w)) = d.shells {
        let at = Rect::new(x - w, track.y + TRACK_PAD, w, BUTTON);
        let mut canvas = crate::ui::canvas::Canvas { s, look: d.look, fonts };
        shells_button::draw(&mut canvas, at, d.pane, shells);
    }
    track.x
}

/// A button's name: its words and the key its command is bound to.
fn named(d: &Drawing, command: Command, words: &str) -> String {
    let key = d.w.keymap.label(command).unwrap_or_default();
    format!("{words} {key}").trim_end().to_string()
}

/// The buttons shown, close first.
fn shown(d: &Drawing) -> Vec<Button> {
    let named = |command: Command, words: &str| named(d, command, words);
    let pane = d.pane;
    let mut buttons = vec![Button {
        target: Target::Close(pane),
        icon: cross,
        name: named(Command::ClosePane, "Close pane"),
        lit: false,
    }];
    if d.shows(Piece::Zoom) && d.bar.to_tab {
        let name = named(Command::PaneToTab, d.look.show(Command::PaneToTab.title()).text());
        buttons.push(Button { target: Target::ToTab(pane), icon: to_tab_icon, name, lit: false });
    } else if d.shows(Piece::Zoom) {
        let words = if d.bar.zoomed { "Zoom back" } else { "Zoom" };
        let name = named(Command::ZoomPane, words);
        buttons.push(Button { target: Target::Zoom(pane), icon: zoom_icon, name, lit: d.bar.zoomed });
    }
    if d.shows(Piece::Split) {
        let name = named(Command::SplitRight, "Split");
        buttons.push(Button { target: Target::Split(pane), icon: split_icon, name, lit: false });
    }
    if d.shows(Piece::Invite) {
        let name = named(Command::Share, "Invite people");
        buttons.push(Button { target: Target::Invite(pane), icon: invite_icon, name, lit: false });
    }
    buttons
}
