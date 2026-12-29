//! One ordered box for a node or pane. Only explicit layers spend the
//! window's paint budget.
use super::{Item, Look, Scene, over, size};
use crate::model::{
    layout::Rect,
    look::{
        Paint,
        boxes::{Border, Edges, Shadow},
    },
    theme::Rgba,
};
use crate::ui::look_assets::Texture;
use std::sync::{Arc, Weak};

const MAX_AREAS: f64 = 64.0;
// A down and up pyramid costs less than two full frames. Allow one
// more for the final copy to the window.
const FROST_AREAS: f64 = 3.0;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui) enum Ink {
    Layer(Arc<Paint<Rgba>>),
    Border(Border<Rgba>),
    Shadow(Shadow<Rgba>),
    Frost(usize),
}

/// One layer for the paint pipeline, without copying its stops per pane.
#[derive(Debug, Clone)]
pub struct Painted {
    pub(in crate::ui) rect: Rect,
    pub(in crate::ui) corners: [f32; 4],
    pub(in crate::ui) ink: Ink,
    pub(in crate::ui) texture: Option<Weak<Texture>>,
}

impl PartialEq for Painted {
    fn eq(&self, other: &Self) -> bool {
        self.rect == other.rect
            && self.corners == other.corners
            && self.ink == other.ink
            && match (&self.texture, &other.texture) {
                (Some(a), Some(b)) => a.ptr_eq(b),
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Default)]
struct Base {
    fill: Option<Rgba>,
    border: Option<Border<Rgba>>,
    radius: f32,
}

#[derive(Default)]
struct Style<'a> {
    layers: Option<&'a [Arc<Paint<Rgba>>]>,
    edges: Option<&'a Edges<Rgba>>,
    group: Option<usize>,
}

#[derive(Clone, Copy)]
struct Shape {
    rect: Rect,
    corners: [f32; 4],
}

impl Scene {
    pub(super) fn window_background(&mut self, look: &Look) {
        let rect = Rect::new(0., 0., self.size.0, self.size.1);
        self.decorate(look, rect, Base::default(), Style::node(look));
    }

    pub(in crate::ui) fn node_background(&mut self, look: &Look, rect: Rect) {
        self.node(look, rect, Base::default());
    }

    pub(in crate::ui) fn node_card(&mut self, look: &Look, rect: Rect, fill: Rgba, radius: f32) {
        self.node(look, rect, Base { fill: Some(fill), radius, border: None });
    }

    pub(in crate::ui) fn extension_card(&mut self, look: &Look, rect: Rect, fill: Rgba, color: Rgba) {
        self.node(look, rect, Base { fill: Some(fill), radius: 12., border: Some(Border { width: 1., color }) });
    }

    fn node(&mut self, look: &Look, rect: Rect, base: Base) {
        // The root's own fields have already covered the whole window.
        let style = if look.dressed.is_some_and(|d| d.root) { Style::default() } else { Style::node(look) };
        self.decorate(look, rect, base, style);
    }

    pub(in crate::ui) fn pane_card(&mut self, look: &Look, rect: Rect, focused: bool) {
        let ui = &look.theme.ui;
        let color = if focused { over(ui.focus, ui.pane) } else { ui.border };
        let base = Base {
            fill: Some(ui.pane),
            border: Some(Border { color, width: size::BORDER }),
            radius: look.theme.pane.radius,
        };
        let style = Style::pane(look, focused, self.pane_start);
        self.decorate(look, rect, base, style);
    }

    fn decorate(&mut self, look: &Look, rect: Rect, base: Base, style: Style) {
        let empty = Edges::default();
        let edges = style.edges.unwrap_or(&empty);
        let corners = edges.corners.unwrap_or_default().map(|r| r.unwrap_or(base.radius));
        let shape = Shape { rect, corners };
        if style.group.is_some() || look.dressed.is_some_and(|d| !d.root) {
            self.backdrop(shape, edges, style.group);
        }
        let mut fill = base.fill;
        if let Some(layers) = style.layers {
            fill = None;
            for layer in layers {
                self.layer(look, shape, layer);
            }
        }
        self.base(shape, fill, base.border.filter(|_| edges.border.is_none()));
        if let Some(custom) = edges.border
            && custom.width > 0.
        {
            self.effect(shape, Ink::Border(custom), area(rect));
        }
    }

    fn base(&mut self, shape: Shape, fill: Option<Rgba>, border: Option<Border<Rgba>>) {
        let Shape { rect, corners } = shape;
        if corners == [corners[0]; 4] {
            if let Some(b) = border {
                self.boxed(rect, fill.unwrap_or_default(), b.color, b.width, corners[0]);
            } else if let Some(color) = fill {
                self.rect(rect, color, corners[0]);
            }
            return;
        }
        if let Some(c) = fill {
            self.effect(shape, Ink::Layer(Arc::new(Paint::Color(c))), area(rect));
        }
        if let Some(b) = border {
            self.effect(shape, Ink::Border(b), area(rect));
        }
    }

    fn backdrop(&mut self, shape: Shape, edges: &Edges<Rgba>, group: Option<usize>) {
        let rect = shape.rect;
        let frost = edges.blur.filter(|r| *r > 0.).and_then(|r| self.snapshot(r, group));
        for shadow in edges.shadow.iter().flatten() {
            let extra = 2. * (shadow.blur + shadow.spread).max(0.);
            self.effect(shape, Ink::Shadow(*shadow), area(Rect { w: rect.w + extra, h: rect.h + extra, ..rect }));
        }
        if let Some(slot) = frost {
            self.effect(shape, Ink::Frost(slot), area(rect));
        }
    }

    // Insert before the first pane even if only the last one needs glass.
    // The two possible radii share the same unmodified frame.
    fn snapshot(&mut self, radius: f32, group: Option<usize>) -> Option<usize> {
        let start = group.unwrap_or(self.items.len());
        let mut radii = match self.items.get(start) {
            Some(Item::Snapshot(r)) => *r,
            _ => [0.; 2],
        };
        if let Some(slot) = radii.iter().position(|r| *r == radius) {
            return Some(slot);
        }
        let slot = radii.iter().position(|r| *r == 0.)?;
        if !self.room(FROST_AREAS * f64::from(self.size.0) * f64::from(self.size.1)) {
            return None;
        }
        radii[slot] = radius;
        if slot == 0 {
            self.items.insert(start, Item::Snapshot(radii));
        } else {
            self.items[start] = Item::Snapshot(radii);
        }
        Some(slot)
    }

    fn effect(&mut self, shape: Shape, ink: Ink, cost: f64) {
        if self.room(cost) {
            self.items.push(Item::Paint(Arc::new(Painted {
                rect: shape.rect,
                corners: shape.corners,
                ink,
                texture: None,
            })));
        }
    }

    fn layer(&mut self, look: &Look, shape: Shape, layer: &Arc<Paint<Rgba>>) {
        let Shape { rect, corners } = shape;
        let texture = match &**layer {
            Paint::Image(image) => {
                let Some(t) = look.dressed.and_then(|d| d.window.pictures.get(&image.source)) else { return };
                Some(Arc::downgrade(t))
            }
            _ => None,
        };
        if !self.room(area(rect)) {
            return;
        }
        if let Paint::Color(c) = **layer
            && corners == [corners[0]; 4]
        {
            self.rect(rect, c, corners[0]);
            return;
        }
        self.items.push(Item::Paint(Arc::new(Painted { rect, corners, ink: Ink::Layer(layer.clone()), texture })));
    }

    fn room(&mut self, cost: f64) -> bool {
        self.painted += cost;
        self.over_budget = self.painted > MAX_AREAS * f64::from(self.size.0) * f64::from(self.size.1);
        !self.over_budget
    }
}

fn area(rect: Rect) -> f64 {
    f64::from(rect.w.max(0.)) * f64::from(rect.h.max(0.))
}

impl<'a> Style<'a> {
    fn node(look: &Look<'a>) -> Self {
        let Some(d) = look.dressed else { return Self::default() };
        Self { layers: d.backgrounds.root.as_deref(), edges: Some(&d.backgrounds.edges), group: None }
    }
    fn pane(look: &Look<'a>, focused: bool, start: usize) -> Self {
        let Some(d) = look.dressed else { return Self::default() };
        let b = d.backgrounds;
        let layers = if focused { b.focused.as_ref().or(b.panes.as_ref()) } else { b.panes.as_ref() };
        let edges = if focused { &b.focused_edges } else { &b.pane_edges };
        Self { layers: layers.map(Vec::as_slice), edges: Some(edges), group: Some(start) }
    }
}

impl Look<'_> {
    pub(in crate::ui) fn program_background(&self, focused: bool) -> (Rgba, f32) {
        match self.dressed.filter(|_| Style::pane(self, focused, 0).layers.is_some()) {
            Some(d) => (Rgba { a: 255, ..self.theme.look.background }, d.backgrounds.program),
            None => (self.theme.ui.pane, 1.),
        }
    }
}
