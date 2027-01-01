//! The written order first, then the remaining choices from the reader.
use super::controls::{self, Button, Line, Switch};
use super::{Canvas, Menu, Node, Press, Property, Rect, Workspace, form, words};
use crate::language::Theirs;
use crate::model::blocks::{Holds, LayoutPiece as Piece, pieces};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Change {
    Include(Piece),
    Remove(usize),
    Earlier(usize),
    Later(usize),
    Move(usize, usize),
    Clear,
    Defaults,
}

struct PieceRow {
    piece: Piece,
    position: Position,
}

struct Position {
    index: usize,
    count: usize,
}

struct List {
    order: Vec<Piece>,
    available: Vec<Piece>,
}

impl List {
    fn remaining(&self) -> impl Iterator<Item = Piece> {
        self.available.iter().copied().filter(|p| *p == Piece::Spacer || !self.order.contains(p))
    }
}

fn list(node: &Node) -> Option<List> {
    if matches!(node.holds, Holds::Column(_)) {
        return Some(List { order: node.draws.head.clone(), available: pieces::HEAD.to_vec() });
    }
    let available = pieces::available(node.block()?)?;
    let defaults = available.iter().copied().filter(|p| !pieces::HEAD.contains(p)).collect::<Vec<_>>();
    let order = node.draws.pieces.as_deref().unwrap_or(&defaults).to_vec();
    Some(List { order, available })
}

pub(super) fn apply(node: &Node, change: Change) -> Option<Property> {
    let List { mut order, .. } = list(node)?;
    match change {
        Change::Include(piece) => order.push(piece),
        Change::Remove(i) => {
            order.remove(i);
        }
        Change::Earlier(i) => order.swap(i, i - 1),
        Change::Later(i) => order.swap(i, i + 1),
        Change::Move(from, to) => {
            let piece = order.remove(from);
            order.insert(to, piece);
        }
        Change::Clear => order.clear(),
        Change::Defaults => return Some(Property::DefaultPieces),
    }
    Some(Property::Pieces(order))
}

pub(super) fn supported(node: &Node) -> bool {
    matches!(node.holds, Holds::Column(_)) || node.block().and_then(pieces::available).is_some()
}

pub(super) fn available(node: &Node) -> Vec<Piece> {
    let Some(list) = list(node) else { return vec![] };
    list.remaining().collect()
}

pub(super) fn name(piece: Piece) -> Theirs {
    let name = serde_json::to_string(&piece).expect("piece names are strings");
    Theirs::code(name.trim_matches('"'))
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, mut area: Rect, node: &Node) -> f32 {
    let Some(list) = list(node) else { return area.y };
    let sample = Rect { y: area.y + 6., h: 48., ..area };
    strip(c, w, node, sample, &list.order);
    let mut line = Line::new(Rect { y: sample.bottom() + 10., ..area });
    let press = |change| Press::Piece(node.id.clone(), change);
    let mut remaining = list.remaining();
    if let Some(piece) = remaining.next() {
        if remaining.next().is_none() {
            line.button(c, w, words::add(name(piece)), press(Change::Include(piece)));
        } else {
            line.button(c, w, words::add_piece(), Press::Menu(Menu::Pieces));
        }
    }
    line.button(c, w, words::clear(), press(Change::Clear));
    line.button(c, w, words::defaults(), press(Change::Defaults));
    area.y = line.bottom();
    ordered_rows(c, w, area, node, &list.order)
}

fn strip(c: &mut Canvas, w: &Workspace, node: &Node, r: Rect, order: &[Piece]) {
    let ui = c.ui();
    c.s.boxed(r, ui.field, ui.border, 1., 10.);
    let inner = r.inset(8., 8., 8., 8.);
    let slots = if order.iter().any(is_list_piece) {
        let h = inner.h / order.len() as f32;
        (0..order.len()).map(|i| Rect::new(inner.x, inner.y + i as f32 * h, inner.w, h)).collect()
    } else {
        bar_slots(c, inner, order)
    };
    for (index, (slot, &piece)) in slots.into_iter().zip(order).enumerate() {
        let hit = super::target(w, Press::Reorder(node.id.clone(), index));
        let highlight = c.look.hover.as_ref() == Some(&hit) || w.layouts.copies.editor.reorder_to == Some(index);
        sample_piece(c, slot, piece, highlight);
        c.s.hit_area(slot, hit, c.look.show(name(piece)));
    }
}

fn sample_font(c: &Canvas, ink: crate::model::theme::Rgba) -> crate::ui::canvas::Type {
    let mut font = controls::style(c, ink);
    font.size = (font.size * 0.82).clamp(11., 15.);
    font
}

fn bar_slots(c: &mut Canvas, inner: Rect, order: &[Piece]) -> Vec<Rect> {
    let font = sample_font(c, c.ui().text);
    let mut slots = Vec::new();
    let mut x = inner.x;
    for &piece in order {
        let label = c.look.show(name(piece));
        let width = if piece == Piece::Spacer { 24. } else { (c.measure(font, label.text()).ceil() + 16.).max(48.) };
        if x + width > inner.right() {
            break;
        }
        slots.push(Rect { x, w: width, ..inner });
        x += width;
    }
    let end = if slots.len() < order.len() { overflow(c, inner, &mut slots, order.len()) } else { inner.right() };
    let visible = &order[..slots.len()];
    let spacers = visible.iter().filter(|p| **p == Piece::Spacer).count();
    let extra = (end - slots.last().map_or(inner.x, Rect::right)) / spacers.max(1) as f32;
    let mut offset = 0.;
    for (r, piece) in slots.iter_mut().zip(visible) {
        r.x += offset;
        if *piece == Piece::Spacer {
            r.w += extra;
            offset += extra;
        }
    }
    slots
}

fn overflow(c: &mut Canvas, inner: Rect, slots: &mut Vec<Rect>, count: usize) -> f32 {
    let font = sample_font(c, c.ui().text);
    loop {
        let label = c.look.show(Theirs::number(format!("+{}", count - slots.len())));
        let width = (c.measure(font, label.text()).ceil() + 18.).min(inner.w);
        let x = inner.right() - width;
        if slots.last().is_some_and(|last| last.right() > x) {
            slots.pop();
            continue;
        }
        let at = Rect { x, w: width, ..inner }.inset(1., 1., 1., 1.);
        c.s.rect(at, c.ui().dialog_border, 6.);
        controls::centered(c, at, font, label);
        return x;
    }
}

fn is_list_piece(piece: &Piece) -> bool {
    pieces::MACHINES.contains(piece) || pieces::AGENTS.contains(piece)
}

fn sample_piece(c: &mut Canvas, slot: Rect, piece: Piece, highlight: bool) {
    let ui = c.ui();
    let at = slot.inset(1., 1., 1., 1.);
    let colour = if highlight { ui.accent } else { ui.selected };
    if is_list_piece(&piece) {
        let ink = if highlight { ui.focus } else { ui.dialog_border };
        sample_list_row(c, at, piece, ink);
        return;
    }
    if piece == Piece::Spacer {
        c.s.rect(Rect { y: at.y + at.h / 2., h: 1., ..at }, if highlight { ui.focus } else { ui.label }, 1.);
        return;
    }
    c.s.rect(at, colour, 5.);
    let font = sample_font(c, if highlight { ui.text_on_accent } else { ui.text });
    controls::centered(c, at, font, c.look.show(name(piece)));
}

fn sample_list_row(c: &mut Canvas, at: Rect, piece: Piece, ink: crate::model::theme::Rgba) {
    let ui = c.ui();
    c.s.rect(Rect { w: 12., ..at }, ui.focus, 2.);
    let rows = at.inset(0., 0., 0., 16.);
    let width = rows.w
        * match piece {
            Piece::Heading | Piece::Folders => 0.5,
            Piece::NeedsYou | Piece::Pins | Piece::Working => 0.75,
            _ => 1.,
        };
    c.s.rect(Rect { w: width, ..rows }, ink, 2.);
}

/// Spacers can repeat without limit. Measure the full list but draw at most
/// the visible rows and one screen on either side for scrolling.
fn ordered_rows(c: &mut Canvas, w: &Workspace, mut area: Rect, node: &Node, order: &[Piece]) -> f32 {
    let step = form::CONTROL + 4.;
    let end = area.y + order.len() as f32 * step;
    let Some(clip) = c.s.clip_now() else { return end };
    let start = ((clip.y - clip.h - area.y) / step) as usize;
    area.y += start as f32 * step;
    for (i, piece) in order.iter().enumerate().skip(start) {
        if area.y > clip.bottom() + clip.h {
            break;
        }
        let position = Position { index: i, count: order.len() };
        row(c, w, area, node, PieceRow { piece: *piece, position });
        area.y += step;
    }
    end
}

fn row(c: &mut Canvas, w: &Workspace, area: Rect, node: &Node, entry: PieceRow) {
    let PieceRow { piece, position } = entry;
    let name = name(piece);
    let press = |change| Press::Piece(node.id.clone(), change);
    let toggle = Change::Remove(position.index);
    let hit = super::target(w, Press::Reorder(node.id.clone(), position.index));
    let zone = Rect { h: form::CONTROL, ..area };
    c.s.hit_area(zone, hit, c.look.show(name.clone()));
    let editor = &w.layouts.copies.editor;
    if editor.reorder_to == Some(position.index)
        && let Some(from) = editor.reorder_from
    {
        let h = 2.;
        let mut y = if from < position.index { zone.bottom() + 1. } else { zone.y - 3. };
        if let Some(clip) = c.s.clip_now() {
            y = y.min(clip.bottom() - h).max(clip.y);
        }
        c.s.rect(Rect { y, h, ..zone }, c.ui().accent, 1.);
    }
    let mut row = area;
    {
        let Position { index, count } = position;
        let mut up = Button::new(c.look.show(words::up()), press(Change::Earlier(index)));
        let mut down = Button::new(c.look.show(words::down()), press(Change::Later(index)));
        let width = up.width(c) + controls::GAP + down.width(c);
        row.w -= width + 8.;
        let mut line = Line::new(Rect { x: row.right() + 8., w: width, ..area });
        if index > 0 {
            up.tip = c.look.show(words::earlier(name.clone()));
            line.choice(c, w, up);
        }
        if index + 1 < count {
            down.tip = c.look.show(words::later(name.clone()));
            line.choice(c, w, down);
        }
    }
    let grip = Rect { w: 20., h: form::CONTROL, ..row };
    super::canvas::grip(c, grip.x + 7., grip.y + grip.h / 2., c.ui().label);
    controls::switch(c, w, row.inset(0., 0., 0., grip.w), name, Switch { on: true, action: press(toggle) });
}
