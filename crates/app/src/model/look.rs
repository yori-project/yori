//! A node's backgrounds in each light, before theme names are resolved.
pub(crate) mod boxes;
pub(crate) mod colours;
pub(crate) mod fonts;
pub(crate) mod path;
pub(crate) mod resolve;

use super::theme::Scheme;
use colours::Colour;

/// Maximum work described by one background, gradient or layout.
pub(crate) const MAX_LAYERS: usize = 64;
pub(crate) const MAX_STOPS: usize = 64;
pub(crate) const MAX_VARIANTS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ByScheme<T> {
    pub dark: T,
    pub light: T,
}
impl<T> ByScheme<T> {
    pub fn in_scheme(&self, scheme: Scheme) -> &T {
        match scheme {
            Scheme::Dark => &self.dark,
            Scheme::Light => &self.light,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Look {
    pub fonts: fonts::Faces,
    pub theme: Option<crate::model::theme_choice::ThemeChoice>,
    pub colors: colours::assign::Changes,
    pub background: Option<Vec<Paint>>,
    pub panes: Option<Vec<Paint>>,
    pub program: Option<f32>,
    pub sizes: Vec<(String, f32)>,
    pub edges: boxes::Edges,
    pub pane_edges: boxes::Edges,
    pub focused_edges: boxes::Edges,
    pub focused: Option<Vec<Paint>>,
}

impl Look {
    pub fn images(&self) -> impl Iterator<Item = &Source> {
        self.background.iter().chain(&self.panes).chain(&self.focused).flatten().filter_map(|layer| match layer {
            Paint::Image(image) => Some(&image.source),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Paint<C = Colour> {
    Color(C),
    Image(Picture),
    Gradient(Gradient<C>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Picture {
    /// Byte offset of the image in the layout, shared by inherited copies.
    pub position: usize,
    pub plays: Plays,
    pub source: Source,
    pub fit: Fit,
    pub anchor: [f32; 2],
    pub scale: f32,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Plays {
    Always,
    Focused,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fit {
    Cover,
    Contain,
    Stretch,
    Tile,
    Center,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gradient<C> {
    pub shape: Shape,
    pub stops: Vec<(f32, C)>,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shape {
    Linear(f32),
    Radial { from: [f32; 2], radius: f32 },
}

/// Fitting and opacity share one upload. Blurring changes the decoded pixels.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub(crate) struct Source {
    pub path: String,
    blur_bits: u32,
}
impl Source {
    pub fn new(path: String, blur: f32) -> Self {
        Self { path, blur_bits: blur.abs().to_bits() }
    }
    pub fn blur(&self) -> f32 {
        f32::from_bits(self.blur_bits)
    }
}
