//! The tab strip and a pane in the picture.

use super::super::controls::{Shades, plus, set, text};
use super::buttons::{self, Style, Tier};
use super::{INSET, Shot, of_surface};
use crate::model::layout::Rect;
use crate::model::quick_actions::Surface;
use crate::model::theme::Rgba;
use crate::ui::canvas::Canvas;
use crate::ui::files::terminal_icon;
use crate::ui::scene::{magnifier, over};
use crate::ui::text::Face;

/// The strip's height.
pub(super) const STRIP: f32 = 36.0;
/// A pane's bar.
const BAR: f32 = 40.0;
/// The buttons after a pane's own quick actions: chat, split and close.
const FIXED: usize = 3;

/// Draw them in `at`, going on under its foot.
pub(super) fn draw(c: &mut Canvas, shot: Shot, at: Rect) {
    strip(c, shot, Rect { h: STRIP, ..at });
    pane(c, shot, at.inset(STRIP + INSET, 0.0, -20.0, 0.0));
}

/// The colour of the window's cards.
pub(super) fn card(c: &Canvas) -> Rgba {
    c.ui().window
}

fn strip(c: &mut Canvas, shot: Shot, at: Rect) {
    let ui = c.ui();
    let mut left = at.x;
    of_surface(c, shot, Surface::NewTabMenu, |c| left = tabs(c, at));
    let small = set(c, Face::UiMedium, 13.0, ui.muted);
    let keys = if c.look.platform == crate::model::keymap::Platform::Mac { "⌘K" } else { "Ctrl K" };
    let width = c.measure(small, keys) + 46.0;
    let jump = Rect::new(at.right() - width, at.y, width, at.h);
    super::faded(c, super::DIMMED, |c| {
        c.s.rect(jump, card(c), at.h / 2.0);
        magnifier(c.s, jump.x + 13.0, jump.y + 12.0, 12.0, ui.muted);
        text(c, jump.inset(0.0, 8.0, 0.0, 34.0), small, keys);
    });
    if shot.surface == Surface::TopBar && !shot.all.items(Surface::TopBar, None).is_empty() {
        top_bar(c, shot, at, (left, jump.x));
    }
}

/// The surface's own buttons, beside Jump anywhere.
fn top_bar(c: &mut Canvas, shot: Shot, at: Rect, (left, right): (f32, f32)) {
    const PAD: f32 = 5.0;
    let lit = Shades::of(c.ui()).hover;
    let style = Style { size: (26.0, 26.0), group: 34.0, icon: 14.0, gap: 2.0, radius: 13.0, lit };
    let room = right - left - 2.0 * (8.0 + PAD);
    let (tier, width) = buttons::tier(c, shot, style, &[Tier::Named, Tier::Icons, Tier::One], room);
    let cluster = Rect::new(right - 8.0 - width - 2.0 * PAD, at.y, width + 2.0 * PAD, at.h);
    spotlight(c, cluster, card(c), at.h / 2.0);
    buttons::draw(c, shot, style, tier, (cluster.x + PAD, at.y + 5.0));
}

/// `at` in `fill`, ringed: what is being set up.
pub(super) fn spotlight(c: &mut Canvas, at: Rect, fill: Rgba, radius: f32) {
    let ring = c.ui().focus.with_alpha(0.75);
    c.s.boxed(at.inset(-1.5, -1.5, -1.5, -1.5), fill, ring, 1.5, radius + 1.5);
}

/// A session's tab, and the `+` after it: where they end.
fn tabs(c: &mut Canvas, at: Rect) -> f32 {
    let ui = c.ui();
    let (quiet, on) = (set(c, Face::UiMedium, 12.0, ui.secondary), set(c, Face::UiMedium, 12.0, ui.text_on_accent));
    let (group_w, tab_w) = (c.measure(quiet, "api"), c.measure(on, "zsh") + 38.0);
    let group = Rect::new(at.x + 3.0, at.y + 3.0, group_w + tab_w + 22.0, 30.0);
    let card_at = Rect::new(at.x, at.y, group.w + 3.0 + 37.0, at.h);
    c.s.rect(card_at, card(c), at.h / 2.0);
    c.s.rect(group, super::desk(c), 15.0);
    text(c, Rect::new(group.x + 12.0, group.y, group_w + 2.0, group.h), quiet, "api");
    let tab = Rect::new(group.right() - tab_w - 2.0, group.y + 2.0, tab_w, 26.0);
    c.s.rect(tab, ui.accent, 13.0);
    terminal_icon(c.s, tab.x + 10.0, tab.y + 7.5, 11.0, ui.text_on_accent);
    text(c, tab.inset(0.0, 4.0, 0.0, 27.0), on, "zsh");
    plus(c, group.right() + 17.0, at.y + at.h / 2.0, 10.0, ui.label);
    card_at.right()
}

fn pane(c: &mut Canvas, shot: Shot, at: Rect) {
    let ui = c.ui();
    c.s.boxed(at, ui.pane, Shades::of(ui).edge, 1.0, 14.0);
    let bar = Rect { h: BAR, ..at };
    c.s.rect(Rect::new(bar.x + 1.0, bar.bottom() - 1.0, bar.w - 2.0, 1.0), ui.border, 0.0);
    let track = track(c, shot, bar);
    of_surface(c, shot, Surface::PaneBar, |c| bar_words(c, bar, track.x - 8.0));
    super::faded(c, super::DIMMED, |c| {
        let mono = set(c, Face::Mono, 12.0, ui.label);
        let prompt = set(c, Face::Mono, 12.0, ui.focus);
        let line = Rect::new(at.x + 14.0, bar.bottom() + 9.0, at.w - 28.0, 19.0);
        let end = text(c, line, prompt, "$ ");
        text(c, Rect { x: end, w: line.right() - end, ..line }, mono, "cargo test");
        text(c, Rect { y: line.bottom(), ..line }, mono, "running 148 tests");
    });
}

/// What a pane's bar says before `right`.
fn bar_words(c: &mut Canvas, bar: Rect, right: f32) {
    let ui = c.ui();
    let mid = bar.y + bar.h / 2.0;
    let program = Rect::new(bar.x + 8.0, mid - 12.0, 24.0, 24.0);
    c.s.rect(program, Shades::of(ui).hover, 8.0);
    terminal_icon(c.s, program.x + 6.5, program.y + 6.5, 11.0, ui.label);
    c.s.dot(program.right() + 12.0, mid, 8.0, ui.running);
    let (name, folder) = (set(c, Face::UiMedium, 13.0, ui.text), set(c, Face::Ui, 12.0, ui.label));
    let from = program.right() + 24.0;
    let end = text(c, Rect::new(from, bar.y, right - from, bar.h), name, "zsh");
    text(c, Rect::new(end + 8.0, bar.y, right - end - 8.0, bar.h), folder, "~/projects/api");
}

/// The round track at the bar's right, with the pane's quick actions: where.
fn track(c: &mut Canvas, shot: Shot, bar: Rect) -> Rect {
    const DIVIDER: f32 = 9.0;
    let ui = c.ui();
    let style =
        Style { size: (26.0, 26.0), group: 34.0, icon: 15.0, gap: 0.0, radius: 13.0, lit: ui.accent.with_alpha(0.18) };
    let fixed = FIXED as f32 * 26.0;
    let shows = shot.surface == Surface::PaneBar && !shot.all.items(Surface::PaneBar, None).is_empty();
    let (tier, own) = if shows {
        // A pane's bar never names its groups.
        buttons::tier(c, shot, style, &[Tier::Icons, Tier::One], bar.w - fixed - 190.0)
    } else {
        (Tier::Icons, 0.0)
    };
    let before = if shows { own + DIVIDER } else { 0.0 };
    let width = before + fixed + 4.0;
    let track = Rect::new(bar.right() - 8.0 - width, bar.y + 5.0, width, 30.0);
    c.s.rect(track, over(ui.text.with_alpha(0.05), ui.pane), 15.0);
    if shows {
        spotlight(c, Rect::new(track.x + 2.0, track.y + 2.0, own, 26.0), Rgba::default(), 13.0);
        buttons::draw(c, shot, style, tier, (track.x + 2.0, track.y + 2.0));
        c.s.rect(Rect::new(track.x + 2.0 + own + 4.0, track.y + 8.0, 1.0, 14.0), Shades::of(ui).edge, 0.0);
    }
    super::faded(c, super::DIMMED, |c| {
        let mid = track.y + 15.0;
        let x = |i: usize| track.right() - 2.0 - fixed + 26.0 * i as f32 + 13.0;
        chat(c, x(0), mid);
        crate::ui::panebar::icons::split_icon(c.s, x(1), mid, 13.0, ui.label);
        crate::ui::panebar::icons::cross(c.s, x(2), mid, 9.0, ui.label);
    });
    track
}

/// A speech bubble centred at `(x, y)`.
fn chat(c: &mut Canvas, x: f32, y: f32) {
    let colour = c.ui().label;
    let stroke = crate::ui::files::STROKE;
    c.s.boxed(Rect::new(x - 6.0, y - 5.5, 12.0, 9.0), Rgba::default(), colour, stroke, 2.5);
    c.s.line((x - 3.0, y + 3.5), (x - 3.0, y + 6.0), stroke, colour);
    c.s.line((x - 3.0, y + 6.0), (x, y + 3.5), stroke, colour);
}
