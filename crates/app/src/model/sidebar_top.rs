//! Where a column's rows start under its head: under the logo, whose top is
//! level with the panes' cards in Yori's own layout, and clear of the window's
//! own buttons.

use super::blocks::Place;
use super::layout::Rect;
use super::workspace::{WindowState, Workspace};

/// The logo's row above the rows: its 32 px mark and 12 px under it.
pub const LOGO_ROW: f32 = 32.0 + 12.0;
/// The room kept between the window's own buttons (macOS's) and what is
/// under them.
pub const UNDER_WINDOW_BUTTONS: f32 = 8.0;
/// The lowest the rows go for the window's buttons: buttons measured
/// further down than a title bar could be are a mismeasure, not a reason
/// to push the list down the window.
pub const ROWS_TOP_MOST: f32 = 88.0 + LOGO_ROW;

/// The part of `window` nothing is drawn in for its own buttons, as
/// measured, and never past [`ROWS_TOP_MOST`]: from its top left corner.
pub fn buttons_room(window: &WindowState) -> Option<Rect> {
    let buttons = window.window_buttons?;
    let height = (buttons.bottom() + UNDER_WINDOW_BUTTONS).ceil().min(ROWS_TOP_MOST - LOGO_ROW);
    Some(Rect::new(0.0, 0.0, buttons.right() + UNDER_WINDOW_BUTTONS, height))
}

/// How high the head of a column in `window` is: the logo's row under
/// `level`, or lower if the window's own buttons reach down past it.
pub fn head_height(window: &WindowState, level: f32) -> f32 {
    level.max(buttons_room(window).map_or(0.0, |room| room.h)) + LOGO_ROW
}

/// Where the rows of `column` in the current window start, or its icons while
/// it is folded.
pub fn rows_top(w: &Workspace, column: &Place) -> f32 {
    let top = column.spot.map_or(0.0, |spot| spot.slot.y);
    top + head_height(w.win(), column.draws.head_level)
}
