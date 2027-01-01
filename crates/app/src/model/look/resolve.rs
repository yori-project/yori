//! Resolve names once, when a theme or the layout changes.
use super::{Gradient, Look, Paint, boxes::Edges};
use crate::model::theme::{Rgba, Theme};
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Backgrounds {
    pub root: Option<Vec<Arc<Paint<Rgba>>>>,
    pub panes: Option<Vec<Arc<Paint<Rgba>>>>,
    pub program: f32,
    pub edges: Edges<Rgba>,
    pub pane_edges: Edges<Rgba>,
    pub focused_edges: Edges<Rgba>,
    pub focused: Option<Vec<Arc<Paint<Rgba>>>>,
}

impl Look {
    pub fn apply_sizes(&self, theme: &mut Theme) {
        for (name, value) in &self.sizes {
            theme.set_layout_value(name, toml::Value::Float(f64::from(*value)));
        }
    }

    pub fn resolve_node(&self, theme: &mut Theme) -> Backgrounds {
        Backgrounds {
            edges: Edges::from_nearest(std::iter::once(&self.edges), theme),
            root: layers(self.background.as_ref(), theme),
            ..Default::default()
        }
    }
}

impl Backgrounds {
    pub fn inherit<'a>(&mut self, mut path: impl Iterator<Item = &'a Look> + Clone, theme: &mut Theme) {
        self.panes = layers(path.clone().find_map(|l| l.panes.as_ref()), theme);
        self.focused = layers(path.clone().find_map(|l| l.focused.as_ref()), theme);
        let plain = path.clone().map(|l| &l.pane_edges);
        self.pane_edges = Edges::from_nearest(plain.clone(), theme);
        let focused = path.clone().map(|l| &l.focused_edges);
        self.focused_edges = Edges::from_nearest(focused.chain(plain), theme);
        self.program = path.find_map(|l| l.program).unwrap_or(1.);
    }

    /// A picture may be opaque. Input eligibility must not wait for decoding.
    pub fn covers(&self) -> bool {
        self.root.iter().flatten().any(|layer| match &**layer {
            Paint::Color(c) => c.a == 255,
            Paint::Gradient(g) => g.opacity == 1. && g.stops.iter().all(|(_, c)| c.a == 255),
            Paint::Image(image) => image.opacity == 1.,
        })
    }

    pub fn layers(&self) -> impl Iterator<Item = &Paint<Rgba>> {
        self.root.iter().chain(&self.panes).chain(&self.focused).flatten().map(Arc::as_ref)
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
