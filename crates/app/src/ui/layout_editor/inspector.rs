//! The inspector moves as one card. Only the properties between its tabs and footer scroll.
mod properties;
use super::controls::{self, Button, HEIGHT, style};
use super::{
    Canvas, Node, Press, Rect, Theirs, Workspace, canvas, overlay::Scroll, pieces, preview, target, title, words,
};
use crate::language::messages::settings;
use crate::model::blocks::Block;

const PAD: f32 = 18.;
const FOOT: f32 = 86.;
const BODY_GAP: f32 = 10.;

pub(super) fn draw(c: &mut Canvas, w: &Workspace, dock: Rect, node: &Node) -> Scroll {
    controls::card(c, w, dock);
    let inner = dock.inset(0., PAD, 0., PAD);
    let mut top = header(c, w, inner, node);
    if dock.h < 156. {
        return Scroll::default();
    }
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
    let h = if dock.h < 220. { 52. } else { FOOT };
    let foot = Rect { y: dock.bottom() - h, h, ..inner };
    let view = Rect { y: top, h: (foot.y - BODY_GAP - top).max(0.), ..inner };
    let draw = if show_pieces { pieces::draw } else { properties::draw };
    let from = c.s.hits.len();
    let scroll = Scroll::draw(c, view, w.layouts.copies.editor.scroll, |c, r| draw(c, w, r, node));
    if !writable {
        c.s.hits.truncate(from);
    }
    footer(c, w, foot, node);
    scroll
}

fn header(c: &mut Canvas, w: &Workspace, inner: Rect, node: &Node) -> f32 {
    let compact = inner.h < 420.;
    let header = Rect { h: if compact { inner.h.min(46.) } else { 60. }, ..inner };
    canvas::grip(c, header.x + 5., header.y + header.h * 0.5, c.ui().label);
    let dock = target(w, Press::Dock);
    c.s.unnamed_area(header, dock.clone());
    c.s.hit_area(Rect { w: 22., ..header }, dock, c.look.show(words::move_dock()));
    breadcrumbs(c, w, header.inset(0., 0., 0., 22.), node);
    if inner.h < 300. {
        return header.bottom();
    }
    let picture = Rect { y: header.bottom(), h: if compact { 62. } else { 72. }, ..inner };
    overview(c, w, picture, node);
    picture.bottom() + 14.
}

fn breadcrumbs(c: &mut Canvas, w: &Workspace, mut area: Rect, node: &Node) {
    const SEPARATOR: f32 = 14.;
    let path = super::tree(w).path_to(&|n| n.id == node.id);
    let font = style(c, c.ui().secondary);
    let count = path.len().saturating_sub(1);
    for (i, ancestor) in path.iter().take(count).enumerate() {
        let remaining = (count - i + 1) as f32;
        let label = c.look.show(title(ancestor));
        let width = (c.measure(font, label.text()) + 8.).min((area.w / remaining - SEPARATOR).max(0.));
        if width < 12. {
            continue;
        }
        let part = Rect { w: width, ..area };
        let hit = target(w, Press::Preview(ancestor.id.clone()));
        if c.look.hover.as_ref() == Some(&hit) {
            c.s.rect(part.inset(6., 0., 6., 0.), c.ui().selected, 6.);
        }
        c.fitted_shown(part.inset(0., 4., 0., 4.), font, label.clone());
        c.s.hit_area(part, hit, label);
        crate::ui::quick_actions_group::draw_chevron_right(
            c.s,
            part.right() + SEPARATOR / 2.,
            area.y + area.h / 2.,
            c.ui().label,
        );
        area = area.inset(0., 0., 0., width + SEPARATOR);
    }
    controls::heading(c, area, title(node));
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
    c.s.rect(area, crate::model::theme::Rgba { a: 255, ..ui.dialog }, 0.);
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
    if area.h < FOOT {
        return;
    }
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
    if count > 0 { words::descendants(count as u64) } else { words::hint() }
}
