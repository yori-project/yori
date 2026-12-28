//! Where the sidebar's rows start: under the logo, whose top is level
//! with the panes' cards, and clear of the window's own buttons.

use super::blocks::{PANES, Places};
use super::workspace::Workspace;

/// The logo's row above the rows: its 32 px mark and 12 px under it.
pub const LOGO_ROW: f32 = 32.0 + 12.0;
/// The room kept between the window's own buttons (macOS's) and the
/// logo under them.
pub const UNDER_WINDOW_BUTTONS: f32 = 8.0;
/// The lowest the rows go for the window's buttons: buttons measured
/// further down than a title bar could be are a mismeasure, not a reason
/// to push the list down the window.
pub const ROWS_TOP_MOST: f32 = 88.0 + LOGO_ROW;

/// Where the sidebar's rows (and the rail's icons) start in `w`, whose blocks
/// are at `places`: under the logo, whose top is level with the panes'
/// cards (wherever the theme puts them), or lower if the window's own buttons, as measured,
/// reach down past it (nothing drawn under them), never
/// past [`ROWS_TOP_MOST`].
pub fn rows_top(w: &Workspace, places: &Places) -> f32 {
    let panes = places.spot(PANES).map_or(0.0, |panes| panes.content.y);
    let under_buttons = w.win().window_buttons.map_or(0.0, |b| (b.bottom() + UNDER_WINDOW_BUTTONS).ceil());
    panes.max(under_buttons.min(ROWS_TOP_MOST - LOGO_ROW)) + LOGO_ROW
}
