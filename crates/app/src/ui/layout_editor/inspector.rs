//! The inspector moves as one card. Only the properties between its tabs and footer scroll.
mod properties;
use super::controls::{self, Button, HEIGHT, style};
use super::{
    Canvas, Node, Press, Rect, Theirs, Workspace, canvas, overlay::Scroll, pieces, preview, target, title, words,
};
use crate::language::messages::settings;
use crate::model::blocks::Block;
pub(super) use properties::edges;

const PAD: f32 = 18.;
const FOOT: f32 = 86.;

pub(super) fn draw(c: &mut Canvas, w: &Workspace, dock: Rect, node: &Node) -> Scroll {
    controls::card(c, w, dock);
    let inner = dock.inset(0., PAD, 0., PAD);
    let header = Rect { h: if dock.h < 420. { 46. } else { 60. }, ..inner };
    canvas::grip(c, header.x + 5., header.y + header.h * 0.5, c.ui().label);
    let name = header.inset(0., 0., 0., 22.);
    controls::heading(c, Rect { w: name.w * 0.53, ..name }, title(node));
    let detail = name.inset(0., 0., 0., name.w * 0.54);
    c.fitted_shown(detail, style(c, c.ui().label), c.look.show(Theirs::code(node.kind())));
    c.s.hit_area(header, target(w, Press::Dock), c.look.show(words::move_dock()));
    if dock.h <= 60. {
        return Scroll::default();
    }
    let picture = Rect { y: header.bottom(), h: if dock.h < 420. { 62. } else { 72. }, ..inner };
    overview(c, w, picture, node);
    let mut top = picture.bottom() + 14.;
    let writable = w.editable_layout();
    let supported = pieces::supported(node) && writable;
    let show_pieces = supported && w.layouts.copies.editor.pieces;
    if supported {
        let tabs = Rect { y: top, h: HEIGHT, ..inner };
        let mut block = Button::new(c.look.show(words::tab()), Press::BlockTab);
        block.selected = !show_pieces;
        let mut pieces = Button::new(c.look.show(words::pieces()), Press::PiecesTab);
        pieces.selected = show_pieces;
        controls::segment(c, w, tabs, vec![block, pieces]);
        top = tabs.bottom() + 8.;
    }
    let foot = Rect { y: dock.bottom() - FOOT, h: FOOT, ..inner };
    footer(c, w, foot, node);
    let view = Rect { y: top, h: (foot.y - top).max(0.), ..inner };
    let draw = if show_pieces { pieces::draw } else { properties::draw };
    let from = c.s.hits.len();
    let scroll = Scroll::draw(c, view, w.layouts.copies.editor.scroll, |c, r| draw(c, w, r, node));
    if !writable {
        c.s.hits.truncate(from);
    }
    scroll
}

fn overview(c: &mut Canvas, w: &Workspace, r: Rect, node: &Node) {
    let ui = c.ui();
    c.s.boxed(r, ui.field, ui.border, 1., 12.);
    let picture = r.inset(8., 8., 8., 8.);
    preview::draw(c, w, Rect { w: 92., ..picture }, node);
    let info = Rect { x: picture.x + 104., w: picture.w - 104., y: picture.y + (picture.h - 46.) / 2., h: 23. };
    let (first, second) = if w.layout_has_panes() {
        let below = node.narrowed_below(w.win().window.0);
        let size = below.map_or_else(
            || words::dimensions(Theirs::number(w.win().window.0.round()), Theirs::number(w.win().window.1.round())),
            |px| words::below(Theirs::number(px)),
        );
        (preview::summary(c, w, node, &w.places()), size)
    } else {
        (c.look.show(words::no_panes()), words::closes())
    };
    c.fitted_shown(info, style(c, ui.text), first);
    c.fitted_shown(Rect { y: info.bottom(), ..info }, style(c, ui.secondary), c.look.show(second));
}

fn footer(c: &mut Canvas, w: &Workspace, area: Rect, node: &Node) {
    let ui = c.ui();
    let row = Rect { h: 42., ..area };
    c.s.rect(Rect { h: 1., ..area }, ui.border, 0.);
    if !w.editable_layout() {
        controls::lock(c, Rect { y: row.y + 14., h: 34., ..row });
        return;
    }
    let remove = Rect { w: row.w * 0.47, ..row };
    let hit = target(w, Press::Remove(node.id.clone()));
    let text = c.look.show(words::remove());
    if c.look.hover.as_ref() == Some(&hit) {
        c.s.rect(remove, ui.needs_you.with_alpha(0.1), 10.);
    }
    controls::centered(c, remove, style(c, ui.needs_you_text), text.clone());
    c.s.hit_area(remove, hit, text);
    let status = row.inset(0., 0., 0., remove.w + 6.);
    let message = match &w.layouts.copies.editor.outcome {
        Some(Err(why)) => why.clone(),
        _ if w.editing_layout() => settings::saving().into(),
        _ => {
            canvas::tick(c, status.x + 10., status.y + 21., ui.running);
            words::saved().into()
        }
    };
    let shown = c.look.show(message);
    c.fitted_shown(status.inset(0., 0., 0., 22.), style(c, ui.secondary), shown.clone());
    c.s.hit_area(status, target(w, Press::Dismiss), shown);
    let hint = Rect { y: row.bottom(), h: 30., ..area };
    c.s.rect(hint, ui.selected, 9.);
    let text = c.look.show(hint_for(w, node));
    controls::centered(c, hint, style(c, ui.secondary), text.clone());
    c.s.hit_area(hint, target(w, Press::Dismiss), text);
}

fn hint_for(w: &Workspace, node: &Node) -> crate::language::Message {
    let places = w.places();
    let mut panes = places.open(Block::Panes).peekable();
    if panes.peek().is_some() && panes.all(|(p, _)| node.walk().any(|n| n.id == p.id)) {
        return words::remove_panes();
    }
    let count = node.walk().count() - 1;
    if count > 0 { words::descendants(Theirs::number(count)) } else { words::hint() }
}
