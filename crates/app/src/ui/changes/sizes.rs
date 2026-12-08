//! The changes view's sizes.

use crate::ui::scene::Look;

/// Sizes from the board, scaled with the UI's base size (13 px there).
pub(in crate::ui) struct Sizes {
    pub(in crate::ui) base: f32,
    pub(in crate::ui) small: f32,
    pub(in crate::ui) label: f32,
    pub(in crate::ui) mono: f32,
    pub(in crate::ui) mono_small: f32,
    pub(in crate::ui) line: f32,
}

impl Sizes {
    pub(in crate::ui) fn of(look: &Look) -> Sizes {
        let k = look.ui_size / 13.0;
        Sizes {
            base: look.ui_size,
            small: 12.0 * k,
            label: 11.0 * k,
            mono: 12.5 * k,
            mono_small: 11.0 * k,
            line: (12.5 * k * 1.6).round(),
        }
    }
}
