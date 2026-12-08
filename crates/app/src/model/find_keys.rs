//! Find's keys: ⌘F and ⌘G (Ctrl+Shift+F and G off the
//! Mac) are one key each wherever find works. The key bound to a find
//! command runs the find of what has the focus: the viewer's in a viewer
//! or a changes view, the terminal's on a terminal pane; anywhere else it
//! is no command, and its keys are a program's as before.

use super::commands::Command;

/// What has the focus, as find's keys see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindPlace {
    /// A viewer or a changes view.
    Viewer,
    /// A terminal pane, and whether its find field is open: closed, only
    /// ⌘F is find's, so ⌘G stays its program's.
    Terminal {
        /// Its find field is open.
        finding: bool,
    },
}

/// The command a key bound to `bound` runs where the focus is, `place`
/// (none: nowhere find works): `bound` itself unless it is a find
/// command.
pub fn find_command(bound: Command, place: Option<FindPlace>) -> Option<Command> {
    use Command::{TerminalFind, TerminalFindNext, TerminalFindPrevious, ViewerFind, ViewerFindNext};
    if !matches!(bound, ViewerFind | ViewerFindNext | TerminalFind | TerminalFindNext | TerminalFindPrevious) {
        return Some(bound);
    }
    match (place?, bound) {
        (FindPlace::Viewer, ViewerFind | TerminalFind) => Some(ViewerFind),
        (FindPlace::Viewer, ViewerFindNext | TerminalFindNext) => Some(ViewerFindNext),
        (FindPlace::Terminal { .. }, ViewerFind | TerminalFind) => Some(TerminalFind),
        (FindPlace::Terminal { finding: true }, ViewerFindNext | TerminalFindNext) => Some(TerminalFindNext),
        (FindPlace::Terminal { finding: true }, TerminalFindPrevious) => Some(TerminalFindPrevious),
        _ => None,
    }
}

/// The find command that shares `command`'s key, in the other place:
/// the viewer's for the terminal's, and back.
pub fn same_key(command: Command) -> Option<Command> {
    match command {
        Command::ViewerFind => Some(Command::TerminalFind),
        Command::TerminalFind => Some(Command::ViewerFind),
        Command::ViewerFindNext => Some(Command::TerminalFindNext),
        Command::TerminalFindNext => Some(Command::ViewerFindNext),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TERMINAL: Option<FindPlace> = Some(FindPlace::Terminal { finding: false });
    const FINDING: Option<FindPlace> = Some(FindPlace::Terminal { finding: true });

    #[test]
    fn the_find_key_finds_in_what_has_the_focus() {
        for bound in [Command::ViewerFind, Command::TerminalFind] {
            assert_eq!(find_command(bound, Some(FindPlace::Viewer)), Some(Command::ViewerFind));
            assert_eq!(find_command(bound, TERMINAL), Some(Command::TerminalFind));
            assert_eq!(find_command(bound, None), None, "nowhere to find: the key is a program's");
        }
        assert_eq!(find_command(Command::TerminalFindNext, Some(FindPlace::Viewer)), Some(Command::ViewerFindNext));
        assert_eq!(find_command(Command::NewTab, None), Some(Command::NewTab));
    }

    #[test]
    fn next_and_previous_are_a_terminals_only_while_its_field_is_open() {
        assert_eq!(find_command(Command::TerminalFindNext, TERMINAL), None);
        assert_eq!(find_command(Command::ViewerFindNext, FINDING), Some(Command::TerminalFindNext));
        assert_eq!(find_command(Command::TerminalFindPrevious, FINDING), Some(Command::TerminalFindPrevious));
        assert_eq!(find_command(Command::TerminalFindPrevious, TERMINAL), None);
        assert_eq!(find_command(Command::TerminalFindPrevious, Some(FindPlace::Viewer)), None);
    }
}
