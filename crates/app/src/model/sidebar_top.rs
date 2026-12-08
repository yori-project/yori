//! Where the sidebar's rows start: under the logo, whose top is level
//! with the panes' cards, and clear of the window's own buttons.

use super::workspace::Workspace;

/// Where the panes' cards start when the window hasn't been measured
/// yet: the content area's 8 px, the 30 px strip and 6 px.
pub const PANES_TOP: f32 = 8.0 + 30.0 + 6.0;
/// The logo's row above the rows: its 32 px mark and 12 px under it.
pub const LOGO_ROW: f32 = 32.0 + 12.0;
/// Where the sidebar's scrolled rows start in a window not yet measured:
/// under the logo, whose top is level with the panes' cards.
pub const ROWS_TOP: f32 = PANES_TOP + LOGO_ROW;
/// The room kept between the window's own buttons (macOS's) and the
/// logo under them.
pub const UNDER_WINDOW_BUTTONS: f32 = 8.0;
/// The lowest the rows go for the window's buttons: buttons measured
/// further down than a title bar could be are a mismeasure, not a reason
/// to push the list down the window.
pub const ROWS_TOP_MOST: f32 = 2.0 * PANES_TOP + LOGO_ROW;

/// Where the sidebar's rows (and the rail's icons) start in `w`: under
/// the logo, whose top is level with the panes' cards (wherever the
/// theme puts them), or lower if the window's own buttons, as measured,
/// reach down past it (nothing drawn under them), never
/// past [`ROWS_TOP_MOST`].
pub fn rows_top(w: &Workspace) -> f32 {
    let panes = w.win().geometry.map_or(PANES_TOP, |g| g.pane_area.y);
    let under_buttons = w.win().window_buttons.map_or(0.0, |b| (b.bottom() + UNDER_WINDOW_BUTTONS).ceil());
    panes.max(under_buttons.min(ROWS_TOP_MOST - LOGO_ROW)) + LOGO_ROW
}
