//! Project slots in paint order. Even an obscured tile has a tree row.
use super::controls::style;
use super::{Block, Canvas, Node, Press, Rect, Theirs, Workspace, target, words};
use crate::model::blocks::{Place, Places};
use crate::ui::scene::over;

pub(super) fn draw(c: &mut Canvas, w: &Workspace, area: Rect, selected: &Node) {
    let places = w.places();
    let (width, height) = w.win().window;
    let scale = (area.w / width.max(1.)).min(area.h / height.max(1.));
    let (pw, ph) = (width * scale, height * scale);
    let frame = Rect::new(area.x + (area.w - pw) / 2., area.y + (area.h - ph) / 2., pw, ph);
    let map = |r: Rect| Rect::new(frame.x + r.x * scale, frame.y + r.y * scale, r.w * scale, r.h * scale).shared(frame);
    c.s.boxed(frame, c.ui().window, c.ui().dialog_border, 1., 6.);
    let mut layers: Vec<_> = places.drawn.iter().collect();
    layers.sort_by_key(|p| p.layer);
    for place in layers {
        if let Some(spot) = place.spot {
            tile(c, w, place, map(spot.slot), place.id == selected.id);
        }
    }
    if c.s.layout_overlay.is_some()
        && let Some(spot) = places.spot(&selected.id)
    {
        c.s.boxed(map(spot.slot), Default::default(), c.ui().focus, 1.5, 4.);
    }
}

pub(super) fn label(c: &Canvas, w: &Workspace, node: &Node, places: &Places) -> crate::language::Shown {
    let id = Theirs::name(node.id.as_str());
    if let Some(status) = status(w, node, places) {
        return c.look.show(words::state(id, status));
    }
    if node.kind() == node.id.as_str() {
        return c.look.show(id);
    }
    c.look.show(words::node(id, Theirs::code(node.kind())))
}

pub(super) fn summary(c: &Canvas, w: &Workspace, node: &Node, places: &Places) -> crate::language::Shown {
    let state = status(w, node, places).unwrap_or_else(words::visible);
    c.look.show(words::state(Theirs::name(node.id.as_str()), state))
}

fn status(w: &Workspace, node: &Node, places: &Places) -> Option<crate::language::Message> {
    let place = places.get(&node.id);
    if w.inspected_hidden(node) {
        Some(words::hidden())
    } else if place.is_some_and(|p| p.folded) {
        Some(words::folded())
    } else if place.and_then(|p| p.spot).is_none_or(|s| s.slot.w <= 0. || s.slot.h <= 0.) {
        Some(words::inactive())
    } else if place.is_some_and(|p| p.layer > 0) {
        Some(words::floating())
    } else {
        None
    }
}

fn tile(c: &mut Canvas, w: &Workspace, p: &Place, r: Rect, selected: bool) {
    if r.w < 1. || r.h < 1. {
        return;
    }
    let ui = c.ui();
    let hit = target(w, Press::Preview(p.id.clone()));
    let at = if r.h > 4. && r.w > 4. { r.inset(1., 1., 1., 1.) } else { r };
    let selected = selected && c.s.layout_overlay.is_some();
    let colour = if selected { ui.focus } else { ui.label };
    let tint = if c.look.hover.as_ref() == Some(&hit) || selected { 0.3 } else { 0.12 };
    c.s.boxed(at, over(colour.with_alpha(tint), ui.pane), ui.dialog_border, 1., 4.);
    if let Some(block) = p.block {
        contents(c, at, block, selected);
    }
    c.s.hit_area(at, hit, c.look.show(words::preview(Theirs::name(p.id.as_str()))));
}

fn contents(c: &mut Canvas, at: Rect, block: Block, selected: bool) {
    let ui = c.ui();
    if c.s.layout_overlay.is_none() {
        sample(c, at, block);
    }
    let name = c.look.show(super::block_title(block));
    let font = style(c, ui.text);
    if at.h >= font.size + 6. && at.w >= c.measure(font, name.text()) + 12. {
        super::controls::centered(c, at, font, name);
    } else if c.s.layout_overlay.is_some() && at.w > 7. && at.h > 5. {
        let ink = if selected { ui.focus } else { ui.label };
        c.s.rect(Rect::new(at.x + 2., at.y + 2., (at.w - 4.).min(22.), 2.), ink, 1.);
    }
}

fn sample(c: &mut Canvas, r: Rect, block: Block) {
    let inner = r.inset(4., 5., 4., 5.);
    if inner.w < 8. || inner.h < 2. {
        return;
    }
    if block == Block::Tabs {
        sample_tabs(c, inner);
    } else {
        sample_rows(c, inner, block);
    }
}

fn sample_tabs(c: &mut Canvas, inner: Rect) {
    let ui = c.ui();
    for i in 0..3 {
        let x = inner.x + i as f32 * 19.;
        if x + 16. <= inner.right() {
            let ink = if i == 0 { ui.focus } else { ui.label };
            c.s.rect(Rect::new(x, inner.y, 16., inner.h.min(6.)), ink, 2.);
        }
    }
}

fn sample_rows(c: &mut Canvas, inner: Rect, block: Block) {
    let ui = c.ui();
    let terminal = matches!(block, Block::Terminal | Block::Panes);
    let spacing = if terminal { 7. } else { 12. };
    for (i, fraction) in [0.62, 0.92, 0.45, 0.72].into_iter().enumerate() {
        let y = inner.y + i as f32 * spacing;
        if y + 4. > inner.y + inner.h * 0.4 && inner.h > 16. || y + 4. > inner.bottom() {
            break;
        }
        let ink = if i == 0 { ui.focus } else { ui.label };
        c.s.dot(inner.x + 3., y + 2., 4., ink);
        let width = (inner.w - 8.).min(105.) * fraction;
        c.s.rect(Rect::new(inner.x + 8., y + 1., width, 2.), ui.label.with_alpha(0.72), 1.);
    }
}
