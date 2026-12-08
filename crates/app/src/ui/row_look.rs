//! How a sidebar row looks: its fill's corners, how far its icon and
//! words sit in from the fill, and its colours while it is current.

use crate::model::theme::UiColours;

/// A row's rounded fill, hovered or current.
pub(super) const RADIUS: f32 = 10.0;
/// From a row's fill to its icon or words.
pub(super) const INSET: f32 = 6.0;

/// The colours a machine's row draws in: the theme's, or, while the row
/// is current (its pane has the focus), the current ones, so its fill,
/// text, icons and the rings around its avatars all follow `current`.
pub(super) fn colours(ui: &UiColours, current: bool) -> UiColours {
    if !current {
        return ui.clone();
    }
    UiColours {
        selected: ui.current,
        window: ui.current,
        text: ui.current_text,
        secondary: ui.current_text,
        label: ui.current_label,
        muted: ui.current_label,
        ..ui.clone()
    }
}
