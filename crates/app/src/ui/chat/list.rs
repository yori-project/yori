//! The chat's list: each day's heading, the lines between
//! messages, messages grouped by sender (the person's own on the right,
//! "you"), then the cards that wait for the person (an offer, waiting
//! devices, a stuck chat's drop). Scrolled up from its newest entry by the
//! panel's `scroll`; with less than fills it, it starts at the top. Only
//! the blocks in view are drawn.

use super::super::canvas::{Canvas, Type};
use super::super::scene::{Target, clip};
use super::super::text::Face;
use super::panel::{Place, avatar};
use super::runs::{self, Align, Laid, Set};
use super::{Sizes, cards};
use crate::language::messages::{chat as says, words};
use crate::language::{Said, Shown, Theirs};
use crate::model::chat::ChatKey;
use crate::model::chat::panel::Hit;
use crate::model::chat::people::Person;
use crate::model::chat::rows::{Group, Row};
use crate::model::chat::words::{Mark, Run, Style};
use crate::model::layout::Rect;
use crate::model::person_card::Place as CardOf;
use crate::model::theme::Rgba;

#[cfg(test)]
mod tests;

/// A bubble's widest, beside the panes and expanded.
const BUBBLE: f32 = 250.0;
const BUBBLE_EXPANDED: f32 = 520.0;

/// One block of the list, laid out.
enum Block {
    Day(Shown),
    Line(Laid, Mark),
    Group(Group, Vec<(Laid, f32)>),
    Card(cards::Card),
}

/// Draw the list of `at` in `rect`; how far it may scroll goes in the scene.
pub(super) fn draw(c: &mut Canvas, at: &Place, people: &[Person], rect: Rect, expanded: bool) {
    let z = Sizes::of(c.look);
    c.s.unnamed_area(rect, Target::Chat(Hit::List));
    let (pad_x, pad_top, pad_bottom, gap) = (z.px(14.0), z.px(4.0), z.px(8.0), z.px(14.0));
    let width = (rect.w - 2.0 * pad_x).max(0.0);
    let blocks = blocks(c, at, people, width, expanded);
    let heights: Vec<f32> = blocks.iter().map(|b| height(b, z)).collect();
    let total = heights.iter().sum::<f32>() + gap * heights.len().saturating_sub(1) as f32;
    let room = (rect.h - pad_top - pad_bottom).max(0.0);
    let most = (total - room).max(0.0);
    c.s.chat_most = Some((most, room));
    let scroll = at.panel.scroll.min(most);
    let mut y = if total <= room { rect.y + pad_top } else { rect.bottom() - pad_bottom - total + scroll };
    c.s.items.push(super::super::scene::Item::Clip(Some(rect)));
    for (block, h) in blocks.iter().zip(&heights) {
        if y + h >= rect.y && y <= rect.bottom() {
            draw_block(c, (at.key, rect), block, Rect::new(rect.x + pad_x, y, width, *h), z);
        }
        y += h + gap;
    }
    c.s.items.push(super::super::scene::Item::Clip(None));
}

/// The list's blocks: the model's rows, then the cards.
fn blocks(c: &mut Canvas, at: &Place, people: &[Person], width: f32, expanded: bool) -> Vec<Block> {
    let z = Sizes::of(c.look);
    let set = line_set(c, z);
    let bubble_w = z.px(if expanded { BUBBLE_EXPANDED } else { BUBBLE }).min(width - z.px(36.0));
    let mut out: Vec<Block> =
        at.w.chat_rows(at.key, people, super::panel::now_ms())
            .into_iter()
            .map(|row| match row {
                Row::Day(day) => Block::Day(c.look.show(day).to_uppercase()),
                Row::Line { words, mark } => {
                    Block::Line(runs::lay(c, &runs::runs(c.look, &words), &set, width - z.px(20.0)), mark)
                }
                Row::Group(group) => {
                    let laid = group.bubbles.iter().map(|b| bubble(c, &b.runs, bubble_w, z)).collect();
                    Block::Group(group, laid)
                }
            })
            .collect();
    out.extend(cards::cards(c, at, width).into_iter().map(Block::Card));
    out
}

/// How a line between messages is set.
fn line_set(c: &Canvas, z: Sizes) -> Set {
    let ui = c.ui();
    let plain = Type { face: Face::Ui, size: z.px(12.0), colour: ui.label };
    Set { plain, strong: plain, link: plain, mono: Type { face: Face::Mono, size: z.px(11.0), colour: ui.label } }
}

/// A bubble's words laid out, and its width with its padding.
fn bubble(c: &mut Canvas, words: &[Run], most: f32, z: Sizes) -> (Laid, f32) {
    let set = Type { face: Face::Ui, size: z.px(13.5), colour: c.ui().text };
    // A link in the focus ring's colour, opaque: the accent where it reads.
    let link = Type { colour: Rgba { a: 255, ..c.ui().focus }, ..set };
    let runs: Vec<runs::Run> =
        words.iter().map(|r| runs::Run { words: c.look.show(Theirs::typed(&r.text)), style: r.style }).collect();
    let laid = runs::lay(c, &runs, &Set { link, ..Set::one(set) }, most - z.px(24.0));
    let w = laid.width() + z.px(24.0);
    (laid, w)
}

fn height(block: &Block, z: Sizes) -> f32 {
    match block {
        Block::Day(_) => z.px(21.0),
        Block::Line(laid, _) => laid.count() as f32 * z.px(17.0),
        Block::Group(group, laid) => {
            let notes = group.bubbles.iter().filter(|b| b.note.is_some()).count() as f32 * z.px(18.0);
            let bubbles: f32 = laid.iter().map(|(l, _)| l.count() as f32 * z.px(20.0) + z.px(16.0) + z.px(4.0)).sum();
            z.px(17.0) + bubbles + notes
        }
        Block::Card(card) => card.height(z),
    }
}

/// One block at `r`, in the list of `chat` drawn in `list`.
fn draw_block(c: &mut Canvas, (chat, list): (&ChatKey, Rect), block: &Block, r: Rect, z: Sizes) {
    let ui = c.ui();
    match block {
        Block::Day(day) => {
            let set = Type { face: Face::UiSemibold, size: z.px(11.0), colour: ui.label };
            let row = Rect::new(r.x, r.y + z.px(6.0), r.w, z.px(15.0));
            spaced(c, row, set, day, z.px(0.8));
        }
        Block::Line(laid, mark) => line(c, laid, *mark, r, z),
        Block::Group(group, laid) => {
            // Its avatar opens the sender's card, where it shows in the list.
            let disc = draw_group(c, group, laid, r, z).and_then(|disc| clip(disc, list));
            if let (Some(disc), Some(first)) = (disc, &group.first) {
                let of = CardOf::ChatSender { chat: chat.clone(), first: first.clone() };
                c.s.hit_area(disc, Target::Person(of), c.look.show(group.called()));
            }
        }
        Block::Card(card) => card.draw(c, r, z),
    }
}

/// Upper-case section words, spaced as the canvas's labels.
fn spaced(c: &mut Canvas, row: Rect, set: Type, text: &Shown, spacing: f32) {
    c.s.items.push(super::super::scene::Item::Text {
        x: row.x,
        baseline: super::super::scene::baseline(c.fonts, set.face, set.size, row.y, row.h),
        face: set.face,
        size: set.size,
        spacing,
        colour: set.colour,
        text: text.clone(),
    });
}

/// A centred line, its mark before it.
fn line(c: &mut Canvas, laid: &Laid, mark: Mark, r: Rect, z: Sizes) {
    let ui = c.ui();
    let mark_w = if mark == Mark::None { 0.0 } else { z.px(12.0) };
    let centre = r.x + r.w / 2.0 + mark_w / 2.0;
    if mark != Mark::None {
        let first_w = laid.lines.first().map_or(0.0, |(_, w)| *w);
        let x = centre - first_w / 2.0 - mark_w;
        super::cards::mark(c, mark, Rect::new(x, r.y + (z.px(17.0) - z.px(9.0)) / 2.0, z.px(9.0), z.px(9.0)), ui.label);
    }
    runs::draw(c, laid, (centre, r.y), z.px(17.0), Align::Centre);
}

/// A group: the sender's avatar (not the person's own), the name and time,
/// then each bubble and what's said under it. Where the avatar is, if drawn.
fn draw_group(c: &mut Canvas, group: &Group, laid: &[(Laid, f32)], r: Rect, z: Sizes) -> Option<Rect> {
    let ui = c.ui();
    let side = z.px(26.0);
    let left = if group.mine { r.x } else { r.x + side + z.px(10.0) };
    let disc = (!group.mine).then(|| Rect::new(r.x, r.y + z.px(2.0), side, side));
    if let Some(disc) = disc {
        avatar(c, &group.who.initials, group.who.colour, disc, z.px(10.0));
    }
    header(c, group, Rect::new(left, r.y, r.right() - left, z.px(17.0)), z);
    let mut y = r.y + z.px(17.0);
    let fill = if group.mine { ui.bubble_yours } else { ui.bubble };
    for (b, (words, w)) in group.bubbles.iter().zip(laid) {
        y += z.px(4.0);
        let h = words.count() as f32 * z.px(20.0) + z.px(16.0);
        let x = if group.mine { r.right() - w } else { left };
        c.s.rect(Rect::new(x, y, *w, h), fill, z.px(14.0));
        runs::draw(c, words, (x + z.px(12.0), y + z.px(8.0)), z.px(20.0), Align::Left);
        links(c, words, &b.runs, (x + z.px(12.0), y + z.px(8.0)), z);
        y += h;
        if let Some(note) = &b.note {
            let note = c.look.show(note.clone());
            let colour = if b.warn { ui.needs_you_text } else { ui.label };
            let set = Type { face: Face::Ui, size: z.px(11.5), colour };
            let nw = c.measure(set, note.text()).min(r.w);
            let nx = if group.mine { r.right() - nw } else { left };
            c.fitted_shown(Rect::new(nx, y + z.px(2.0), nw, z.px(16.0)), set, note);
            y += z.px(18.0);
        }
    }
    disc
}

/// A group's header: the name and time, on the right for the person's own.
fn header(c: &mut Canvas, group: &Group, row: Rect, z: Sizes) {
    let ui = c.ui();
    let name = Type { face: Face::UiSemibold, size: z.px(12.5), colour: ui.secondary };
    let meta = Type { face: Face::Ui, size: z.px(11.5), colour: ui.label };
    let time = Theirs::number(&group.time);
    let tail: Said = match &group.terminal {
        Some(terminal) => words::joined(time, says::from(Theirs::name(terminal))).into(),
        None => time.into(),
    };
    let (who, tail) = (c.look.show(group.called()), c.look.show(tail));
    let name_w = c.measure(name, who.text()).min(row.w * 0.6);
    let tail_w = c.measure(meta, tail.text()).min((row.w - name_w - z.px(8.0)).max(0.0));
    let x = if group.mine { row.right() - name_w - z.px(8.0) - tail_w } else { row.x };
    c.fitted_shown(Rect::new(x, row.y, name_w, row.h), name, who);
    c.fitted_shown(Rect::new(x + name_w + z.px(8.0), row.y, tail_w, row.h), meta, tail);
}

/// Each piece of a bubble's links underlined, and clickable as the link
/// it is of (`Target::ChatLink`), laid out from `origin`.
fn links(c: &mut Canvas, laid: &Laid, runs: &[Run], (x, y): (f32, f32), z: Sizes) {
    for (i, (pieces, _)) in laid.lines.iter().enumerate() {
        let top = y + i as f32 * z.px(20.0);
        for (at, ty, text, n) in pieces {
            let Some(run) = runs.get(*n).filter(|r| r.style == Style::Link) else { continue };
            let w = c.measure(*ty, text.text().trim_end());
            let under = top + z.px(17.0);
            c.s.line((x + at, under), (x + at + w, under), z.px(1.0), ty.colour);
            let target = Target::ChatLink(run.text.clone());
            c.s.hit_area(
                Rect::new(x + at, top, w, z.px(20.0)),
                target,
                c.look.show(says::open_link(Theirs::address(&run.text))),
            );
        }
    }
}
