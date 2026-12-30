//! The written order first, then the remaining choices from the reader.
use super::controls::{self, Button, Line, Switch};
use super::{Canvas, Node, Press, Property, Rect, Workspace, form, words};
use crate::language::Theirs;
use crate::model::blocks::{Holds, LayoutPiece as Piece, pieces};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Change {
    Include(Piece),
    Remove(usize),
    Earlier(usize),
    Later(usize),
    Clear,
    Defaults,
}

struct PieceRow {
    piece: Piece,
    position: Option<Position>,
}

struct Position {
    index: usize,
    count: usize,
}

struct List {
    order: Vec<Piece>,
    available: Vec<Piece>,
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
        Change::Clear => order.clear(),
        Change::Defaults => return Some(Property::DefaultPieces),
    }
    Some(Property::Pieces(order))
}

pub(super) fn draw(c: &mut Canvas, w: &Workspace, mut area: Rect, node: &Node) -> f32 {
    let Some(List { order, available, .. }) = list(node) else { return area.y };
    let name = match node.block() {
        None => words::head(),
        Some(b) if b.shows_terminals() => words::bar(),
        _ => words::pieces(),
    };
    let mut line = Line::new(area);
    line.label(c, name);
    let press = |change| Press::Piece(node.id.clone(), change);
    line.button(c, w, words::clear(), press(Change::Clear));
    line.button(c, w, words::defaults(), press(Change::Defaults));
    area.y = line.bottom();
    area.y = ordered_rows(c, w, area, node, &order);
    for piece in available.iter().filter(|p| **p == Piece::Spacer || !order.contains(p)) {
        row(c, w, area, node, PieceRow { piece: *piece, position: None });
        area.y += form::CONTROL + 4.;
    }
    area.y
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
        row(c, w, area, node, PieceRow { piece: *piece, position: Some(position) });
        area.y += step;
    }
    end
}

fn row(c: &mut Canvas, w: &Workspace, area: Rect, node: &Node, entry: PieceRow) {
    let PieceRow { piece, position } = entry;
    let name = serde_json::to_string(&piece).expect("piece names are strings");
    let name = Theirs::code(name.trim_matches('"'));
    let press = |change| Press::Piece(node.id.clone(), change);
    let toggle = position.as_ref().map_or(Change::Include(piece), |p| Change::Remove(p.index));
    let mut row = area;
    if let Some(Position { index, count }) = position {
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
    controls::switch(c, w, row, name, Switch { on: position.is_some(), action: press(toggle) });
}
