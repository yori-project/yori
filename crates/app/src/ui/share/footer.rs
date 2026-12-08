//! The Share dialog's footer line, broken into lines with its link to the
//! session's history. Its own module as the line the automation socket
//! clicks by its label.

use crate::ui::text::{Face, Fonts};

/// The footer's link's label: what the automation socket clicks.
pub const HISTORY_LINK: &str = "Open the session's history";

/// The board's footer line, broken into lines at most `width` wide: each
/// line's pieces, with the trailing space each has, and whether it is the
/// link ("session's history"). A piece wider than a line is never cut.
pub(super) fn footer_lines(fonts: &mut Fonts, size: f32, width: f32) -> Vec<Vec<(String, bool)>> {
    const BEFORE: &str = "Only one person drives at a time. Everyone else watches until control is handed over. Who \
                          drove, and when, is kept in the";
    let mut pieces: Vec<(String, bool)> = BEFORE.split(' ').map(|w| (format!("{w} "), false)).collect();
    pieces.push(("session's ".into(), true));
    pieces.push(("history".into(), true));
    pieces.push((".".into(), false));
    let mut lines: Vec<Vec<(String, bool)>> = vec![Vec::new()];
    let mut used = 0.0;
    for (piece, link) in pieces {
        let w = fonts.measure(Face::Ui, size, piece.trim_end());
        let line = lines.last_mut().expect("one line at least");
        // "." stays with the word before it.
        if used + w > width && !line.is_empty() && piece != "." {
            lines.push(Vec::new());
            used = 0.0;
        }
        used += fonts.measure(Face::Ui, size, &piece);
        lines.last_mut().expect("one line at least").push((piece, link));
    }
    lines
}
