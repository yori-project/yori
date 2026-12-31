//! Block targets live in the solver's coordinates, under the floating cards.
use super::controls::{centered, style};
use super::{
    Canvas, Node, NodeId, Press, Rect, Side, Theirs, Workspace, canvas, divider, divider::across, gestures, target,
    title, tree, words,
};
use crate::model::blocks::{Block, Length};
use crate::model::workspace::LayoutMenu as Menu;

const RADIUS: f32 = 13.;
const INSET: f32 = 4.;

pub(super) fn draw(c: &mut Canvas, w: &Workspace, window: Rect, node: &Node) {
    let places = c.s.places.clone();
    let hovered = c.look.hover.as_ref().and_then(gestures::block);
    let highlight = tree(w).walk().find(|n| Some(&n.id) == hovered);
    let members: Vec<_> = node.walk().chain(highlight.into_iter().flat_map(Node::walk)).map(|n| &n.id).collect();
    regions(c, w, window, &members);
    if let Some(hover) = highlight.filter(|h| h.id != node.id)
        && let Some(spot) = places.spot(&hover.id)
    {
        pill(c, w, hover, spot.slot.shared(window));
    }
    if let Some(spot) = places.spot(&node.id) {
        selection(c, w, node, spot.slot.shared(window));
    }
    show_destination(c, w, window);
}

fn regions(c: &mut Canvas, w: &Workspace, window: Rect, members: &[&NodeId]) {
    let places = c.s.places.clone();
    let mut layers: Vec<_> = places.drawn.iter().collect();
    layers.sort_by_key(|p| p.layer);
    for p in layers {
        let Some(spot) = p.spot else { continue };
        let r = spot.slot.shared(window);
        if r.w <= 0. || r.h <= 0. {
            continue;
        }
        let label = c.look.show(words::live(Theirs::name(p.id.as_str())));
        c.s.hit_area(r, target(w, Press::Surface(p.id.clone())), label);
        if p.block.is_some() || p.folded {
            let at = r.inset(3., 3., 3., 3.);
            canvas::dashed(c, at, c.ui().label.with_alpha(0.75));
            if members.contains(&&p.id) {
                c.s.boxed(at, c.ui().focus.with_alpha(0.05), c.ui().focus.with_alpha(0.7), 1., 8.);
            }
        }
    }
}

fn show_destination(c: &mut Canvas, w: &Workspace, window: Rect) {
    let places = &c.s.places;
    if let Some((id, side)) = &w.layouts.copies.editor.drop
        && let Some(spot) = places.spot(id)
    {
        let target = spot.slot.shared(window);
        indicator(c, target, *side);
        destination(c, w, id, *side, target);
    }
}

fn selection(c: &mut Canvas, w: &Workspace, node: &Node, r: Rect) {
    if r.w <= 0. || r.h <= 0. {
        return;
    }
    outline(c, r);
    pill(c, w, node, r);
    if !w.editable_layout() {
        return;
    }
    let sides = resize_edges(c, w, node);
    if w.layouts.copies.editor.resize.is_some() {
        return;
    }
    let side = sides.first().copied().unwrap_or_else(|| insertion_edge(c, w, node, r));
    let handles: Vec<_> = sides
        .into_iter()
        .map(|edge| {
            let at = badge(c, r, edge, 0.5);
            handle(c, w, node, edge, at);
            at
        })
        .collect();
    let available = edge_area(c, r, side);
    let length = if across(side) { available.h } else { available.w };
    let offset = (0.16 * length).max(32.).min((0.5 * length - RADIUS).max(0.)) / length;
    for along in [0.5 + offset, 0.5 - offset] {
        let plus = badge(c, r, side, along);
        if handles.iter().all(|h| (h.x - plus.x).hypot(h.y - plus.y) >= 2. * RADIUS + INSET) {
            insert_button(c, w, node, plus, side);
            break;
        }
    }
}

fn resize_edges(c: &Canvas, w: &Workspace, node: &Node) -> Vec<Side> {
    let mut sides: Vec<_> = divider::visible(w, &c.s.places, node).into_iter().map(|(side, _)| side).collect();
    if sides.len() == 2 && node.draws.edge == Some(sides[1]) {
        sides.reverse();
    }
    sides
}

pub(super) fn overlap(c: &Canvas, w: &Workspace, node: &Node, card: Rect) -> f32 {
    let Some(spot) = c.s.places.spot(&node.id) else { return 0. };
    let area = |r: Rect| {
        let common = card.shared(r);
        common.w * common.h
    };
    let handles = resize_edges(c, w, node).into_iter().map(|side| area(badge(c, spot.slot, side, 0.5)));
    area(spot.slot) + handles.sum::<f32>()
}

fn insertion_edge(c: &Canvas, w: &Workspace, node: &Node, r: Rect) -> Side {
    match super::add_side(w, node) {
        Side::Right if r.x > c.s.size.0 - r.right() => Side::Left,
        Side::Bottom if r.y > c.s.size.1 - r.bottom() => Side::Top,
        side => side,
    }
}

fn outline(c: &mut Canvas, r: Rect) {
    let ui = c.ui();
    let at = r.inset(5., 5., 5., 5.);
    c.s.boxed(at, Default::default(), ui.focus, 2., 10.);
    for fraction in [0., 0.5, 1.] {
        for end in [0., 1.] {
            let (x, y) = (at.x + at.w * fraction, at.y + at.h * end);
            c.s.boxed(Rect::new(x - 4., y - 4., 8., 8.), ui.focus, ui.window, 1., 2.);
            if fraction == 0.5 {
                c.s.boxed(
                    Rect::new(at.x + at.w * end - 4., at.y + at.h / 2. - 4., 8., 8.),
                    ui.focus,
                    ui.window,
                    1.,
                    2.,
                );
            }
        }
    }
}

fn insert_button(c: &mut Canvas, w: &Workspace, node: &Node, plus: Rect, side: Side) {
    let ui = c.ui();
    c.s.boxed(plus, ui.dialog, ui.focus, 1.5, RADIUS);
    crate::ui::sidebar::plus(c.s, plus.x + RADIUS, plus.y + RADIUS, 18., ui.focus);
    let label = words::insert(Theirs::name(node.id.as_str()));
    c.s.hit_area(plus, target(w, Press::Menu(Menu::Add(side))), c.look.show(label));
}

// Keep the controls of a tall block between the toolbar and bottom dock.
fn controls_area(c: &Canvas, r: Rect) -> Rect {
    if super::overlay::narrow(c.s.size.0)
        && let Some(overlay) = c.s.layout_overlay
    {
        let clear = overlay.between.shared(r);
        if clear.h >= 100. {
            return clear;
        }
    }
    r
}

fn pill(c: &mut Canvas, w: &Workspace, node: &Node, r: Rect) {
    let r = controls_area(c, r);
    if r.w < 60. || r.h < 32. {
        return;
    }
    let ui = c.ui();
    let picked = super::selected(w).id == node.id;
    let border = if picked { ui.focus } else { ui.dialog_border };
    let font = style(c, if picked { ui.focus } else { ui.text });
    let text = match (node.block(), w.inspected_size(node)) {
        (Some(Block::Terminal), _) if !node.draws.shows_chosen => words::heading(title(node), words::picked()).into(),
        (_, Length::Fixed(px)) => words::heading(title(node), words::pixels(Theirs::number(px))).into(),
        _ => title(node),
    };
    let label = c.look.show(text);
    let width = (c.measure(font, label.text()) + 50.).min(r.w - 10.);
    let h = 40_f32.min(r.h - 6.);
    let y = (r.bottom() - h - 34.).max(r.y + 3.);
    let center = (r.w - width) / 2.;
    let x = r.x + if node.block() == Some(Block::Terminal) { center.min(44.) } else { center };
    let at = Rect::new(x, y, width, h);
    c.s.boxed(at, ui.dialog, border, 1., 11.);
    canvas::grip(c, at.x + 16., y + h / 2., ui.label);
    c.fitted_shown(at.inset(0., 8., 0., 30.), font, label.clone());
    c.s.hit_area(at, target(w, Press::Grip(node.id.clone())), label);
}

// Use the longest stretch of the edge outside the floating cards.
fn edge_area(c: &Canvas, r: Rect, side: Side) -> Rect {
    let Some(overlay) = c.s.layout_overlay else { return r };
    let (line, start, end) = match side {
        Side::Left => (r.x, r.y, r.bottom()),
        Side::Right => (r.right(), r.y, r.bottom()),
        Side::Top => (r.y, r.x, r.right()),
        Side::Bottom => (r.bottom(), r.x, r.right()),
    };
    let covered = [overlay.bar, overlay.dock].map(|card| {
        let (near, far, from, to) = if across(side) {
            (card.x, card.right(), card.y, card.bottom())
        } else {
            (card.y, card.bottom(), card.x, card.right())
        };
        if line + RADIUS < near || line - RADIUS > far { (end, end) } else { (from, to) }
    });
    let (at, length) = longest_open(start, end, covered);
    if length < RADIUS * 2. {
        return r;
    }
    if across(side) { Rect { y: at, h: length, ..r } } else { Rect { x: at, w: length, ..r } }
}

fn longest_open(start: f32, end: f32, mut covered: [(f32, f32); 2]) -> (f32, f32) {
    covered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cursor = start;
    let mut best = (start, 0.);
    for (from, to) in covered.into_iter().chain([(end, end)]) {
        let length = end.min(from) - cursor;
        if length > best.1 {
            best = (cursor, length);
        }
        cursor = cursor.max(to);
    }
    best
}

fn badge(c: &Canvas, r: Rect, side: Side, along: f32) -> Rect {
    let r = edge_area(c, r, side);
    let (x, y) = match side {
        Side::Left => (r.x, r.y + r.h * along),
        Side::Right => (r.right(), r.y + r.h * along),
        Side::Top => (r.x + r.w * along, r.y),
        Side::Bottom => (r.x + r.w * along, r.bottom()),
    };
    inside(c, Rect::new(x - RADIUS, y - RADIUS, 2. * RADIUS, 2. * RADIUS))
}

fn inside(c: &Canvas, r: Rect) -> Rect {
    let window = Rect::new(0., 0., c.s.size.0, c.s.size.1);
    super::overlay::within(r, window.inset(INSET, INSET, INSET, INSET))
}

pub(super) fn resize_preview(c: &mut Canvas, w: &Workspace, node: &Node, window: Rect) {
    let Some(preview) = w.layouts.copies.editor.resize else { return };
    let Some(spot) = c.s.places.spot(&node.id) else { return };
    let r = spot.slot.shared(window);
    let (side, d) = (preview.side, preview.delta);
    let moved = if across(side) { Rect { x: r.x + d, ..r } } else { Rect { y: r.y + d, ..r } };
    let line = match side {
        Side::Left => Rect { x: moved.x - 2., w: 4., ..r },
        Side::Right => Rect { x: moved.right() - 2., w: 4., ..r },
        Side::Top => Rect { y: moved.y - 2., h: 4., ..r },
        Side::Bottom => Rect { y: moved.bottom() - 2., h: 4., ..r },
    };
    let ui = c.ui();
    c.s.rect(line.inset(-4., -4., -4., -4.), ui.accent.with_alpha(0.22), 6.);
    c.s.rect(line, ui.accent, 2.);
    let at = badge(c, moved, side, 0.5);
    let y = if at.y >= 36. + INSET { at.y - 36. } else { at.bottom() + 6. };
    let label = inside(c, Rect::new(at.x - 30., y, 86., 30.));
    c.s.rect(label, ui.dialog, 10.);
    centered(c, label, style(c, ui.text), c.look.show(words::pixels(Theirs::number(preview.pixels))));
    handle(c, w, node, side, at);
}

fn handle(c: &mut Canvas, w: &Workspace, node: &Node, side: Side, at: Rect) {
    let ui = c.ui();
    c.s.rect(at, ui.accent, RADIUS);
    let point = |a: f32, b: f32| {
        let (x, y) = if across(side) { (a, b) } else { (b, a) };
        (at.x + RADIUS + x, at.y + RADIUS + y)
    };
    let ink = ui.text_on_accent;
    c.s.line(point(-5., 0.), point(5., 0.), 1.5, ink);
    for sign in [-1., 1.] {
        c.s.line(point(sign * 8., -5.), point(sign * 8., 5.), 1.5, ink);
        for y in [-3., 3.] {
            c.s.line(point(sign * 5., 0.), point(sign * 2., y), 1.5, ink);
        }
    }
    let tip = words::resize(Theirs::name(node.id.as_str()));
    c.s.hit_area(at, target(w, Press::Resize(node.id.clone(), side)), c.look.show(tip));
}

pub(super) fn indicator(c: &mut Canvas, r: Rect, side: Side) {
    let at = match side {
        Side::Left => Rect { w: 4., ..r },
        Side::Right => Rect { x: r.right() - 4., w: 4., ..r },
        Side::Top => Rect { h: 4., ..r },
        Side::Bottom => Rect { y: r.bottom() - 4., h: 4., ..r },
    };
    c.s.rect(at.inset(-4., -4., -4., -4.), c.ui().focus.with_alpha(0.22), 6.);
    c.s.rect(at, c.ui().focus, 2.);
}

fn destination(c: &mut Canvas, w: &Workspace, id: &NodeId, side: Side, r: Rect) {
    let Some(to) = tree(w).walk().find(|n| n.id == *id) else { return };
    let from = title(super::selected(w));
    let to = title(to);
    let text = match side {
        Side::Left => words::move_left(from, to),
        Side::Right => words::move_right(from, to),
        Side::Top => words::move_top(from, to),
        Side::Bottom => words::move_bottom(from, to),
    };
    let label = c.look.show(text);
    let font = style(c, c.ui().text_on_accent);
    let width = c.measure(font, label.text()) + 26.;
    let x = r.x + (r.w - width) * 0.5;
    let at = inside(c, Rect::new(x, r.y + r.h / 2. - 17., width, 34.));
    c.s.rect(at, c.ui().accent, 14.);
    centered(c, at, font, label);
}
