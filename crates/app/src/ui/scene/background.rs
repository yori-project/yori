//! Only explicit layers spend the window's paint budget.
use super::{Item, Look, Scene};
use crate::model::{layout::Rect, look::Paint, theme::Rgba};
use crate::ui::look_assets::Texture;
use std::sync::{Arc, Weak};

const MAX_AREAS: f64 = 64.0;

/// One layer for the paint pipeline, without copying its stops per pane.
#[derive(Debug, Clone)]
pub struct Painted {
    pub(in crate::ui) rect: Rect,
    pub(in crate::ui) radius: f32,
    pub(in crate::ui) layer: Arc<Paint<Rgba>>,
    pub(in crate::ui) texture: Option<Weak<Texture>>,
}

// Last frame's hit map outlives its pictures in an idle window.
impl PartialEq for Painted {
    fn eq(&self, other: &Self) -> bool {
        self.rect == other.rect
            && self.radius == other.radius
            && self.layer == other.layer
            && match (&self.texture, &other.texture) {
                (Some(a), Some(b)) => a.ptr_eq(b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Scene {
    pub(super) fn window_background(&mut self, look: &Look) {
        if let Some(layers) = look.dressed.and_then(|d| d.backgrounds.root.as_ref()) {
            self.background(look, Rect::new(0.0, 0.0, self.size.0, self.size.1), 0.0, layers)
        }
    }

    pub(in crate::ui) fn node_background(&mut self, look: &Look, rect: Rect, radius: f32) {
        if let Some(layers) = look.dressed.filter(|d| !d.root).and_then(|d| d.backgrounds.root.as_ref()) {
            self.background(look, rect, radius, layers);
        }
    }

    pub(super) fn pane_background(&mut self, look: &Look, rect: Rect) -> Rgba {
        let Some(layers) = look.dressed.and_then(|d| d.backgrounds.panes.as_ref()) else { return look.theme.ui.pane };
        self.background(look, rect, look.theme.pane.radius, layers);
        Rgba::default()
    }

    fn background(&mut self, look: &Look, rect: Rect, radius: f32, layers: &[Arc<Paint<Rgba>>]) {
        for layer in layers {
            let texture = match &**layer {
                Paint::Image(image) => {
                    let Some(t) = look.dressed.and_then(|d| d.window.pictures.get(&image.path)) else { continue };
                    Some(Arc::downgrade(t))
                }
                _ => None,
            };
            if !self.room(rect) {
                break;
            }
            if let Paint::Color(c) = **layer {
                self.rect(rect, c, radius);
                continue;
            }
            self.items.push(Item::Paint(Arc::new(Painted { rect, radius, layer: layer.clone(), texture })));
        }
    }

    fn room(&mut self, rect: Rect) -> bool {
        self.painted += f64::from(rect.w) * f64::from(rect.h);
        self.over_budget = self.painted > MAX_AREAS * f64::from(self.size.0) * f64::from(self.size.1);
        !self.over_budget
    }
}

impl Look<'_> {
    pub(in crate::ui) fn program_background(&self) -> (Rgba, f32) {
        match self.dressed.filter(|d| d.backgrounds.panes.is_some()) {
            Some(d) => (Rgba { a: 255, ..self.theme.look.background }, d.backgrounds.program),
            None => (self.theme.ui.pane, 1.0),
        }
    }
}
