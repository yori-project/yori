//! The sidebar's quiet note above its footer (the
//! `PathOnCard` board): shown while this machine's daemon says direct
//! paths are off, because its networks can't be read. Its words are
//! the pack's (`machines.networks_unreadable`); this says whether it shows
//! and how much room the rows leave it.

use super::workspace::Workspace;
use crate::language::Said;
use crate::language::messages::machines;
use yori_client::DirectPaths;

/// A line of the note's 12 px text.
pub const LINE: f32 = 17.0;
/// The note's padding inside its border, top and bottom together (10 and
/// 11, the board's).
pub const PAD_Y: f32 = 21.0;
/// Room from its left edge to its words (its 10 px padding, the 14 px
/// mark and the 8 px between) and after them (10 px).
pub const INSET_X: f32 = 32.0 + 10.0;
/// Between the note and the footer under it.
pub const GAP: f32 = 8.0;

/// The note's text size, as the board draws it (the rows' heights here
/// are the board's too, whatever the interface's size).
const SIZE: f32 = 12.0;

/// A character's width, as a share of the text's size, taken generously
/// so the room left is never short of the lines the note wraps to.
const CHARACTER: f32 = 0.5;

/// The note's words, while it shows.
pub fn note(w: &Workspace) -> Option<Said> {
    match w.machines.direct_paths {
        DirectPaths::On => None,
        DirectPaths::OffNetworksUnreadable => Some(machines::networks_unreadable().into()),
    }
}

/// How far above the footer the rows stop for the note, in a sidebar
/// whose rows are `width` wide: none while it doesn't show; else its
/// lines, as many as its words wrap to at a generous character's width,
/// and a line to spare.
pub fn room(w: &Workspace, width: f32) -> f32 {
    let Some(words) = note(w) else { return 0.0 };
    let per_line = ((width - INSET_X) / (SIZE * CHARACTER)).max(1.0) as usize;
    let lines = wrapped_lines(w.languages.show(&words).text(), per_line) + 1;
    PAD_Y + lines as f32 * LINE + GAP
}

/// How many lines `words` wrap to at `per_line` characters, at spaces.
fn wrapped_lines(words: &str, per_line: usize) -> usize {
    let mut lines = 1;
    let mut used = 0;
    for word in words.split(' ') {
        let len = word.chars().count();
        if used > 0 && used + 1 + len > per_line {
            lines += 1;
            used = len;
        } else {
            used += if used > 0 { 1 + len } else { len };
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_at_spaces_to_the_characters_a_line_holds() {
        assert_eq!(wrapped_lines("one two three", 100), 1);
        assert_eq!(wrapped_lines("one two three", 7), 2);
        assert_eq!(wrapped_lines("one two three", 3), 3);
        assert_eq!(wrapped_lines("averyveryverylongword", 4), 1, "a word longer than a line is a line");
    }
}
