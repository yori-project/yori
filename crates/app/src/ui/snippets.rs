//! Settings' Snippets section: "New snippet", a row for each snippet with
//! its command, and the form of the one being written (`form`), beside the
//! rows where there is room and over them where there isn't. Its keys are
//! `keys`', its pointer `pointer`'s.

mod field;
mod form;
mod keys;
mod pointer;
mod running;
mod targeting;

use super::canvas::{Canvas, Type};
use super::scene::{Target, over};
use super::text::Face;
use crate::language::messages::snippets as says;
use crate::language::{Message, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::snippets::{Extent, Field, Snippet, Targeting, shown_command};
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;

/// Between the rows and the form, beside or over one another.
const GAP: f32 = 12.0;
/// The least either is wide beside the other.
const BESIDE_LEAST: f32 = 360.0;
/// A snippet's row, and the padding inside a card.
const ROW: f32 = 52.0;
const PAD: f32 = 16.0;
/// A button's height, and a line of small words'.
const BUTTON: f32 = 34.0;
const LINE: f32 = 18.0;
/// A card's corners, and a row's.
const CARD_RADIUS: f32 = 14.0;
const ROW_RADIUS: f32 = 10.0;

/// Where a click in the section landed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// "New snippet".
    New,
    /// A snippet's row, by its handle: opens it.
    Row(String),
    /// A snippet's bin: asks to delete it.
    Delete(String),
    /// A field of the form.
    Field(Field),
    /// The form's switch for always opening a new tab.
    NewTab,
    /// The form's "Save".
    Save,
    /// The form's "Cancel".
    Cancel,
}

pub(super) use keys::PressedIn;
pub(super) use pointer::FieldClicks;

/// A field of the form as drawn: where its text is, and how much shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldDrawn {
    /// Which.
    pub field: Field,
    /// Where its text goes.
    pub text: Rect,
    /// The lines and columns there is room for.
    pub room: Extent,
}

/// The section from `column`'s top: where it ends.
pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let Some(draft) = &w.snippets.draft else { return rows(c, w, column) };
    let keys = match (w.snippets.is_writing(), w.snippets_shown()) {
        (true, _) => form::Keys::Saving,
        (false, true) => form::Keys::Typing,
        (false, false) => form::Keys::Elsewhere,
    };
    let form = form::Form { w, draft, keys };
    if column.w >= 2.0 * BESIDE_LEAST + GAP {
        let half = (column.w - GAP) / 2.0;
        let left = rows(c, w, Rect { w: half, ..column });
        let right = form::draw(c, &form, Rect { x: column.x + half + GAP, w: half, ..column });
        return left.max(right);
    }
    let y = form::draw(c, &form, column) + GAP;
    rows(c, w, Rect { y, ..column })
}

/// Whether the arrow keys move over the rows.
fn rows_keyed(w: &Workspace) -> bool {
    w.snippets_shown() && w.snippets.draft.is_none()
}

/// "New snippet", then the snippets in a card, then where they are kept.
fn rows(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let on_new = rows_keyed(w) && w.snippets.row.is_none();
    let button = Button { label: says::new(), hit: Hit::New, tip: says::new(), strong: false, ringed: on_new };
    let mut y = column.y + place_button(c, button, column.x, column.y).h + GAP;
    let list = &w.snippets.list;
    if list.is_empty() {
        y = wrapped(c, says::none_yet(), Rect { y, ..column }) + GAP;
    } else {
        let card = Rect::new(column.x, y, column.w, list.len() as f32 * ROW + 2.0 * (PAD / 2.0));
        c.s.rect(card, over(c.ui().text.with_alpha(0.035), c.ui().pane), CARD_RADIUS);
        for (i, snippet) in list.iter().enumerate() {
            let at = Rect::new(card.x + PAD / 2.0, card.y + PAD / 2.0 + i as f32 * ROW, card.w - PAD, ROW);
            row(c, w, snippet, at);
        }
        y = card.bottom() + GAP;
    }
    y = wrapped(c, says::plain_text(), Rect { y, ..column });
    wrapped(c, says::shown_in_listing(), Rect { y, ..column })
}

/// A snippet's row: its name, and where it runs where it says, over its
/// command's first line, and its bin.
fn row(c: &mut Canvas, w: &Workspace, snippet: &Snippet, at: Rect) {
    let ui = c.ui();
    let target = Target::Snippets(Hit::Row(snippet.handle.clone()));
    let editing = w.snippets.draft.as_ref().and_then(|d| d.editing()).is_some_and(|s| s.handle == snippet.handle);
    let keyed = rows_keyed(w) && w.snippets.row.as_ref() == Some(&snippet.handle);
    let lift = if editing || keyed { 0.1 } else { 0.06 };
    if editing || keyed || c.look.hover.as_ref() == Some(&target) {
        c.s.rect(at, over(ui.text.with_alpha(lift), ui.pane), ROW_RADIUS);
    }
    let bin = Rect::new(at.right() - 6.0 - 30.0, at.y + (at.h - 30.0) / 2.0, 30.0, 30.0);
    let words = Rect::new(at.x + 10.0, at.y + 7.0, bin.x - at.x - 20.0, 20.0);
    let named = Type { face: Face::UiSemibold, size: c.look.ui_size, colour: ui.text };
    let name = || Theirs::name(&snippet.name);
    let shown = c.look.show(name());
    let named_w = tag(c, w, &snippet.targeting, words) - words.x;
    c.fitted_shown(Rect { w: named_w, ..words }, named, shown);
    let quiet = Type { face: Face::Mono, size: c.look.ui_size * 12.0 / 13.0, colour: ui.label };
    let line = OneLine::fitted(c, quiet, &snippet.command, words.w);
    line.draw(c, quiet, Rect { y: words.y + 19.0, h: LINE, ..words });
    c.s.hit_area(at, target, c.look.show(says::edit_named(name())));
    let target = Target::Snippets(Hit::Delete(snippet.handle.clone()));
    let lit = c.look.hover.as_ref() == Some(&target);
    bin_icon(c, bin, if lit { ui.text } else { ui.label });
    c.s.hit_area(bin, target, c.look.show(says::delete_named(name())));
}

/// How much of a row the tag may take, and what is before it.
const TAG_SHARE: f32 = 0.5;
const TAG_GAP: f32 = 12.0;

/// Where a snippet runs, at the right of `at`, in a warning's colour where
/// there is no such machine or agent: where what is before it ends.
fn tag(c: &mut Canvas, w: &Workspace, targeting: &Targeting, at: Rect) -> f32 {
    let Some(tag) = w.snippet_tag(targeting) else { return at.right() };
    let in_doubt = w.machine_in_doubt(targeting).or_else(|| w.agent_in_doubt(targeting)).is_some();
    let colour = if in_doubt { c.ui().needs_you_text } else { c.ui().label };
    let set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour };
    let tag = c.look.languages.show(&tag);
    let tag = c.fonts.fit_shown(set.face, set.size, tag, at.w * TAG_SHARE);
    let x = at.right() - c.measure(set, tag.text());
    c.text(Rect { x, ..at }, set, tag);
    x - TAG_GAP
}

/// Between a command's first line and how many more it has.
const MORE_GAP: f32 = 12.0;

/// A command on one line: its first, cut to fit, then "+2 lines", kept whole,
/// where there are more.
pub(super) struct OneLine {
    first: Shown,
    /// How many more there are, and where that goes from the line's left.
    more: Option<(Shown, f32)>,
    width: f32,
}

impl OneLine {
    /// `command` in at most `width`.
    pub(super) fn fitted(c: &mut Canvas, set: Type, command: &str, width: f32) -> OneLine {
        let (lines, more) = shown_command(command, 1);
        let more = (more > 0).then(|| c.look.show(says::more_lines(more as u64)));
        let more_w = more.as_ref().map_or(0.0, |more| MORE_GAP + c.measure(set, more.text()));
        let first = c.look.show(Theirs::typed(lines.into_iter().next().unwrap_or_default()));
        let first = c.fonts.fit_shown(set.face, set.size, first, (width - more_w).max(0.0));
        let first_w = c.measure(set, first.text());
        OneLine { first, more: more.map(|more| (more, first_w + MORE_GAP)), width: first_w + more_w }
    }

    pub(super) fn width(&self) -> f32 {
        self.width
    }

    pub(super) fn draw(self, c: &mut Canvas, set: Type, at: Rect) {
        c.text(at, set, self.first);
        if let Some((more, x)) = self.more {
            c.text(Rect { x: at.x + x, ..at }, set, more);
        }
    }
}

/// A bin: a lid, and a can under it.
fn bin_icon(c: &mut Canvas, at: Rect, colour: Rgba) {
    let (x, y) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
    let mut line = |from: (f32, f32), to: (f32, f32)| {
        c.s.line((x + from.0, y + from.1), (x + to.0, y + to.1), 1.3, colour);
    };
    line((-6.0, -4.0), (6.0, -4.0));
    line((-2.0, -6.0), (2.0, -6.0));
    line((-4.5, -4.0), (-3.5, 6.0));
    line((4.5, -4.0), (3.5, 6.0));
    line((-3.5, 6.0), (3.5, 6.0));
}

/// Small quiet `words` over as many lines as `at`'s width needs: where they
/// end.
fn wrapped(c: &mut Canvas, words: Message, at: Rect) -> f32 {
    let set = Type { face: Face::Ui, size: c.look.ui_size * 12.0 / 13.0, colour: c.ui().label };
    let words = c.look.show(words);
    paragraph(c, set, &words, at)
}

/// `words` in `set` over as many lines as `at`'s width needs: where they end.
fn paragraph(c: &mut Canvas, set: Type, words: &Shown, at: Rect) -> f32 {
    let mut y = at.y;
    for line in c.wrap(set, words, at.w) {
        c.text(Rect { y, h: LINE, ..at }, set, line);
        y += LINE;
    }
    y
}

/// A pill button.
struct Button {
    label: Message,
    hit: Hit,
    tip: Message,
    /// In the accent's colour: what the form is for.
    strong: bool,
    /// Whether the arrow keys are on it.
    ringed: bool,
}

/// `button` with its left top at `(x, y)`: where it went.
fn place_button(c: &mut Canvas, button: Button, x: f32, y: f32) -> Rect {
    let ui = c.ui();
    let colour = if button.strong { ui.text_on_accent } else { ui.text };
    let set = Type { face: Face::UiSemibold, size: c.look.ui_size * 12.5 / 13.0, colour };
    let label = c.look.show(button.label);
    let at = Rect::new(x, y, c.measure(set, label.text()) + 28.0, BUTTON);
    let target = Target::Snippets(button.hit);
    let fill = match (button.strong, c.look.hover.as_ref() == Some(&target)) {
        (true, _) => ui.accent,
        (false, true) => ui.selected,
        (false, false) => over(ui.text.with_alpha(0.1), ui.pane),
    };
    let edge = if button.ringed && c.look.focused { ui.accent } else { fill };
    c.s.boxed(at, fill, edge, 1.0, at.h / 2.0);
    c.text(Rect { x: at.x + 14.0, ..at }, set, label);
    c.s.hit_area(at, target, c.look.show(button.tip));
    at
}
