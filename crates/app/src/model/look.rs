//! The root's backgrounds in each light, before theme names are resolved.
pub(crate) mod colours;
pub(crate) mod path;
pub(crate) mod resolve;

use super::theme::Scheme;
use colours::Colour;

/// Maximum work described by one background, gradient or layout.
pub(crate) const MAX_LAYERS: usize = 64;
pub(crate) const MAX_STOPS: usize = 64;
pub(crate) const MAX_FILES: usize = 64;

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
    pub theme: Option<crate::model::theme_choice::ThemeChoice>,
    pub colors: colours::assign::Changes,
    pub background: Option<Vec<Paint>>,
    pub panes: Option<Vec<Paint>>,
    pub program: Option<f32>,
}

impl Look {
    pub fn images(&self) -> impl Iterator<Item = &str> {
        self.background.iter().chain(&self.panes).flatten().filter_map(|layer| match layer {
            Paint::Image(image) => Some(image.path.as_str()),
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
    pub path: String,
    pub fit: Fit,
    pub anchor: [f32; 2],
    pub scale: f32,
    pub opacity: f32,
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
