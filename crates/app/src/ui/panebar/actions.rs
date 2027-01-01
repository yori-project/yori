//! The bar's buttons on one rounded track, close rightmost: zoom (only in
//! a tab of more than one pane, or zoomed), or in a solo
//! session's split the way out to a tab of its own; split; invite; and leftmost
//! the chat button, which never drops.

use super::icons::{cross, globe_icon, invite_icon, mic_icon, split_icon, to_tab_icon, zoom_icon};
use super::{Drawing, PAD};
use crate::language::messages::{browser, panes};
use crate::language::{Said, Shown};
use crate::model::blocks::LayoutPiece as Control;
use crate::model::chat::panel::Button as ChatButton;
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::panebar::Piece;
use crate::model::quick_actions::{Glyph, Placed};
use crate::model::shells::Button as ShellsButton;
use crate::model::theme::Rgba;
use crate::model::workspace::quick_actions::{MoreAnchor, PressedAt, QuickButton};
use crate::ui::chat::button as chat_button;
use crate::ui::quick_actions::{draw_action_look, draw_glyph};
use crate::ui::quick_actions_group::draw_caret_down;
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::shells::button as shells_button;
use crate::ui::text::Fonts;

/// A round button.
pub(super) const BUTTON: f32 = 26.0;
/// A group button on the track (icon + `▾` caret).
const GROUP_BUTTON: f32 = 34.0;
/// The track's padding around its buttons.
const TRACK_PAD: f32 = 2.0;
pub(super) const TRACK_HEIGHT: f32 = BUTTON + 2.0 * TRACK_PAD;
/// An icon in its button.
const ICON: f32 = 12.0;
/// The 1 px divider between quick actions and the built-in buttons, plus breathing room.
pub(super) const DIVIDER: f32 = 9.0;

type DrawIcon = fn(&mut Scene, f32, f32, f32, Rgba);

/// One button: what it does, how it's drawn and named, and whether it's
/// lit (zoomed: the arrows in the title's colour).
struct Button {
    target: Target,
    icon: DrawIcon,
    name: Shown,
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

fn quick_button_width(button: &QuickButton) -> f32 {
    if button.does.is_group() { GROUP_BUTTON } else { BUTTON }
}

/// How wide inline quick actions plus their divider are on the track.
pub(super) fn quick_inline_width(quick: &[QuickButton]) -> f32 {
    if quick.is_empty() { 0.0 } else { quick.iter().map(quick_button_width).sum::<f32>() + DIVIDER }
}

/// How wide the single `⚡` overflow button plus its divider are on the track.
pub(super) fn quick_menu_width(count: usize) -> f32 {
    if count == 0 { 0.0 } else { BUTTON + DIVIDER }
}

#[derive(Clone, Copy)]
enum QuickTrack {
    None,
    Inline,
    Menu,
}

fn quick_track(d: &Drawing) -> QuickTrack {
    if d.quick.is_empty() {
        return QuickTrack::None;
    }
    if d.shows(Piece::QuickActionsInline) {
        QuickTrack::Inline
    } else if d.shows(Piece::QuickActionsMenu) {
        QuickTrack::Menu
    } else {
        QuickTrack::None
    }
}

/// Draw the track at the bar's right: where it starts.
pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, d: &Drawing) -> f32 {
    let buttons = shown(d);
    let ui = d.ui();
    let chat_w = d.chat.map_or(0.0, |(_, w)| w);
    let shells_w = d.shells.map_or(0.0, |(_, w)| w);
    let quick_mode = quick_track(d);
    let quick_w = match quick_mode {
        QuickTrack::Inline => quick_inline_width(d.quick),
        QuickTrack::Menu => quick_menu_width(d.quick.len()),
        QuickTrack::None => 0.0,
    };
    let width = buttons.len() as f32 * BUTTON + chat_w + shells_w + quick_w + 2.0 * TRACK_PAD;
    let height = TRACK_HEIGHT;
    let track = Rect::new(d.at.right() - PAD.1 - width, d.mid() - height / 2.0, width, height);
    if track.x < d.at.x {
        return d.at.right();
    }
    s.rect(track, over(ui.text.with_alpha(0.035), ui.pane), height / 2.0);
    let y = track.y + TRACK_PAD;
    let x = draw_standard_buttons(s, d, buttons, track.right() - TRACK_PAD, y);
    let x = draw_side_buttons(s, fonts, d, x, y);
    draw_quick_section(s, fonts, d, quick_mode, x, y);
    track.x
}

fn draw_standard_buttons(s: &mut Scene, d: &Drawing, buttons: Vec<Button>, mut x: f32, y: f32) -> f32 {
    let ui = d.ui();
    for b in buttons {
        let at = Rect::new(x - BUTTON, y, BUTTON, BUTTON);
        let hovered = d.hovered(&b.target);
        if hovered {
            s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), BUTTON / 2.0);
        }
        let colour = if hovered || b.lit { ui.pane_bar_title } else { ui.pane_bar_action };
        (b.icon)(s, at.x + BUTTON / 2.0, at.y + BUTTON / 2.0, ICON, colour);
        s.hit_area(at, b.target, b.name);
        x = at.x;
    }
    x
}

fn draw_side_buttons(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, mut x: f32, y: f32) -> f32 {
    if let Some((chat, w)) = d.chat {
        let at = Rect::new(x - w, y, w, BUTTON);
        chat_button::draw(s, fonts, d.look, at, (d.pane, chat, d.named(Command::Chat, Command::Chat.title())));
        x = at.x;
    }
    if let Some((shells, w)) = d.shells {
        let at = Rect::new(x - w, y, w, BUTTON);
        let mut canvas = crate::ui::canvas::Canvas { s, look: d.look, fonts };
        shells_button::draw(&mut canvas, at, d.pane, shells);
        x = at.x;
    }
    x
}

fn draw_quick_section(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, mode: QuickTrack, x: f32, y: f32) {
    if matches!(mode, QuickTrack::None) {
        return;
    }
    let div_x = (x - DIVIDER / 2.0).round();
    s.rect(Rect::new(div_x, d.mid() - 7.0, 1.0, 14.0), d.ui().border, 0.0);
    let right_x = x - DIVIDER;
    match mode {
        QuickTrack::Inline => draw_quick_inline(s, fonts, d, y, right_x),
        QuickTrack::Menu => draw_quick_menu(s, d, Rect::new(right_x - BUTTON, y, BUTTON, BUTTON)),
        QuickTrack::None => {}
    }
}

struct InlineCtx<'a> {
    at_pane: &'a PressedAt,
    open_group: Option<&'a str>,
}

/// Draw inline quick action buttons left-to-right ending at `right_x`.
fn draw_quick_inline(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, y: f32, right_x: f32) {
    let total: f32 = d.quick.iter().map(quick_button_width).sum();
    let mut x = right_x - total;
    let at_pane = PressedAt::PaneBar(d.pane);
    let open_group = d.w.win().quick_group.as_ref().filter(|g| g.at == at_pane).map(|g| g.id.as_str());
    let ctx = InlineCtx { at_pane: &at_pane, open_group };
    let mut canvas = crate::ui::canvas::Canvas { s, look: d.look, fonts };
    for button in d.quick {
        let w = quick_button_width(button);
        let at = Rect::new(x, y, w, BUTTON);
        draw_quick_inline_button(&mut canvas, d, button, at, &ctx);
        x += w;
    }
}

fn draw_quick_inline_button(
    canvas: &mut crate::ui::canvas::Canvas,
    d: &Drawing,
    button: &QuickButton,
    at: Rect,
    ctx: &InlineCtx<'_>,
) {
    let ui = d.ui();
    let is_group = button.does.is_group();
    let target = match (&button.placed, is_group) {
        (Placed::Action(id), true) => Target::QuickGroup(id.clone(), ctx.at_pane.clone(), at),
        _ => Target::QuickAction(button.placed.clone(), ctx.at_pane.clone(), button.target.clone()),
    };
    let dimmed = button.dimmed.is_some();
    let hovered = !dimmed && d.hovered(&target);
    let group_open = matches!(&button.placed, Placed::Action(id) if ctx.open_group == Some(id.as_str()));
    if button.lit || group_open {
        canvas.s.rect(at, ui.accent.with_alpha(0.16), BUTTON / 2.0);
    } else if hovered {
        canvas.s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), BUTTON / 2.0);
    }
    let icon_x = if is_group { at.x + 5.0 } else { at.x + (BUTTON - 15.0) / 2.0 };
    let icon = Rect::new(icon_x, at.y + (BUTTON - 15.0) / 2.0, 15.0, 15.0);
    draw_action_look(canvas, &button.look, icon, dimmed);
    if is_group {
        let caret = caret_colour(ui, group_open, dimmed);
        draw_caret_down(canvas.s, at.right() - 7.5, at.y + BUTTON / 2.0, caret);
    }
    canvas.s.hit_area(at, target, canvas.look.show(button.tip.clone()));
}

fn caret_colour(ui: &crate::model::theme::UiColours, open: bool, dimmed: bool) -> Rgba {
    if open {
        ui.accent
    } else if dimmed {
        ui.muted.with_alpha(0.45)
    } else {
        ui.pane_bar_action
    }
}

/// Draw the single `⚡` overflow quick-actions button on a narrow pane bar.
fn draw_quick_menu(s: &mut Scene, d: &Drawing, at: Rect) {
    let ui = d.ui();
    let anchor = MoreAnchor::Pane(d.pane);
    let target = Target::MoreActions(anchor.clone(), at);
    let open = d.w.win().quick_more.as_ref().is_some_and(|m| m.from == anchor);
    let hovered = d.hovered(&target);
    if open {
        s.rect(at, ui.accent.with_alpha(0.16), BUTTON / 2.0);
    } else if hovered {
        s.rect(at, over(ui.text.with_alpha(0.12), ui.pane), BUTTON / 2.0);
    }
    let colour = if open {
        ui.accent
    } else if hovered {
        ui.pane_bar_title
    } else {
        ui.pane_bar_action
    };
    let icon = Rect::new(at.x + (BUTTON - 13.0) / 2.0, at.y + (BUTTON - 13.0) / 2.0, 13.0, 13.0);
    draw_glyph(s, Glyph::Bolt, icon, colour);
    s.hit_area(at, target, d.look.show(Said::AsSent(format!("Quick actions ({})", d.quick.len()))));
}

/// The built-in track is drawn from right to left.
fn shown(d: &Drawing) -> Vec<Button> {
    use Control::*;
    [Close, Zoom, Split, Browser, Mic, Invite]
        .into_iter()
        .filter(|piece| *piece == Close || piece.drops().iter().any(|p| d.shows(*p)))
        .filter_map(|piece| button(d, piece))
        .collect()
}

fn button(d: &Drawing, piece: Control) -> Option<Button> {
    let pane = d.pane;
    Some(match piece {
        Control::Close => Button {
            target: Target::Close(pane),
            icon: cross,
            name: d.named(Command::ClosePane, Command::ClosePane.title()),
            lit: false,
        },
        Control::Zoom if d.bar.to_tab => Button {
            target: Target::ToTab(pane),
            icon: to_tab_icon,
            name: d.named(Command::PaneToTab, Command::PaneToTab.title()),
            lit: false,
        },
        Control::Zoom => {
            let words = if d.bar.zoomed { panes::zoom_back() } else { panes::zoom() };
            Button {
                target: Target::Zoom(pane),
                icon: zoom_icon,
                name: d.named(Command::ZoomPane, words),
                lit: d.bar.zoomed,
            }
        }
        Control::Split => Button {
            target: Target::Split(pane),
            icon: split_icon,
            name: d.named(Command::SplitRight, panes::split()),
            lit: false,
        },
        Control::Browser => Button {
            target: Target::SplitBrowser(pane),
            icon: globe_icon,
            name: d.look.show(browser::split_browser()),
            lit: false,
        },
        Control::Invite => Button {
            target: Target::Invite(pane),
            icon: invite_icon,
            name: d.named(Command::Share, panes::invite()),
            lit: false,
        },
        Control::Mic => return mic_button(d),
        _ => return None,
    })
}

pub(super) fn draw_one(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, piece: Control, at: Rect) {
    let y = d.mid() - BUTTON / 2.;
    match piece {
        Control::QuickActions => {
            let track = Rect::new(at.x, y - TRACK_PAD, at.w, TRACK_HEIGHT);
            s.rect(track, over(d.ui().text.with_alpha(0.035), d.ui().pane), TRACK_HEIGHT / 2.);
            match quick_track(d) {
                QuickTrack::Inline => draw_quick_inline(s, fonts, d, y, track.right()),
                QuickTrack::Menu => draw_quick_menu(s, d, Rect::new(at.x, y, BUTTON, BUTTON)),
                QuickTrack::None => {}
            }
        }
        Control::Chat => {
            draw_side_buttons(s, fonts, &Drawing { shells: None, ..*d }, at.right(), y);
        }
        Control::Shells => {
            draw_side_buttons(s, fonts, &Drawing { chat: None, ..*d }, at.right(), y);
        }
        _ => {
            if let Some(button) = button(d, piece) {
                draw_standard_buttons(s, d, vec![button], at.right(), y);
            }
        }
    }
}

fn mic_button(d: &Drawing) -> Option<Button> {
    if !d.shows(Piece::Mic) {
        return None;
    }
    let mic_state = d.bar.mic.as_ref()?;
    let tip = d.named(Command::MicToggle, crate::ui::mic_pill::state_tip(d.w, mic_state));
    Some(Button {
        target: Target::Mic(crate::model::mic::MicHit::Pane(d.pane)),
        icon: mic_icon,
        name: tip,
        lit: mic_state.is_hot() || matches!(mic_state, crate::model::mic::MicState::ListeningMuted),
    })
}
