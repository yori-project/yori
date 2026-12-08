//! How every screen a pane makes is set up.

use super::super::settings::CursorStyle;
use yori_vt::{CursorShape, DefaultColors, Screen};

/// How every screen a pane makes is set up: the theme's colours
/// and the cursor's default shape and blink, with synchronized
/// output followed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenSetup {
    /// The pane's default colours and palette.
    pub colors: DefaultColors,
    /// The cursor's shape and whether it blinks, unless the program sets its own.
    pub cursor: Option<(CursorStyle, bool)>,
    /// Whether programs may write the clipboard (OSC 52; setting
    /// `clipboard_writes`). Reads are never answered.
    pub clipboard_writes: bool,
    /// What the pane's own libghostty-vt answers programs' queries with: the
    /// theme's scheme, the cell in pixels. The answers go to the program only
    /// while the pane drives.
    pub answers: Option<yori_vt::Answers>,
}

impl ScreenSetup {
    /// Set up `screen`.
    pub fn apply(&self, screen: &mut Screen) {
        // Both only fail on a screen already lost (it then draws blank).
        let _ = screen.set_render_holds(true);
        let _ = screen.set_default_colors(&self.colors);
        screen.set_clipboard_writes(self.clipboard_writes);
        // Programs' own notifications (OSC 9, OSC 777): every pane takes
        // them, driving or watching, so every app with the terminal hears.
        let _ = screen.set_notifications(true);
        screen.set_answers(self.answers.clone());
        if let Some((style, blink)) = self.cursor {
            // The default: shown until the program sets its own shape, and
            // what its reset (`CSI 0 q`) goes back to. A shape the program
            // set is left as it is.
            let shape = match style {
                CursorStyle::Block => CursorShape::Block,
                CursorStyle::Bar => CursorShape::Bar,
                CursorStyle::Underline => CursorShape::Underline,
            };
            let _ = screen.set_default_cursor(shape, blink);
        }
    }
}
