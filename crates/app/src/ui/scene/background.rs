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

const MAX_COMMANDS: usize = 4096;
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
        if rect.w <= 0. || rect.h <= 0. {
            return;
        }
        let empty = Edges::default();
        let edges = style.edges.unwrap_or(&empty);
        let limit = rect.w.min(rect.h) * 0.5;
        let corners = edges.corners.unwrap_or_default().map(|r| r.unwrap_or(base.radius).min(limit));
        let shape = Shape { rect, corners };
        if style.group.is_some() || look.dressed.is_some_and(|d| !d.root) {
            self.backdrop(shape, edges, style.group);
        }
        let start = self.items.len();
        let mut fill = base.fill;
        if let Some(layers) = style.layers {
            fill = None;
            for layer in layers {
                self.layer(look, shape, layer);
            }
        }
        self.base(shape, fill, base.border.filter(|_| edges.border.is_none()));
        if look.dressed.is_some() {
            self.record_layers(start..self.items.len());
        }
        if let Some(custom) = edges.border
            && custom.width > 0.
        {
            self.effect(shape, Ink::Border(custom), self.area(rect));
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
            self.effect(shape, Ink::Layer(Arc::new(Paint::Color(c))), self.area(rect));
        }
        if let Some(b) = border {
            self.effect(shape, Ink::Border(b), self.area(rect));
        }
    }

    fn backdrop(&mut self, shape: Shape, edges: &Edges<Rgba>, group: Option<usize>) {
        let rect = shape.rect;
        let frost = edges.blur.filter(|r| *r > 0.).and_then(|r| self.snapshot(r, group));
        for shadow in edges.shadow.iter().flatten() {
            let extra = (shadow.blur + shadow.spread).max(0.);
            let bounds = Rect::new(
                rect.x + shadow.offset[0] - extra,
                rect.y + shadow.offset[1] - extra,
                rect.w + 2. * extra,
                rect.h + 2. * extra,
            );
            self.effect(shape, Ink::Shadow(*shadow), self.area(bounds));
        }
        if let Some(slot) = frost {
            let start = self.items.len();
            self.effect(shape, Ink::Frost(slot), 2. * self.area(rect));
            self.record_layers(start..self.items.len());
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
        if !self.room(FROST_AREAS * self.frame_area()) {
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
        if !self.room(self.area(rect)) {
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
        self.paint_commands += 1;
        self.over_budget = self.paint_commands > MAX_COMMANDS || self.painted > MAX_AREAS * self.frame_area();
        !self.over_budget
    }

    fn frame_area(&self) -> f64 {
        let pixels = |length: f32| f64::from((length * self.scale()).round().max(1.));
        pixels(self.size.0) * pixels(self.size.1)
    }

    fn area(&self, rect: Rect) -> f64 {
        let span = |origin: f32, length: f32| {
            let start = origin * self.scale();
            f64::from((start + length * self.scale()).ceil() - start.floor())
        };
        span(rect.x, rect.w) * span(rect.y, rect.h)
    }

    fn scale(&self) -> f32 {
        if self.device_scale > 0. { self.device_scale } else { 1. }
    }

    pub(in crate::ui) fn snapshots(&self) -> bool {
        self.painted > 0. && self.items.iter().any(|i| matches!(i, Item::Snapshot(_)))
    }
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
    pub(in crate::ui) fn program_opacity(&self, focused: bool) -> Option<f32> {
        Style::pane(self, focused, 0).layers?;
        Some(self.dressed?.backgrounds.program)
    }
}
