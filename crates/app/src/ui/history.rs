//! Drawing a session history tab from `model::history`. In its pane's card, a centred
//! column: the session's name and its machine, then the entries newest
//! first, each day's under its heading (the section labels: upper case,
//! spaced 0.8 px) on a soft card, each its time in mono, the avatars of
//! whoever it names in their member colours (up to three, overlapping),
//! its words, wrapped where the tab is narrow (the time and avatars stay),
//! and a tag for its kind; "Show earlier" after the last; the dropped
//! entries' quiet note at the very bottom. Only the rows in view are
//! drawn. An agent's start that can be resumed has a Resume button before
//! its tag ([`resume`]).

mod resume;

use super::scene::{Item, Look, Scene, Target, baseline, clip};
use super::text::{Face, Fonts};
use crate::model::history::{Line, Row, View, capitalised};
use crate::model::history_kind::kind;
use crate::model::layout::{PaneId, Rect};
use crate::model::person_card::Place;
use crate::model::theme::Rgba;
use crate::model::workspace::{Workspace, history_colour};
use std::collections::BTreeMap;
use yori_client::Fingerprint;

/// Something clickable in a history tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The list: the wheel scrolls it.
    List,
    /// "Show earlier".
    Earlier,
    /// An entry's Resume button.
    Resume {
        /// The entry's number.
        number: u64,
        /// It can't run there now: it only says why.
        dimmed: bool,
    },
}

/// An avatar's size.
const AVATAR: f32 = 18.0;
/// How far each avatar after the first sits from the one before.
const STEP: f32 = 12.0;
/// The pane's padding.
const PAD: f32 = 20.0;
/// The column's widest.
const COLUMN: f32 = 860.0;
/// A day's card: its corners and its padding either side.
const CARD_RADIUS: f32 = 14.0;
const CARD_PAD: f32 = 14.0;
/// The room an entry's kind tag takes at its right; its height.
const KIND_ROOM: f32 = 96.0;
const KIND: f32 = 22.0;

#[allow(clippy::too_many_arguments)] // one run of text: where, in what, and what
fn text(s: &mut Scene, fonts: &Fonts, face: Face, size: f32, x: f32, y: f32, h: f32, colour: Rgba, t: String) {
    s.items.push(Item::Text {
        x,
        baseline: baseline(fonts, face, size, y, h),
        face,
        size,
        spacing: 0.0,
        colour,
        text: t.into(),
    });
}

/// One block of the list as laid out: what it is and how tall.
enum Block {
    Day(String),
    Entry { line: usize, words: Vec<String> },
    Dropped(Vec<String>),
    Earlier,
    Said(Vec<String>, bool),
}

/// The sizes the tab is drawn at, from the UI's base size.
struct Sizes {
    base: f32,
    small: f32,
    label: f32,
    mono: f32,
    line_h: f32,
    small_h: f32,
}

impl Sizes {
    fn of(look: &Look) -> Sizes {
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
fn text_x(fonts: &mut Fonts, z: &Sizes, x: f32) -> f32 {
    x + fonts.measure(Face::Mono, z.mono, "00:00") + 12.0 + AVATAR + 2.0 * STEP + 10.0
}

impl Block {
    fn height(&self, z: &Sizes) -> f32 {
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
enum Slot {
    Row(Row),
    Earlier,
    Said(String, bool),
}

fn slots(view: &View, lines: &[Line]) -> Vec<Slot> {
    let mut out: Vec<Slot> = View::rows(lines).into_iter().map(Slot::Row).collect();
    if view.more {
        out.push(Slot::Earlier);
    }
    if let Some(said) = view.said() {
        // A refusal after entries were shown (a later read) in the
        // needs-you colour; alone, plainly.
        out.push(Slot::Said(said, !lines.is_empty()));
    } else if !view.read && lines.is_empty() {
        out.push(Slot::Said("Reading the history…".into(), false));
    }
    out
}

/// `slot` laid out for a list `width` wide whose entries' words start
/// `words_x` in.
fn block(fonts: &mut Fonts, z: &Sizes, slot: &Slot, lines: &[Line], width: f32, words_x: f32) -> Block {
    let room = (width - words_x - KIND_ROOM).max(60.0);
    match slot {
        Slot::Row(Row::Day(day)) => Block::Day(day.to_uppercase()),
        Slot::Row(Row::Entry(i)) => {
            let room = if lines[*i].resume.is_some() { (room - resume::room(z.base)).max(60.0) } else { room };
            Block::Entry { line: *i, words: super::share::wrap(fonts, Face::Ui, z.base, &lines[*i].text, room) }
        }
        Slot::Row(Row::Dropped(i)) => {
            Block::Dropped(super::share::wrap(fonts, Face::Ui, z.small, &capitalised(&lines[*i].text), room))
        }
        Slot::Earlier => Block::Earlier,
        Slot::Said(said, refused) => Block::Said(super::share::wrap(fonts, Face::Ui, z.base, said, width), *refused),
    }
}

/// Draw the history tab in pane `id`, in `rect`; how far it may scroll
/// (the first block that still fills it) goes into the scene.
#[allow(clippy::too_many_arguments)] // a pane: where, what, and how it looks
pub fn draw(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, id: PaneId, rect: Rect, focused: bool) {
    let Some(view) = w.history.get(&id) else { return };
    let ui = &look.theme.ui;
    let z = Sizes::of(look);
    let border = if focused { super::scene::over(ui.focus, ui.pane) } else { ui.border };
    s.boxed(rect, ui.pane, border, 1.0, look.theme.pane.radius);
    let inner = centred(rect.inset(PAD, PAD, 0.0, PAD));

    // The heading: the session, then its machine.
    let name = w.place_name(&view.place).unwrap_or(&view.session_name).to_string();
    let title = fonts.fit(Face::UiSemibold, z.base * 20.0 / 13.0, &format!("History of {name}"), inner.w);
    text(s, fonts, Face::UiSemibold, z.base * 20.0 / 13.0, inner.x, inner.y, 30.0, ui.text, title);
    let here =
        if &view.machine == w.machines.local_id() { "this machine".to_string() } else { view.machine_name.clone() };
    let sub = fonts.fit(Face::Ui, z.small, &format!("{here} · newest first"), inner.w);
    text(s, fonts, Face::Ui, z.small, inner.x, inner.y + 30.0, z.small_h, ui.label, sub);
    let top = inner.y + 30.0 + z.small_h + 8.0;

    let list = Rect::new(rect.x + 1.0, top + 1.0, rect.w - 2.0, (rect.bottom() - top - 2.0).max(0.0));
    s.hit_area(list, Target::History(id, Hit::List), "");
    let lines = w.history_lines(id);
    let colours = w.history_colours(view, &lines);
    let x = inner.x + CARD_PAD;
    let all = slots(view, &lines);
    let words_x = text_x(fonts, &z, x);
    let indent = words_x - x;
    // The furthest it scrolls: the first block from which the rest fit.
    let mut most = all.len().saturating_sub(1);
    let mut rest = 0.0;
    for (i, slot) in all.iter().enumerate().rev() {
        rest += block(fonts, &z, slot, &lines, inner.w - 2.0 * CARD_PAD, indent).height(&z);
        if rest > list.h - 8.0 {
            break;
        }
        most = i;
    }
    s.history_most.push((id, most));
    let first = view.scroll.min(most);
    s.items.push(Item::Clip(Some(list)));
    let (mut y, under) = (list.y + 4.0, s.items.len());
    let is_entry = |i: Option<usize>| matches!(i.and_then(|i| all.get(i)), Some(Slot::Row(Row::Entry(_))));
    for (i, slot) in all.iter().enumerate().skip(first) {
        if y > list.bottom() {
            break;
        }
        let b = block(fonts, &z, slot, &lines, inner.w - 2.0 * CARD_PAD, indent);
        let h = b.height(&z);
        match &b {
            Block::Day(day) => {
                s.items.push(Item::Text {
                    x: inner.x + 4.0,
                    baseline: baseline(fonts, Face::UiSemibold, z.label, y + 12.0, 16.0),
                    face: Face::UiSemibold,
                    size: z.label,
                    spacing: 0.8,
                    colour: ui.label,
                    text: day.clone().into(),
                });
            }
            Block::Entry { line, words } => {
                let joins = Joins { before: is_entry(i.checked_sub(1)), after: is_entry(Some(i + 1)) };
                let card = Rect::new(inner.x, y, inner.w, h);
                entry_card(s, look, under, card, joins);
                let at = EntryAt { id, list, x, words_x, top: y + 8.0, right: inner.right() - CARD_PAD };
                entry(s, look, fonts, (&lines[*line], words, &colours), &at);
            }
            Block::Dropped(note) => {
                s.rect(Rect::new(words_x, y + 6.0, (inner.right() - words_x).max(0.0), 1.0), ui.divider, 0.0);
                for (i, part) in note.iter().enumerate() {
                    text(
                        s,
                        fonts,
                        Face::Ui,
                        z.small,
                        words_x,
                        y + 14.0 + i as f32 * z.small_h,
                        z.small_h,
                        ui.label,
                        part.clone(),
                    );
                }
            }
            Block::Earlier => {
                let label = if view.loading() { "Reading…" } else { "Show earlier" };
                let bw = fonts.measure(Face::UiMedium, z.small, "Show earlier") + 24.0;
                let r = Rect::new(words_x, y + 9.0, bw, 30.0);
                let target = Target::History(id, Hit::Earlier);
                let hovered = look.hover.as_ref() == Some(&target);
                let fill = if hovered && !view.loading() { ui.selected } else { Rgba::default() };
                s.boxed(r, fill, ui.dialog_border, 1.0, 7.0);
                let tw = fonts.measure(Face::UiMedium, z.small, label);
                let colour = if view.loading() { ui.label } else { ui.secondary };
                text(s, fonts, Face::UiMedium, z.small, r.x + (r.w - tw) / 2.0, r.y, r.h, colour, label.into());
                if !view.loading()
                    && let Some(r) = clip(r, list).filter(|c| c.h >= r.h)
                {
                    s.hit_area(r, target, "Show earlier");
                }
            }
            Block::Said(said, refused) => {
                let colour = if *refused { ui.needs_you_text } else { ui.muted };
                for (i, part) in said.iter().enumerate() {
                    text(s, fonts, Face::Ui, z.base, x, y + 8.0 + i as f32 * z.line_h, z.line_h, colour, part.clone());
                }
            }
        }
        y += h;
    }
    s.items.push(Item::Clip(None));
}

/// Where an entry's row is drawn: its tab's pane, the list it is clipped
/// to, where its time, its words and its row start, and its right edge.
struct EntryAt {
    id: PaneId,
    list: Rect,
    x: f32,
    words_x: f32,
    top: f32,
    right: f32,
}

/// One entry: its time, its people's avatars, its words and its kind's tag.
fn entry(s: &mut Scene, look: &Look, fonts: &mut Fonts, of: EntryOf, at: &EntryAt) {
    let (l, words, colours) = of;
    let (ui, z) = (&look.theme.ui, Sizes::of(look));
    text(s, fonts, Face::Mono, z.mono, at.x, at.top, z.line_h, ui.label, l.time.clone());
    // The avatars, the one who did it first on top.
    let ax = at.x + fonts.measure(Face::Mono, z.mono, "00:00") + 12.0;
    let ay = at.top + (z.line_h - AVATAR) / 2.0;
    for (i, p) in l.people.iter().enumerate().rev() {
        let colour = history_colour(p, colours);
        avatar(s, look, fonts, &p.initials, colour, Rect::new(ax + i as f32 * STEP, ay, AVATAR, AVATAR));
    }
    for (i, part) in words.iter().enumerate() {
        let y = at.top + i as f32 * z.line_h;
        text(s, fonts, Face::Ui, z.base, at.words_x, y, z.line_h, ui.secondary, part.clone());
    }
    let tag = Rect::new(at.right, at.top + (z.line_h - KIND) / 2.0, 0.0, KIND);
    let tag_left = kind_tag(s, look, fonts, kind(&l.entry.what), tag);
    if let Some(r) = &l.resume {
        let hit = Hit::Resume { number: l.entry.number, dimmed: !r.can_run() };
        resume::button(s, look, fonts, (r, hit), Rect::new(tag_left - 8.0, tag.y, 0.0, KIND), (at.id, at.list));
    }
    // Each avatar opens its person's card; the one on top wins where they
    // overlap, so they go in drawing order.
    for (i, p) in l.people.iter().enumerate().rev() {
        let r = Rect::new(ax + i as f32 * STEP, ay, AVATAR, AVATAR);
        if let (Some(r), Some(key)) = (clip(r, at.list), p.key) {
            let of = Place::History { pane: at.id, entry: l.entry.number, key };
            s.hit_area(r, Target::Person(of), p.name.clone());
        }
    }
}

/// An entry's line, its words as wrapped, and the people's colours.
type EntryOf<'a> = (&'a Line, &'a [String], &'a BTreeMap<Fingerprint, usize>);

/// An entry's kind on an outlined tag ending at `at`'s left, from its top:
/// where the tag starts.
fn kind_tag(s: &mut Scene, look: &Look, fonts: &mut Fonts, words: &str, at: Rect) -> f32 {
    let ui = &look.theme.ui;
    let size = look.ui_size * 11.5 / 13.0;
    let w = fonts.measure(Face::Ui, size, words) + 16.0;
    let r = Rect::new(at.x - w, at.y, w, KIND);
    s.boxed(r, Rgba::default(), super::scene::over(ui.text.with_alpha(0.14), ui.pane), 1.0, KIND / 2.0);
    text(s, fonts, Face::Ui, size, r.x + 8.0, r.y, r.h, ui.label, words.to_string());
    r.x
}

/// Whether an entry's row has an entry's row before it and after it.
struct Joins {
    before: bool,
    after: bool,
}

/// A day's soft card behind an entry's row at `row`, under everything the
/// list drew from item `under` on; it runs on into the rows it `joins`,
/// so a day's rows read as one card.
fn entry_card(s: &mut Scene, look: &Look, under: usize, row: Rect, joins: Joins) {
    let ui = &look.theme.ui;
    let up = if joins.before { CARD_RADIUS } else { 0.0 };
    let down = if joins.after { CARD_RADIUS } else { 0.0 };
    let rect = Rect::new(row.x, row.y - up, row.w, row.h + up + down);
    let fill = super::scene::over(ui.text.with_alpha(0.035), ui.pane);
    s.items.insert(under, Item::Rect { rect, fill, border: Rgba::default(), border_width: 0.0, radius: CARD_RADIUS });
}

/// `r` narrowed to the column's widest, centred in it.
fn centred(r: Rect) -> Rect {
    let w = r.w.min(COLUMN);
    Rect::new((r.x + (r.w - w) / 2.0).round(), r.y, w, r.h)
}

/// A person's avatar: their colour, their initials, ringed in the card's
/// colour so overlapping ones stay apart.
fn avatar(s: &mut Scene, look: &Look, fonts: &mut Fonts, initials: &str, colour: usize, place: Rect) {
    let theme = look.theme;
    let m = theme.members[colour.min(theme.members.len() - 1)];
    s.boxed(place, m.colour, theme.ui.pane, 1.5, place.w / 2.0);
    let size = look.ui_size * if initials.chars().count() > 1 { 7.5 } else { 9.5 } / 13.0;
    let lw = fonts.measure(Face::UiSemibold, size, initials);
    text(
        s,
        fonts,
        Face::UiSemibold,
        size,
        (place.x + (place.w - lw) / 2.0).round(),
        place.y,
        place.h,
        theme.initials(colour),
        initials.to_string(),
    );
}

/// A history tab's icon in the strip: a clock face, in strokes, `size`
/// across, centred on `(cx, cy)`.
pub(super) fn clock_icon(s: &mut Scene, cx: f32, cy: f32, size: f32, colour: Rgba) {
    let stroke = super::files::STROKE;
    let r = size / 2.0 - stroke / 2.0;
    s.boxed(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), Rgba::default(), colour, stroke, r);
    s.line((cx, cy), (cx, cy - r * 0.6), stroke, colour);
    s.line((cx, cy), (cx + r * 0.45, cy + r * 0.3), stroke, colour);
}
