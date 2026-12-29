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
    pub fn resolve_node(&self, theme: &mut Theme) -> Backgrounds {
        Backgrounds { root: layers(self.background.as_ref(), theme), ..Default::default() }
    }
}

impl Backgrounds {
    pub fn inherit<'a>(&mut self, path: impl Iterator<Item = &'a Look> + Clone, theme: &mut Theme) {
        self.panes = layers(path.clone().find_map(|l| l.panes.as_ref()), theme);
        self.program = path.into_iter().find_map(|l| l.program).unwrap_or(1.);
    }
    pub fn layers(&self) -> impl Iterator<Item = &Paint<Rgba>> {
        self.root.iter().chain(&self.panes).flatten().map(Arc::as_ref)
    }
}

fn layers(list: Option<&Vec<Paint>>, theme: &mut Theme) -> Option<Vec<Arc<Paint<Rgba>>>> {
    list.map(|list| list.iter().map(|p| Arc::new(resolve(p, theme))).collect())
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
