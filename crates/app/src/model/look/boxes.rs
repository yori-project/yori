//! Box fields cascade separately. Keep colour references until the receiving
//! pane's theme is known, even if an outer node supplied the focused field.
use super::colours::Colour;
use crate::model::theme::{Rgba, Theme};

pub(crate) const MAX_SHADOWS: usize = 16;
pub(crate) const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-right", "bottom-left"];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edges<C = Colour> {
    pub border: Option<Border<C>>,
    pub corners: Option<[Option<f32>; 4]>,
    pub shadow: Option<Vec<Shadow<C>>>,
    pub blur: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Border<C> {
    pub width: f32,
    pub color: C,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shadow<C> {
    pub offset: [f32; 2],
    pub blur: f32,
    pub spread: f32,
    pub color: C,
}

impl Edges<Rgba> {
    pub fn from_nearest<'a>(mut path: impl Iterator<Item = &'a Edges> + Clone, theme: &mut Theme) -> Self {
        let border = path
            .clone()
            .find_map(|b| b.border.as_ref())
            .map(|b| Border { width: b.width, color: b.color.resolve(theme) });
        let shadow = path.clone().find_map(|b| b.shadow.as_ref()).map(|shadows| {
            shadows
                .iter()
                .map(|s| Shadow { offset: s.offset, blur: s.blur, spread: s.spread, color: s.color.resolve(theme) })
                .collect()
        });
        Self { border, shadow, corners: path.clone().find_map(|b| b.corners), blur: path.find_map(|b| b.blur) }
    }
    pub fn needs_paint(&self) -> bool {
        self.border.is_some()
            || self.corners.is_some()
            || self.shadow.as_ref().is_some_and(|v| !v.is_empty())
            || self.blur.unwrap_or_default() > 0.
    }
}

impl<C> Default for Edges<C> {
    fn default() -> Self {
        Self { border: None, corners: None, shadow: None, blur: None }
    }
}
