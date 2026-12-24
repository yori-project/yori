//! What a history tab's list holds and how tall each part is: its rows as
//! blocks of wrapped words, before any is drawn.

use super::{AVATAR, KIND_ROOM, STEP, resume};
use crate::language::messages::history;
use crate::language::{Said, Shown};
use crate::model::history::{Line, Row, View};
use crate::ui::scene::Look;
use crate::ui::share::wrap_shown;
use crate::ui::text::{Face, Fonts};

/// One block of the list as laid out: what it is and how tall.
pub(super) enum Block {
    Day(Shown),
    Entry { line: usize, words: Vec<Shown> },
    Dropped(Vec<Shown>),
    Earlier,
    Said(Vec<Shown>, bool),
}

/// The sizes the tab is drawn at, from the UI's base size.
pub(super) struct Sizes {
    pub(super) base: f32,
    pub(super) small: f32,
    pub(super) label: f32,
    pub(super) mono: f32,
    pub(super) line_h: f32,
    pub(super) small_h: f32,
}

impl Sizes {
    pub(super) fn of(look: &Look) -> Sizes {
        let k = look.ui_size / 13.0;
        Sizes {
            base: look.ui_size,
            small: 12.0 * k,
            label: 11.0 * k,
            mono: 11.5 * k,
            line_h: (look.ui_size * 1.5).round(),
            small_h: (12.0 * k * 1.5).round(),
        }
    }
}

/// Where an entry's words start, past its time and its avatars.
pub(super) fn text_x(fonts: &mut Fonts, z: &Sizes, x: f32) -> f32 {
    x + fonts.measure(Face::Mono, z.mono, "00:00") + 12.0 + AVATAR + 2.0 * STEP + 10.0
}

impl Block {
    /// How tall it is.
    pub(super) fn height(&self, z: &Sizes) -> f32 {
        match self {
            Block::Day(_) => 34.0,
            Block::Entry { words, .. } => (words.len().max(1) as f32 * z.line_h + 16.0).max(AVATAR + 22.0),
            Block::Dropped(lines) => lines.len().max(1) as f32 * z.small_h + 24.0,
            Block::Earlier => 48.0,
            Block::Said(lines, _) => lines.len().max(1) as f32 * z.line_h + 16.0,
        }
    }
}

/// What the list holds, top to bottom: `view`'s rows, then "Show earlier"
/// and what it says, if anything. Laid out one at a time ([`block`]), so
/// only those in view are measured.
pub(super) enum Slot {
    Row(Row),
    Earlier,
    Said(Said, bool),
}

/// The slots of `view`, whose entries are drawn as `lines`.
pub(super) fn slots(view: &View, lines: &[Line]) -> Vec<Slot> {
    let mut out: Vec<Slot> = View::rows(lines).into_iter().map(Slot::Row).collect();
    if view.more {
        out.push(Slot::Earlier);
    }
    if let Some(said) = view.said() {
        // A refusal after entries were shown (a later read) in the
        // needs-you colour; alone, plainly.
        out.push(Slot::Said(said, !lines.is_empty()));
    } else if !view.read && lines.is_empty() {
        out.push(Slot::Said(history::reading().into(), false));
    }
    out
}

/// The entries a list shows, how wide it is and how far in their words
/// start.
pub(super) struct Listed<'a> {
    pub(super) lines: &'a [Line],
    pub(super) width: f32,
    pub(super) words_x: f32,
}

/// `slot` laid out for `list`.
pub(super) fn block(fonts: &mut Fonts, look: &Look, slot: &Slot, list: &Listed) -> Block {
    let z = Sizes::of(look);
    let Listed { lines, width, words_x } = *list;
    let room = (width - words_x - KIND_ROOM).max(60.0);
    match slot {
        Slot::Row(Row::Day(day)) => Block::Day(look.show(day.clone()).to_uppercase()),
        Slot::Row(Row::Entry(i)) => {
            let room = if lines[*i].resume.is_some() { (room - resume::room(z.base)).max(60.0) } else { room };
            Block::Entry {
                line: *i,
                words: wrap_shown(fonts, Face::Ui, z.base, &look.show(lines[*i].text.clone()), room),
            }
        }
        Slot::Row(Row::Dropped(i)) => {
            Block::Dropped(wrap_shown(fonts, Face::Ui, z.small, &look.show(lines[*i].text.clone()).capitalised(), room))
        }
        Slot::Earlier => Block::Earlier,
        Slot::Said(said, refused) => {
            Block::Said(wrap_shown(fonts, Face::Ui, z.base, &look.show(said.clone()), width), *refused)
        }
    }
}
