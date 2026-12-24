//! A tint's colour in the theme that applies.

use super::Tint;
use crate::model::theme::{Rgba, UiColours};

impl Tint {
    /// Its colour in `ui`.
    pub fn colour(self, ui: &UiColours) -> Rgba {
        match self {
            Tint::Lime => ui.accent,
            Tint::Blue => ui.blue,
            Tint::Purple => ui.purple,
            Tint::Amber => ui.warning,
            Tint::Coral => ui.needs_you,
            Tint::Green => ui.running,
            Tint::Neutral => ui.secondary,
        }
    }
}
