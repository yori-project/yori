//! One worktree's card in the worktrees tab's list, in the changes view's card
//! look: its name, branch, marks and size on disk; what removing it would lose
//! ("merged" when nothing); when it was made and last committed to, and the
//! terminals working there; and Clean up. Selected, it is filled as a selected
//! row, and bordered as the focused pane while its tab has the focus; while its
//! files show beside the list, an accent bar is at its left.

use super::super::canvas::Type;
use super::super::changes::sizes::Sizes;
use super::super::changes::{branch_icon, checkbox};
use super::super::machines::{BUTTON, button};
use super::super::scene::over;
use super::super::text::Face;
use super::Tab;
use crate::language::messages::worktrees;
use crate::language::{Message, Said, Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::theme::Rgba;
use crate::model::workspace::Workspace;
use crate::model::worktrees::Hit;
use crate::model::worktrees::batch::Action;
use crate::model::worktrees::rows::{Line, Mark, size_words};
use crate::model::worktrees::view::View;
use std::path::PathBuf;
use std::time::Instant;

/// From a card's edge to its words.
const PAD: f32 = 14.0;
const CHECK: f32 = 25.0;
const NAME: (f32, f32) = (5.0, 26.0);
const LOSE: (f32, f32) = (34.0, BUTTON);
/// Between the counts of what would be lost.
const COUNT_GAP: f32 = 5.0;
/// Between two things said one after the other, a dot in its middle.
const DOT_GAP: f32 = 12.0;
/// A tag's height (a branch, a mark, a terminal), and its padding.
const TAG: f32 = 22.0;
const TAG_PAD: f32 = 8.0;
/// How much lighter a hovered and a selected card is than one at rest.
const HOVER_LIFT: f32 = 0.02;
const SELECTED_LIFT: f32 = 0.05;

/// The card of `line` in `card`.
pub(super) fn draw(tab: &mut Tab, of: (&Workspace, &View), line: &Line, card: Rect) {
    let (w, view) = of;
    let ready = w.worktrees.listings.get(&view.machine).is_some_and(|l| l.is_ready(&line.path));
    let checked = view.batch.checked.contains_key(&line.path);
    let ui = tab.c.ui();
    let hit = Hit::Row(line.path.clone());
    let selected = view.selected.as_deref() == Some(line.path.as_path());
    let hovered = [Hit::Row, Hit::Branch, Hit::Made, Hit::LastCommit, Hit::CleanUp]
        .iter()
        .any(|hit| tab.hovered(&hit(line.path.clone())));
    let lift = if selected {
        SELECTED_LIFT
    } else if hovered {
        HOVER_LIFT
    } else {
        0.0
    };
    if checked {
        tab.c.s.rect(card, over(ui.accent.with_alpha(0.07 + lift), ui.pane), super::CARD_RADIUS);
    } else {
        tab.soft_card(card, lift);
    }
    // The one whose files show beside the list.
    if view.detail.as_ref().is_some_and(|d| d.path() == line.path) {
        tab.c.s.rect(Rect::new(card.x, card.y + 14.0, 3.0, card.h - 28.0), ui.accent, 1.5);
    }
    let target = tab.target(hit);
    tab.c.s.hit_area(card, target, tab.c.look.show(worktrees::worktree(Theirs::name(&line.name))));
    let hit = Hit::Batch(Action::Toggle(line.path.clone()));
    let select = tab.c.look.show(worktrees::select(Theirs::name(&line.name)));
    checkbox(tab.c.s, tab.c.look, card.x + PAD, card.y + card.h / 2.0, checked, tab.hovered(&hit));
    let target = tab.target(hit);
    tab.c.s.hit_area(Rect::new(card.x, card.y, PAD + CHECK, card.h), target, select);
    let body = Rect::new(card.x + CHECK, card.y, card.w - CHECK, card.h);
    name_line(tab, line, body, ready);
    let clean = tab.target(Hit::CleanUp(line.path.clone()));
    let name = tab.c.look.show(worktrees::clean_up_of(Theirs::name(&line.name)));
    let words = tab.c.look.show(worktrees::clean_up());
    let y = card.y + LOSE.0;
    let button = button(tab.c.s, tab.c.look, tab.c.fonts, card.right() - PAD, y, words, clean, name, false);
    let x = body.x + PAD;
    activity(tab, of, line, Rect::new(x, y, button.x - 8.0 - x, LOSE.1));
}

/// The first line: the worktree's name, its branch on a tag, its marks
/// and how many changes aren't committed; at the right its size on disk,
/// or that it is being measured, or isn't known.
fn name_line(tab: &mut Tab, line: &Line, card: Rect, ready: bool) {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let at = (card.y + NAME.0, NAME.1);
    let size = tab.c.look.show(size_words(line.size));
    let colour = if line.size.bytes().is_some() { ui.secondary } else { ui.label };
    let set = Type { face: Face::Mono, size: z.mono_small, colour };
    let right = card.right() - PAD - tab.c.measure(set, size.text());
    tab.c.text(Rect::new(right, at.0, 0.0, at.1), set, size);
    let right = right - 10.0;
    let name = tab.c.look.show(Theirs::name(&line.name));
    let x = tab.c.fitted_shown(
        Rect::new(card.x + PAD, at.0, (right - card.x - PAD) * 0.4, at.1),
        Type { face: Face::UiSemibold, size: z.base, colour: ui.text },
        name,
    );
    let tags = tags(tab, line, ready);
    let tags_w: f32 = tags.iter().map(|t| tag_width(tab, t.0.text()) + 6.0).sum();
    let mut x = branch(tab, line, Rect::new(x + 10.0, at.0 + (at.1 - TAG) / 2.0, right - x - 10.0 - tags_w, TAG));
    for (words, colour) in tags {
        // One that would run under the size isn't drawn.
        if x + 6.0 + tag_width(tab, words.text()) > right {
            break;
        }
        x = tag(tab, (x + 6.0, at.0 + (at.1 - TAG) / 2.0), words, colour);
    }
}

/// The branch on a soft tag, its icon before it, in at most `room`:
/// where it ends.
fn branch(tab: &mut Tab, line: &Line, room: Rect) -> f32 {
    if room.w < 48.0 {
        return room.x - 6.0;
    }
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let set = Type { face: Face::Ui, size: z.small, colour: ui.secondary };
    let inner = (room.w - 2.0 * TAG_PAD - 16.0).max(0.0);
    let head = tab.c.look.show(line.head.clone());
    let words = tab.c.fonts.fit_shown(set.face, set.size, head.clone(), inner);
    let width = tab.c.measure(set, words.text()) + 2.0 * TAG_PAD + 16.0;
    let r = Rect::new(room.x, room.y, width, TAG);
    if words.is_cut() {
        let target = tab.target(Hit::Branch(line.path.clone()));
        tab.c.s.hit_area(r, target, head);
    }
    tab.c.s.rect(r, over(ui.text.with_alpha(0.09), ui.pane), TAG / 2.0);
    branch_icon(tab.c.s, r.x + TAG_PAD + 5.0, r.y + TAG / 2.0, 10.0, ui.label);
    tab.c.text(Rect::new(r.x + TAG_PAD + 16.0, r.y, 0.0, TAG), set, words);
    r.right()
}

/// The marks' tags, then how many changes aren't committed, each with
/// its colour.
fn tags(tab: &Tab, line: &Line, ready: bool) -> Vec<(Shown, Rgba)> {
    let ui = tab.c.ui();
    let mut tags: Vec<(Shown, Rgba)> = line
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::NothingToLose if ready => Some((worktrees::ready(), ui.running)),
            Mark::NothingToLose => None,
            Mark::FolderGone => Some((mark.words(), ui.needs_you_text)),
            Mark::Locked => Some((mark.words(), ui.muted)),
        })
        .map(|(words, colour)| (tab.c.look.show(words), colour))
        .collect();
    if !line.terminals.is_empty() && line.is_merged() {
        tags.push((tab.c.look.show(worktrees::in_use()), ui.label));
    }
    if let Some(n) = line.uncommitted.filter(|n| *n > 0) {
        tags.push((tab.c.look.show(worktrees::uncommitted(n.into())), ui.bar_working));
    }
    tags
}

fn tag_width(tab: &mut Tab, words: &str) -> f32 {
    let z = Sizes::of(tab.c.look);
    tab.c.fonts.measure(Face::UiSemibold, z.label, words) + 2.0 * TAG_PAD
}

/// A tag tinted with `colour`, its words in it: where it ends.
fn tag(tab: &mut Tab, at: (f32, f32), words: Shown, colour: Rgba) -> f32 {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let r = Rect::new(at.0, at.1, tag_width(tab, words.text()), TAG);
    tab.c.s.rect(r, over(colour.with_alpha(0.14), ui.pane), TAG / 2.0);
    tab.c.text(Rect::new(r.x + TAG_PAD, r.y, 0.0, r.h), Type { face: Face::UiSemibold, size: z.label, colour }, words);
    r.right()
}

/// The second line's words, each with its face and colour: what removing
/// the worktree would lose besides what isn't committed (its tag): "1
/// ahead · 3 files +5 −2"; "merged" when nothing, or why git couldn't
/// read it.
fn lose_words(tab: &Tab, line: &Line) -> Vec<(Shown, Face, Rgba)> {
    let look = tab.c.look;
    let ui = tab.c.ui();
    if let Some(why) = &line.unreadable {
        return vec![(look.show(worktrees::unreadable(why.clone())), Face::Ui, ui.needs_you_text)];
    }
    if line.is_merged() {
        return vec![(look.show(worktrees::merged()), Face::Ui, ui.muted)];
    }
    let mut parts = Vec::new();
    match &line.against {
        Some(a) => {
            parts.push((look.show(a.ahead()), Face::Ui, ui.muted));
            parts.push((look.show(a.files()), Face::Ui, ui.muted));
            parts.push((
                look.show(Theirs::number(format!("+{}", a.counts.insertions))),
                Face::Mono,
                ui.diff_count_added,
            ));
            parts.push((
                look.show(Theirs::number(format!("−{}", a.counts.deletions))),
                Face::Mono,
                ui.diff_count_removed,
            ));
        }
        None => parts.push((look.show(worktrees::nothing_to_compare()), Face::Ui, ui.label)),
    }
    parts
}

/// The least room a further part of that line is drawn in: with less, what
/// parts it from the one before would stand there alone.
const LEAST: f32 = 24.0;

/// Draw [`lose_words`] in `card`, as many as fit: where they end.
fn lose_line(tab: &mut Tab, line: &Line, card: Rect) -> f32 {
    let z = Sizes::of(tab.c.look);
    let room = card.right();
    let mut x = card.x;
    for (i, (words, face, colour)) in lose_words(tab, line).into_iter().enumerate() {
        if i > 0 && room - x < LEAST {
            break;
        }
        let size = if face == Face::Mono { z.mono_small } else { z.small };
        x = match i {
            0 => x,
            1 => dot_after(tab, x, card),
            _ => x + COUNT_GAP,
        };
        x = tab.c.fitted_shown(Rect::new(x, card.y, room - x, card.h), Type { face, size, colour }, words);
    }
    x
}

/// The dot between what ends at `x` in `row` and what follows it: where
/// that starts.
fn dot_after(tab: &mut Tab, x: f32, row: Rect) -> f32 {
    let colour = tab.c.ui().label;
    tab.c.s.dot(x + DOT_GAP / 2.0, row.y + row.h / 2.0, 2.0, colour);
    x + DOT_GAP
}

/// An age in the sentence that says what happened then.
type SayAge = fn(Said) -> Message;
/// What the pointer is over on that sentence, on the card of a worktree.
type HoverAge = fn(PathBuf) -> Hit;

/// Give active terminals priority over ages when the file preview is open.
fn activity(tab: &mut Tab, of: (&Workspace, &View), line: &Line, row: Rect) {
    let (w, view) = of;
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let places: Vec<Shown> =
        line.terminals.iter().map(|id| tab.c.look.show(w.terminal_place(&view.machine, id))).collect();
    let terminals_x = terminals(tab, &places, row);
    let start = lose_line(tab, line, Rect::new(row.x, row.y, terminals_x - row.x, row.h)) + 16.0;
    let small = Type { face: Face::Ui, size: z.small, colour: ui.label };
    // Said only for the cards in view: an age changes with the time.
    let now = Instant::now();
    let seen = |at: u64| w.worktrees.listings.get(&view.machine).and_then(|l| l.age(at, now));
    let ages: [(SayAge, HoverAge, Option<u64>); 2] =
        [(worktrees::made, Hit::Made, line.made), (worktrees::last_commit, Hit::LastCommit, line.last_commit)];
    let mut x = start;
    for (said, hit, at) in ages {
        let Some(age) = at.and_then(seen) else { continue };
        if terminals_x - x < 48.0 {
            break;
        }
        if x > start {
            x = dot_after(tab, x, row);
        }
        let from = x;
        let words = tab.c.look.show(said(age.short));
        let words = tab.c.fonts.fit_shown(small.face, small.size, words, terminals_x - x - 8.0);
        x = tab.c.text(Rect::new(x, row.y, 0.0, row.h), small, words);
        let target = tab.target(hit(line.path.clone()));
        let exact = tab.c.look.show(said(Theirs::number(age.exact).into())).capitalised();
        tab.c.s.hit_area(Rect::new(from, row.y + (row.h - TAG) / 2.0, x - from, TAG), target, exact);
    }
}

/// The terminals working there as outlined tags with a running dot, from
/// `row`'s right, as many as fit in its right half: where they start.
fn terminals(tab: &mut Tab, places: &[Shown], row: Rect) -> f32 {
    let ui = tab.c.ui();
    let z = Sizes::of(tab.c.look);
    let set = Type { face: Face::Ui, size: z.label, colour: ui.secondary };
    let least = row.x + row.w / 2.0;
    let mut right = row.right();
    for place in places.iter().rev() {
        let room = right - least - 2.0 * TAG_PAD - 10.0;
        if room < 24.0 {
            break;
        }
        let place = tab.c.fonts.fit_shown(set.face, set.size, place.clone(), room);
        let width = tab.c.measure(set, place.text()) + 2.0 * TAG_PAD + 10.0;
        let r = Rect::new(right - width, row.y + (row.h - TAG) / 2.0, width, TAG);
        tab.c.s.boxed(r, Rgba::default(), over(ui.text.with_alpha(0.14), ui.pane), 1.0, TAG / 2.0);
        tab.c.s.dot(r.x + TAG_PAD + 3.0, r.y + TAG / 2.0, 6.0, ui.running);
        tab.c.text(Rect::new(r.x + TAG_PAD + 10.0, r.y, 0.0, r.h), set, place);
        right = r.x - 6.0;
    }
    right
}
