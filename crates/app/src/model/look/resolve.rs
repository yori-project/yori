//! Resolve names once, when a theme or the layout changes.
use super::{Gradient, Look, Paint};
use crate::model::theme::{Rgba, Theme};
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Backgrounds {
    pub root: Option<Vec<Arc<Paint<Rgba>>>>,
    pub panes: Option<Vec<Arc<Paint<Rgba>>>>,
    pub program: f32,
}

impl Look {
    pub fn resolve(&self, theme: &mut Theme) -> Backgrounds {
        self.colors.apply(theme);
        let mut layers = |list: &Vec<Paint>| list.iter().map(|p| Arc::new(resolve(p, theme))).collect();
        Backgrounds {
            root: self.background.as_ref().map(&mut layers),
            panes: self.panes.as_ref().map(layers),
            program: self.program.unwrap_or(1.0),
        }
    }
}

fn resolve(paint: &Paint, theme: &mut Theme) -> Paint<Rgba> {
    match paint {
        Paint::Color(c) => Paint::Color(c.resolve(theme)),
        Paint::Image(image) => Paint::Image(image.clone()),
        Paint::Gradient(g) => Paint::Gradient(Gradient {
            shape: g.shape,
            opacity: g.opacity,
            stops: g.stops.iter().map(|(at, c)| (*at, c.resolve(theme))).collect(),
        }),
    }
}
