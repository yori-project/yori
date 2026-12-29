//! Drawing a pane's bar (client.md, Pane bar) from
//! `model::panebar`, in the Float look: over a rule, its pieces
//! as soft pills. From the left: the program's icon on its chip, the
//! state dot and title, what's wrong, the folder, the branch (between its
//! icon and a down chevron), the diff and the port chips; from the right:
//! the buttons on one track (close, zoom or to a tab, split, invite, the
//! session's chat button), the people here as avatars, then
//! who drives. A shared pane has a ring. In a narrow pane the title
//! shortens first, to `model::panebar::TITLE_LEAST_SHARE` of the bar,
//! then pieces drop whole in `model::panebar::DROP_ORDER`.

mod actions;
pub(super) mod icons;
mod people;
mod ports;
#[cfg(test)]
mod tests;

use super::scene::{Frame, Item, Look, Scene, Target, baseline, over};
use super::text::{Face, Fonts};
use crate::language::messages::{commands, panes};
use crate::language::{Said, Shown, Theirs};
use crate::model::chat::panel::Button as ChatButton;
use crate::model::columns::first_columns;
use crate::model::commands::Command;
use crate::model::keymap::with_keys;
use crate::model::layout::{PaneId, Rect};
use crate::model::pane::{Pane, SeenPane, Status};
use crate::model::panebar::{self, Bar, Fit, Icon, Piece, TITLE_LEAST, Widths};
use crate::model::quick_actions::Surface;
use crate::model::shells::Button as ShellsButton;
use crate::model::theme::{Rgba, Theme, UiColours};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{PressedAt, QuickButton};

/// The gap between pieces.
const GAP: f32 = 8.0;
/// The bar's padding, left and right.
const PAD: (f32, f32) = (10.0, 8.0);
/// A pill's height, and its padding either side.
const PILL: f32 = 26.0;
const PILL_PAD: f32 = 10.0;
/// The program icon's chip, and its corners.
const PROGRAM: f32 = 24.0;
const PROGRAM_RADIUS: f32 = 8.0;
/// The state dot, and the gap after it.
const DOT: f32 = 8.0;
const DOT_GAP: f32 = 8.0;
/// The bell's dot in its pill, and the gap after it.
const MARK_DOT: f32 = 6.0;
/// The branch's icon, and the gap after it.
const BRANCH_ICON: f32 = 12.0;
const BRANCH_ICON_GAP: f32 = 6.0;
/// The down chevron after the branch, and the gap before it.
const CHEVRON: f32 = 7.0;
const CHEVRON_GAP: f32 = 6.0;
/// The face the title and what's wrong are in.
const TITLE_FACE: Face = Face::UiSemibold;
/// The title's, the pieces' words' and the diff's counts' sizes against
/// the interface's text size, 11.5 px words at 13 px (the bar's words smaller).
const TITLE_SIZE: f32 = 12.0 / 13.0;
const WORDS_SIZE: f32 = 11.5 / 13.0;
const COUNTS_SIZE: f32 = 11.0 / 13.0;

pub(super) fn bounds(rect: Rect, theme: &Theme) -> Rect {
    let inside = rect.inset(1., 1., 1., 1.);
    Rect { h: theme.pane.bar_height.min((inside.h - 1.).max(0.)), ..inside }
}

/// Draw `pane`'s bar in the card at `rect`. What a narrow pane left out,
/// in the order it dropped.
pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, f: &Frame, pane: &SeenPane, rect: Rect) -> Vec<Piece> {
    let (w, look) = (f.w, f.look);
    let ui = &look.theme.ui;
    let at = bounds(rect, look.theme);
    if at.h <= 0. || at.w <= 0. {
        return Vec::new();
    }
    s.unnamed_area(at, Target::PaneBar(pane.id));
    s.rect(Rect::new(at.x, at.bottom(), at.w, 1.0), ui.pane_bar_border, 0.0);
    let bar = panebar::bar(w, pane);
    let chat = w.chat_button(pane);
    let chat = chat.as_ref().map(|c| (c, actions::chat_width(fonts, look, c)));
    let shells = w.shells_button(pane);
    let shells = shells.as_ref().map(|sh| (sh, actions::shells_width(fonts, look, sh)));
    let quick = w.quick_buttons(Surface::PaneBar, &PressedAt::PaneBar(pane.id));
    let extra = chat.map_or(0.0, |(_, w)| w) + shells.map_or(0.0, |(_, w)| w);
    let fit = fit_pieces(fonts, look, &bar, FitRoom { room: at.w, extra, quick: &quick });
    if at.h < actions::TRACK_HEIGHT || at.w < PAD.0 + actions::fixed_width(extra) + PAD.1 {
        people::ring(s, look, &bar, rect);
        return Vec::new();
    }
    let d = Drawing { w, look, bar: &bar, pane: pane.id, at, shown: &fit.shown, chat, shells, quick: &quick };
    let right = actions::draw(s, fonts, &d) - GAP;
    let right = people::members(s, fonts, &d, right);
    let right = marks(s, fonts, &d, right);
    people::driver(s, fonts, &d, right);
    people::ring(s, look, &bar, rect);
    let x = title(s, fonts, &d, pane, fit.text);
    let x = folder(s, fonts, &d, x);
    let x = branch(s, fonts, &d, x);
    let x = diff(s, fonts, &d, x);
    ports::draw(s, fonts, &d, x);
    fit.dropped
}

/// One bar being drawn: where, for which pane, and what fits.
struct Drawing<'a> {
    w: &'a Workspace,
    look: &'a Look<'a>,
    bar: &'a Bar,
    pane: PaneId,
    /// The bar's own rect, above its rule.
    at: Rect,
    shown: &'a [Piece],
    /// The session's chat button and its width, if the bar shows one.
    chat: Option<(&'a ChatButton, f32)>,
    /// The pane's helper shells button and its width, if any helpers exist.
    shells: Option<(&'a ShellsButton, f32)>,
    /// The pane's custom quick actions, resolved in display order.
    quick: &'a [QuickButton],
}

impl Drawing<'_> {
    /// `words` and the key `command` is bound to, as a button is named.
    fn named(&self, command: Command, words: impl Into<Said>) -> Shown {
        self.look.show(with_keys(words, self.w.keymap.label(command)))
    }

    fn shows(&self, piece: Piece) -> bool {
        self.shown.contains(&piece)
    }

    fn ui(&self) -> &UiColours {
        &self.look.theme.ui
    }

    /// The pieces' words.
    fn size(&self) -> f32 {
        self.look.ui_size * WORDS_SIZE
    }

    /// The title's words.
    fn title_size(&self) -> f32 {
        self.look.ui_size * TITLE_SIZE
    }

    /// The diff's counts.
    fn mono(&self) -> f32 {
        self.look.ui_size * COUNTS_SIZE
    }

    fn mid(&self) -> f32 {
        self.at.y + self.at.h / 2.0
    }

    /// How strongly the pieces from its machine are drawn: at half
    /// strength while their values are the last of a machine not
    /// answering.
    fn strength(&self) -> f32 {
        if self.bar.stale { 0.5 } else { 1.0 }
    }

    fn hovered(&self, target: &Target) -> bool {
        self.look.hover.as_ref() == Some(target)
    }

    /// A pill `width` wide at `x`, centred on the bar's middle.
    fn pill(&self, x: f32, width: f32) -> Rect {
        Rect::new(x, self.mid() - PILL / 2.0, width, PILL)
    }
}

/// A soft pill's fill on the pane, brighter when hovered.
fn pill_fill(ui: &UiColours, hovered: bool) -> Rgba {
    over(ui.text.with_alpha(if hovered { 0.11 } else { 0.055 }), ui.pane)
}

/// The branch's width: its icon, its name and its chevron.
fn branch_width(name: f32) -> f32 {
    BRANCH_ICON + BRANCH_ICON_GAP + name + CHEVRON_GAP + CHEVRON
}

/// The space and fixed track extras available to `fit_pieces`.
struct FitRoom<'a> {
    room: f32,
    extra: f32,
    quick: &'a [QuickButton],
}

/// What fits in a bar `room` wide: each piece's width, its gap included,
/// against what never drops (buttons of width `extra` among it).
fn fit_pieces(fonts: &mut Fonts, look: &Look, bar: &Bar, space: FitRoom<'_>) -> Fit {
    let FitRoom { room, extra, quick } = space;
    let size = look.ui_size * WORDS_SIZE;
    let mono = look.ui_size * COUNTS_SIZE;
    let title_size = look.ui_size * TITLE_SIZE;
    let mut measure = |t: &str| fonts.measure(Face::Ui, size, t);
    let pill = |inner: f32| inner + 2.0 * PILL_PAD + GAP;
    let driver_w = people::driver_width(&mut measure, look, bar).map(|w| w + GAP).unwrap_or(0.0);
    let fixed = PAD.0 + PROGRAM + GAP + DOT + DOT_GAP + GAP + driver_w + actions::fixed_width(extra) + PAD.1;
    let title = fonts.measure(TITLE_FACE, title_size, look.languages.show(&bar.title).text());
    let note = bar.note.as_ref().map(|n| fonts.measure(TITLE_FACE, title_size, look.languages.show(n).text()) + GAP);
    let note = note.unwrap_or(0.0);
    let mut measure = |t: &str| fonts.measure(Face::Ui, size, t);
    let members = people::members_width(&mut measure, bar);
    let diff = bar.diff_text().map(|d| pill(fonts.measure(Face::Mono, mono, &d))).unwrap_or(0.0);
    let mut measure = |t: &str| fonts.measure(Face::Ui, size, t);
    let pieces = vec![
        (Piece::Bell, if bar.bell { pill(MARK_DOT + 6.0 + measure(look.show(panes::bell()).text())) } else { 0.0 }),
        (Piece::Cropped, bar.cropped.as_ref().map(|c| pill(measure(look.languages.show(c).text()))).unwrap_or(0.0)),
        (Piece::Folder, bar.folder.as_ref().map(|f| measure(f) + GAP).unwrap_or(0.0)),
        (Piece::Branch, bar.branch.as_ref().map(|b| pill(branch_width(measure(b)))).unwrap_or(0.0)),
        (Piece::Diff, diff),
        (Piece::QuickActionsInline, actions::quick_inline_width(quick)),
        (Piece::Members, members),
        (Piece::Ports, ports::width(&mut measure, bar)),
        (Piece::Mic, if bar.mic.is_some() { actions::BUTTON } else { 0.0 }),
        (Piece::Invite, if bar.invite { actions::BUTTON } else { 0.0 }),
        (Piece::QuickActionsMenu, actions::quick_menu_width(quick.len())),
        (Piece::Browser, actions::BUTTON),
        (Piece::Zoom, if bar.zoomable || bar.to_tab { actions::BUTTON } else { 0.0 }),
        (Piece::Split, actions::BUTTON),
    ];
    let pin_mic = bar.mic.as_ref().is_some_and(crate::model::mic::MicState::is_hot);
    panebar::fit(&Widths { fixed, title, note, pieces, pin_mic }, room)
}

fn text(s: &mut Scene, x: f32, baseline: f32, face: Face, size: f32, colour: Rgba, text: impl Into<Shown>) {
    s.items.push(Item::Text { x, baseline, face, size, spacing: 0.0, colour, text: text.into() });
}

/// The bell's mark and "cropped" as small pills, from `right` leftwards:
/// where they end.
fn marks(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, right: f32) -> f32 {
    let ui = d.ui();
    let size = d.size();
    let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
    let mut right = right;
    for (piece, words, dot) in [
        (Piece::Bell, d.bar.bell.then(|| panes::bell().into()), Some(ui.accent)),
        (Piece::Cropped, d.bar.cropped.clone(), None),
    ] {
        let Some(words) = words.filter(|_| d.shows(piece)).map(|w: Said| d.look.show(w)) else { continue };
        let lead = if dot.is_some() { MARK_DOT + 6.0 } else { 0.0 };
        let pill = d.pill(0.0, lead + fonts.measure(Face::Ui, size, words.text()) + 2.0 * PILL_PAD);
        let pill = Rect::new(right - pill.w, pill.y, pill.w, pill.h);
        s.rect(pill, pill_fill(ui, false), PILL / 2.0);
        if let Some(dot) = dot {
            s.dot(pill.x + PILL_PAD + MARK_DOT / 2.0, d.mid(), MARK_DOT, dot);
        }
        text(s, pill.x + PILL_PAD + lead, y, Face::Ui, size, ui.pane_bar_text, words);
        right = pill.x - GAP;
    }
    right
}

/// The program's chip, the state dot, the title and what's wrong, in
/// `room`: where they end.
fn title(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, pane: &Pane, room: f32) -> f32 {
    let (ui, mid) = (d.ui(), d.mid());
    let mut x = d.at.x + PAD.0;
    s.rect(Rect::new(x, mid - PROGRAM / 2.0, PROGRAM, PROGRAM), pill_fill(ui, false), PROGRAM_RADIUS);
    program_icon(s, fonts, d.look, d.bar, x + (PROGRAM - 12.0) / 2.0, mid);
    x += PROGRAM + GAP;
    s.dot(x + DOT / 2.0, mid, DOT, state_dot(d, pane));
    x += DOT + DOT_GAP;
    let size = d.title_size();
    let y = baseline(fonts, TITLE_FACE, size, d.at.y, d.at.h);
    let (title, note) = shorten(fonts, d.look, d.bar, room);
    for words in std::iter::once(title).chain(note) {
        let tw = fonts.measure(TITLE_FACE, size, words.text());
        text(s, x, y, TITLE_FACE, size, ui.pane_bar_title, words);
        x += tw + GAP;
    }
    x
}

/// The state dot's colour: its machine not answering dulls it, as its
/// tab's; an agent's state in its colour,
/// dulled as the bar's are.
fn state_dot(d: &Drawing, pane: &Pane) -> Rgba {
    let theme = d.look.theme;
    let agent = pane.terminal.as_ref().and_then(|t| crate::model::agent_list::state_of(d.w, &pane.machine, t));
    match (agent, &pane.status) {
        _ if d.bar.stale && pane.status == Status::Live => theme.ui.unreachable,
        (Some(state), Status::Live) => agent_dot(theme, state).unwrap_or(theme.ui.bar_running),
        _ => bar_dot(theme, &pane.status),
    }
}

fn bar_dot(theme: &Theme, status: &Status) -> Rgba {
    match status {
        Status::Live | Status::Starting | Status::Attaching => theme.ui.bar_running,
        Status::Unreachable | Status::Reconnecting => theme.ui.unreachable,
        _ => theme.ui.exited,
    }
}

/// The pane bar's dot for an agent in `state`: `None` for
/// one idle, which is a running terminal's.
pub(super) fn agent_dot(theme: &Theme, state: yori_client::agents::State) -> Option<Rgba> {
    use yori_client::agents::State;
    match state {
        State::NeedsYou => Some(theme.ui.bar_needs_you),
        State::Finished => Some(theme.ui.bar_finished),
        State::Working => Some(theme.ui.bar_working),
        State::Idle | State::Exited => None,
    }
}

/// The folder in the bar's muted words: where it ends.
fn folder(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32) -> f32 {
    let Some(folder) = d.bar.folder.as_ref().filter(|_| d.shows(Piece::Folder)) else { return x };
    let size = d.size();
    let y = baseline(fonts, Face::Ui, size, d.at.y, d.at.h);
    let fw = fonts.measure(Face::Ui, size, folder);
    text(s, x, y, Face::Ui, size, d.ui().pane_bar_text, d.look.show(Theirs::path(folder)));
    x + fw + GAP
}

/// The branch's pill, clickable (client.md): brighter when hovered,
/// dimmed for a machine not answering. Where it ends.
fn branch(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32) -> f32 {
    let Some(branch) = d.bar.branch.as_ref().filter(|_| d.shows(Piece::Branch)) else { return x };
    let (ui, size, mid) = (d.ui(), d.size(), d.mid());
    let target = Target::Branch(d.pane);
    let hovered = d.hovered(&target);
    let pill = d.pill(x, branch_width(fonts.measure(Face::Ui, size, branch)) + 2.0 * PILL_PAD);
    s.rect(pill, pill_fill(ui, hovered), PILL / 2.0);
    let alpha = d.strength();
    let words = if hovered { ui.pane_bar_title } else { ui.secondary }.with_alpha(alpha);
    let marks = if hovered { ui.pane_bar_title } else { ui.pane_bar_text }.with_alpha(alpha);
    let x = pill.x + PILL_PAD;
    super::changes::branch_icon(s, x + BRANCH_ICON / 2.0, mid, BRANCH_ICON, marks);
    let y = baseline(fonts, Face::UiMedium, size, d.at.y, d.at.h);
    text(s, x + BRANCH_ICON + BRANCH_ICON_GAP, y, Face::UiMedium, size, words, d.look.show(Theirs::name(branch)));
    icons::down_chevron(s, pill.right() - PILL_PAD - CHEVRON / 2.0, mid, CHEVRON, marks);
    s.hit_area(pill, target, d.look.show(panes::switch_branch(Theirs::name(branch))));
    pill.right() + GAP
}

/// The diff's counts on a pill, clickable: brighter when hovered. Where
/// it ends.
fn diff(s: &mut Scene, fonts: &mut Fonts, d: &Drawing, x: f32) -> f32 {
    let Some((added, removed)) = d.bar.diff.filter(|_| d.shows(Piece::Diff)) else { return x };
    let (ui, mono) = (d.ui(), d.mono());
    let alpha = d.strength();
    let (plus, minus) = (format!("+{added}"), format!("−{removed}"));
    let pw = fonts.measure(Face::Mono, mono, &plus);
    let space = fonts.measure(Face::Mono, mono, " ");
    let mw = fonts.measure(Face::Mono, mono, &minus);
    let target = Target::Diff(d.pane);
    let pill = d.pill(x, pw + space + mw + 2.0 * PILL_PAD);
    s.rect(pill, pill_fill(ui, d.hovered(&target)), PILL / 2.0);
    let y = baseline(fonts, Face::Mono, mono, d.at.y, d.at.h);
    let x = pill.x + PILL_PAD;
    text(s, x, y, Face::Mono, mono, ui.bar_added.with_alpha(alpha), d.look.show(Theirs::number(plus)));
    text(s, x + pw + space, y, Face::Mono, mono, ui.bar_removed.with_alpha(alpha), d.look.show(Theirs::number(minus)));
    s.hit_area(pill, target, d.look.show(commands::open_changes()));
    pill.right() + GAP
}

/// The title and the note in `room`: the title whole if both fit, else
/// shortened first, to at least [`TITLE_LEAST`] characters, then the note.
fn shorten(fonts: &mut Fonts, look: &Look, bar: &Bar, room: f32) -> (Shown, Option<Shown>) {
    let (room, size) = (room.max(0.0), look.ui_size * TITLE_SIZE);
    let title = look.languages.show(&bar.title);
    let title_w = fonts.measure(TITLE_FACE, size, title.text());
    let Some(note) = &bar.note else { return (fonts.fit_shown(TITLE_FACE, size, title, room), None) };
    let note = look.languages.show(note);
    let note_w = fonts.measure(TITLE_FACE, size, note.text()) + GAP;
    if title_w + note_w <= room {
        return (title, Some(note));
    }
    let least = first_columns(title.text(), TITLE_LEAST);
    let cut = least.len() < title.text().len();
    let least_w = if cut { fonts.measure(TITLE_FACE, size, &format!("{least}…")) } else { title_w };
    let title = fonts.fit_shown(TITLE_FACE, size, title, (room - note_w).max(least_w.min(room)));
    let used = fonts.measure(TITLE_FACE, size, title.text()) + GAP;
    let note = fonts.fit_shown(TITLE_FACE, size, note, (room - used).max(0.0));
    (title, (!note.text().is_empty()).then_some(note))
}

/// The program's icon, 12 px, centred on `mid`.
pub(super) fn program_icon(s: &mut Scene, fonts: &mut Fonts, look: &Look, bar: &Bar, x: f32, mid: f32) {
    let ui = &look.theme.ui;
    match &bar.icon {
        // The neutral terminal icon, 11 px, in the bar's muted colour.
        Icon::Terminal => icons::terminal_icon(s, x + 6.0, mid, 11.0, ui.pane_bar_text),
        // The catalog's own mark: 12 px,
        // radius 3, dulled as the board's placeholder in the bar.
        Icon::Mark { mark, .. } => super::scene::mark(s, fonts, look, mark, Rect::new(x, mid - 6.0, 12.0, 12.0)),
    }
}
