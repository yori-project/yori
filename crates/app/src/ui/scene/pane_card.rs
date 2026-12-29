//! A pane's card, and the content area when no pane is open: its border,
//! its bar and what it shows. Its own module as the card every kind of
//! pane is drawn in.

use super::item::Item;
use super::pane_overlays::note_card;
use super::target::Target;
use super::{Frame, Look, Scene, baseline, over, size};
use crate::language::messages::{commands, footer, panes};
use crate::language::{Said, Shown, Theirs};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::pane::SeenPane;
use crate::model::workspace::{Daemon, Workspace};
use crate::ui::sidebar::plus;
use crate::ui::text::{Face, Fonts};

pub(super) fn empty(s: &mut Scene, f: &Frame, fonts: &mut Fonts, node: &crate::model::blocks::NodeId, card: Rect) {
    let (w, look) = (f.w, f.look);
    let ui = &look.theme.ui;
    s.pane_card(look, card, w.focused_group(node));
    if w.several_groups() {
        s.unnamed_area(card, Target::EmptyPanes);
    }
    let no_servers =
        w.machines.remote_only && w.machines.visible_owned().next().is_none() && w.machines.shared().next().is_none();
    if matches!(w.daemon, Daemon::Connected) && no_servers {
        empty_remote_only(s, look, fonts, card);
        return;
    }
    let fitted = fonts.fit_shown(Face::Ui, look.ui_size, no_tab_words(w, look), card.w - 40.0);
    let tw = fonts.measure(Face::Ui, look.ui_size, fitted.text());
    s.items.push(Item::Text {
        x: (card.x + (card.w - tw) / 2.0).round(),
        baseline: baseline(fonts, Face::Ui, look.ui_size, card.y, card.h),
        face: Face::Ui,
        size: look.ui_size,
        spacing: 0.0,
        colour: ui.muted,
        text: fitted,
    });
}

/// The picked block waits for an agent. A chosen block opens its own picker.
pub(super) fn empty_terminal(
    s: &mut Scene,
    look: &Look,
    fonts: &mut Fonts,
    node: &crate::model::blocks::Place,
    card: Rect,
) {
    let ui = &look.theme.ui;
    s.pane_card(look, card, false);
    let label = if node.draws.shows_chosen {
        commands::choose_terminal()
    } else {
        crate::language::messages::blocks::pick_agent()
    };
    let text = fonts.fit_shown(Face::Ui, look.ui_size, look.show(label), (card.w - 40.0).max(0.0));
    let width = fonts.measure(Face::Ui, look.ui_size, text.text());
    let x = (card.x + (card.w - width) / 2.0).round();
    if node.draws.shows_chosen {
        let target = Target::ChooseTerminal(node.id.clone());
        let button = Rect::new(x - 12.0, card.y + card.h / 2.0 - 16.0, width + 24.0, 32.0).shared(card);
        let fill = if look.hover.as_ref() == Some(&target) { ui.selected } else { ui.selected.with_alpha(0.7) };
        s.rect(button, fill, 6.0);
        s.hit_area(button, target, text.clone());
    }
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, Face::Ui, look.ui_size, card.y, card.h),
        face: Face::Ui,
        size: look.ui_size,
        spacing: 0.0,
        colour: ui.text,
        text,
    });
}

/// What the window says while no tab is open.
fn no_tab_words(w: &Workspace, look: &Look) -> Shown {
    match &w.daemon {
        Daemon::Connecting if w.machines.remote_only => look.show(panes::opening_home()),
        Daemon::Connecting => look.show(footer::connecting()).capitalised(),
        Daemon::Unavailable(why) => look.show(Said::AsSent(why.clone())),
        Daemon::Connected => look.show(match w.keymap.label(Command::NewTab).map(Theirs::keys) {
            Some(keys) if w.machines.remote_only => panes::no_tabs_remote(keys),
            Some(keys) => panes::no_tabs_keys(keys),
            None => panes::no_tabs(),
        }),
    }
}

/// The "Add a machine" button's plus, and the space after it.
const PLUS: f32 = 16.0;

/// Welcome prompt shown in remote-only mode before any Linux server is paired.
fn empty_remote_only(s: &mut Scene, look: &Look, fonts: &mut Fonts, card: Rect) {
    let ui = &look.theme.ui;
    let title = look.show(panes::connect_to_server());
    let title = fonts.fit_shown(Face::UiSemibold, look.ui_size * 15.0 / 13.0, title, card.w - 48.0);
    let sub = fonts.fit_shown(Face::Ui, look.ui_size, look.show(panes::connect_help()), card.w - 48.0);
    let mid_y = (card.y + card.h / 2.0).round();
    let tw = fonts.measure(Face::UiSemibold, look.ui_size * 15.0 / 13.0, title.text());
    s.items.push(Item::Text {
        x: (card.x + (card.w - tw) / 2.0).round(),
        baseline: baseline(fonts, Face::UiSemibold, look.ui_size * 15.0 / 13.0, mid_y - 46.0, 24.0),
        face: Face::UiSemibold,
        size: look.ui_size * 15.0 / 13.0,
        spacing: 0.0,
        colour: ui.text,
        text: title,
    });
    let sw = fonts.measure(Face::Ui, look.ui_size, sub.text());
    s.items.push(Item::Text {
        x: (card.x + (card.w - sw) / 2.0).round(),
        baseline: baseline(fonts, Face::Ui, look.ui_size, mid_y - 18.0, 20.0),
        face: Face::Ui,
        size: look.ui_size,
        spacing: 0.0,
        colour: ui.muted,
        text: sub,
    });
    let label = look.show(commands::connect_machine());
    let bw = fonts.measure(Face::UiMedium, look.ui_size, label.text()) + 28.0 + PLUS;
    let btn = Rect::new((card.x + (card.w - bw) / 2.0).round(), mid_y + 14.0, bw, 32.0);
    let hovered = look.hover.as_ref() == Some(&Target::AddMachine);
    let fill = if hovered { ui.accent.with_alpha(0.9) } else { ui.accent };
    s.rect(btn, fill, 8.0);
    s.items.push(Item::Text {
        x: btn.x + 14.0 + PLUS,
        baseline: baseline(fonts, Face::UiMedium, look.ui_size, btn.y, btn.h),
        face: Face::UiMedium,
        size: look.ui_size,
        spacing: 0.0,
        colour: ui.text_on_accent,
        text: label.clone(),
    });
    plus(s, btn.x + 14.0 + 5.0, btn.y + btn.h / 2.0, 15.0, ui.text_on_accent);
    s.hit_area(btn, Target::AddMachine, label);
}

/// Where a pane's card goes, and whether its pane is focused.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub(super) rect: Rect,
    pub(super) focused: bool,
}

/// `pane`'s card at `place`: its border and bar, its terminal, its find
/// field, and the note over it.
pub(super) fn pane_card(s: &mut Scene, fonts: &mut Fonts, f: &Frame, pane: &SeenPane, place: Place) {
    let (theme, rect) = (f.look.theme, place.rect);
    s.pane_card(f.look, rect, place.focused);
    s.unnamed_area(rect, Target::Pane(pane.id));
    // Its bar, under the bar's own buttons: where the pane is dragged from.
    let bar = Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w - 2.0, theme.pane.bar_height);
    s.unnamed_area(bar, Target::PaneBar(pane.id));

    // The pane bar: `panebar`.
    let dropped = crate::ui::panebar::draw(s, fonts, f, pane, rect);
    s.bars.push((pane.id, dropped.iter().map(|p| p.as_str()).collect()));

    // The terminal, under the bar, with its padding.
    let inner = f.g.terminal_rect(rect);
    terminal(s, fonts, f.look, pane, Place { rect: inner, focused: place.focused });
    // Its find field, while open.
    crate::ui::terminal::find::draw_field(s, f.look, fonts, pane, inner);
    over_terminal(s, fonts, f, pane, inner);
}

/// `pane`'s terminal in `place`, and what an input method is composing.
fn terminal(s: &mut Scene, fonts: &mut Fonts, look: &Look, pane: &SeenPane, place: Place) {
    use crate::ui::terminal::CursorLook;
    let Place { rect: inner, focused } = place;
    // Solid in every pane of a focused window, someone else driving or
    // not;
    // hollow while the window doesn't have the keyboard. Only the focused
    // pane's blinks.
    let cursor = if !look.focused {
        CursorLook::Hollow
    } else if !focused || look.blink_on {
        CursorLook::Solid
    } else {
        CursorLook::Off
    };
    let drawn = crate::ui::terminal::draw(s, pane, inner, look, fonts, cursor);
    if focused {
        s.cursor = drawn.cursor;
    }
    // What an input method is composing: at the cursor, over the
    // terminal, underlined, and only while this pane drives.
    if let (Some(text), Some(at)) = (pane.marked.as_deref().filter(|_| pane.is_driving()), drawn.cursor) {
        // Within the pane: what doesn't fit right of the cursor is cut.
        let room = (inner.right() - at.x).max(at.w);
        let text = fonts.fit(Face::Mono, look.mono_size, text, room);
        let width = fonts.measure(Face::Mono, look.mono_size, &text).max(at.w);
        marked(s, fonts, look, text, Rect::new(at.x, at.y, width.min(room), at.h));
    }
}

/// What an input method is composing, `text`, on its `fill`, underlined.
fn marked(s: &mut Scene, fonts: &mut Fonts, look: &Look, text: String, fill: Rect) {
    let ui = &look.theme.ui;
    s.rect(fill, ui.pane, 0.0);
    s.items.push(Item::Text {
        x: fill.x,
        baseline: baseline(fonts, Face::Mono, look.mono_size, fill.y, fill.h),
        face: Face::Mono,
        size: look.mono_size,
        spacing: 0.0,
        colour: ui.text,
        text: Theirs::typed(text).into(),
    });
    s.rect(Rect::new(fill.x, fill.bottom() - 2.0, fill.w, 1.0), ui.text, 0.0);
}

/// Over `pane`'s terminal at `inner`: a change of control, an ask's end,
/// or keys going nowhere, as a note at its bottom for 3 s (the needs-you
/// note in the needs-you colour).
fn over_terminal(s: &mut Scene, fonts: &mut Fonts, f: &Frame, pane: &SeenPane, inner: Rect) {
    let look = f.look;
    if let Some(note) = pane.announcement() {
        let lines = note_card(s, look, fonts, inner, note);
        s.notes.push((pane.id, lines));
    }
}

impl Scene {
    /// The common ground and focus ring under every kind of pane.
    pub(in crate::ui) fn pane_card(&mut self, look: &Look, rect: Rect, focused: bool) {
        let ui = &look.theme.ui;
        let border = if focused { over(ui.focus, ui.pane) } else { ui.border };
        let fill = self.pane_background(look, rect);
        self.boxed(rect, fill, border, size::BORDER, look.theme.pane.radius);
    }
}
