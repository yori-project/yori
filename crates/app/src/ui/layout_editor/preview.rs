//! The picture is a projection of the window solver's output. The chips
//! also reach covered blocks, group frames and inactive stack children.
use super::controls::{Button, Line, style};
use super::{Canvas, Node, NodeId, Press, Rect, Theirs, Workspace, target, tree, words};
use crate::model::blocks::{Place, Places, Side};
use crate::ui::scene::over;

const HEIGHT: f32 = 204.;
const GAP: f32 = 10.;

pub(super) fn draw(c: &mut Canvas, w: &Workspace, column: Rect, selected: &NodeId) -> f32 {
    let places = w.places();
    let (width, height) = w.win().window;
    let scale = (column.w / width.max(1.)).min(HEIGHT / height.max(1.));
    let frame = Rect::new(column.x + (column.w - width * scale) / 2., column.y, width * scale, height * scale);
    let map = |r: Rect| Rect::new(frame.x + r.x * scale, frame.y + r.y * scale, r.w * scale, r.h * scale).shared(frame);
    c.s.boxed(frame, c.ui().field, c.ui().dialog_border, 1., 6.);
    let mut layers: Vec<_> = places.drawn.iter().collect();
    layers.sort_by_key(|p| p.layer);
    for place in layers {
        if let Some(spot) = place.spot {
            tile(c, w, place, map(spot.slot), place.id == *selected);
        }
    }
    if let Some(spot) = places.spot(selected) {
        c.s.boxed(map(spot.slot), Default::default(), c.ui().accent, 2., 5.);
    }
    if let Some((id, side)) = &w.layouts.copies.editor.drop
        && let Some(spot) = places.spot(id)
    {
        indicator(c, map(spot.slot), *side);
    }
    let mut line = Line::new(Rect { y: frame.bottom() + GAP, ..column });
    for node in tree(w).walk() {
        let text = label(c, w, node, &places);
        let tip = c.look.show(words::block(Theirs::name(node.id.as_str())));
        let button = Button { text, tip, selected: node.id == *selected, action: Press::Select(node.id.clone()) };
        let chip = line.choice(c, w, button);
        if let Some((id, side)) = &w.layouts.copies.editor.drop
            && *id == node.id
        {
            indicator(c, chip, *side);
        }
    }
    line.bottom()
}

fn label(c: &Canvas, w: &Workspace, node: &Node, places: &Places) -> crate::language::Shown {
    let id = Theirs::name(node.id.as_str());
    let place = places.get(&node.id);
    let status = if w.inspected_hidden(node) {
        Some(words::hidden())
    } else if place.is_some_and(|p| p.folded) {
        Some(words::folded())
    } else if place.and_then(|p| p.spot).is_none_or(|s| s.slot.w <= 0. || s.slot.h <= 0.) {
        Some(words::inactive())
    } else if place.is_some_and(|p| p.layer > 0) {
        Some(words::floating())
    } else {
        None
    };
    if let Some(status) = status {
        return c.look.show(words::state(id, status));
    }
    if node.kind() == node.id.as_str() {
        return c.look.show(id);
    }
    c.look.show(words::node(id, Theirs::code(node.kind())))
}

fn tile(c: &mut Canvas, w: &Workspace, place: &Place, r: Rect, selected: bool) {
    if r.w < 2. || r.h < 2. {
        return;
    }
    let ui = c.ui();
    let at = r.inset(1., 1., 1., 1.);
    let hit = target(w, Press::Preview(place.id.clone()));
    let tint = if selected {
        0.28
    } else if c.look.hover.as_ref() == Some(&hit) {
        0.18
    } else {
        0.07
    };
    let colour = if place.layer > 0 { ui.running } else { ui.accent };
    let fill = over(colour.with_alpha(tint), ui.pane);
    c.s.boxed(at, fill, ui.dialog_border, 1., 4.);
    if place.block.is_some() && at.h >= c.look.ui_size + 2. {
        let label = c.look.show(Theirs::name(place.id.as_str()));
        c.fitted_shown(at.inset(0., 5., 0., 5.), style(c, ui.text), label);
    }
    c.s.hit_area(at, hit, c.look.show(words::preview(Theirs::name(place.id.as_str()))));
}

fn indicator(c: &mut Canvas, r: Rect, side: Side) {
    let at = match side {
        Side::Left => Rect { w: 4., ..r },
        Side::Right => Rect { x: r.right() - 4., w: 4., ..r },
        Side::Top => Rect { h: 4., ..r },
        Side::Bottom => Rect { y: r.bottom() - 4., h: 4., ..r },
    };
    c.s.rect(at, c.ui().accent, 2.);
}
