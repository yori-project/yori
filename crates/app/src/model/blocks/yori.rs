//! The numbers of Yori's own tree that the app goes by too, and those a tree
//! takes from the look.

#[cfg(test)]
mod built;

#[cfg(test)]
pub use built::{mirrored, yori};

/// The sidebar's width range.
pub const SIDEBAR_MIN: f32 = 200.0;
/// See [`SIDEBAR_MIN`].
pub const SIDEBAR_MAX: f32 = 400.0;
/// The sidebar's width at first.
pub const SIDEBAR_DEFAULT: f32 = 260.0;
/// The rail's chips' width.
pub const RAIL_CONTENT: f32 = 36.0;
/// The extension's width, the gap before it included.
pub const EXTENSION_WIDTH: f32 = 394.0;

/// The look's numbers the tree needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookNumbers {
    /// Between the cards, and from the window's edges to them.
    pub inset: f32,
    /// Between panes, and what is beside them.
    pub gap: f32,
    /// The tab strip's height.
    pub strip: f32,
}

impl Default for LookNumbers {
    /// As the shipped themes.
    fn default() -> LookNumbers {
        LookNumbers { inset: 10.0, gap: 10.0, strip: 36.0 }
    }
}
