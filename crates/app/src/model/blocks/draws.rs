//! What a node draws of its own.

/// What a node draws of its own, or says about how it is drawn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Draws {
    /// The sidebar's card is behind it.
    pub card: bool,
    /// A decorative background can conceal a terminal beneath a float.
    pub covers: bool,
    /// Over a column's first node, in order.
    pub head: Vec<HeadPiece>,
    /// How far down the column its head starts.
    pub head_level: f32,
    /// The side of it that can be dragged to size it.
    pub edge: Option<Side>,
    /// A list of machines leaves out their folders and pins.
    pub without_folders: bool,
    /// A list of agents has every one, not the window's alone.
    pub every_agent: bool,
    /// A `terminal` shows the one the person chose for it, not the agent
    /// picked.
    pub shows_chosen: bool,
}

/// A part of a column's head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadPiece {
    /// The logo and the name.
    Logo,
    /// The button that folds the column.
    Collapse,
}

/// A side of a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}
