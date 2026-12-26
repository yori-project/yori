//! The files a machine's daemon didn't read, as its card in Settings →
//! Machines says them: one line each, in the client's words
//! (`yori_client::files_not_read_lines`, as `yori holders` says them), from
//! what the machine's client was last told (`Client::files_not_read`).
//! Nothing is worked out here: the daemon says which files and why.

use super::Told;
use crate::language::Said;
use crate::language::messages::machines;
use yori_client::{FilesNotRead, files_not_read_lines};

/// The lines a card shows of the files its daemon didn't read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesShown {
    /// As its daemon says them now.
    Now(Vec<String>),
    /// As it said them when last reached: it isn't now.
    AsLastSeen(Vec<String>),
}

/// What a card shows of `told`, the files its daemon didn't read: while
/// its machine is `reached`, as said now; otherwise as last said. Nothing
/// while not told, and nothing when it left no file alone and set none
/// aside.
pub fn shown(told: &Told<FilesNotRead>, reached: bool) -> Option<FilesShown> {
    let lines = files_not_read_lines(told.shown(reached)?);
    if lines.is_empty() {
        return None;
    }
    Some(if reached { FilesShown::Now(lines) } else { FilesShown::AsLastSeen(lines) })
}

/// What leads the files a daemon didn't read while its machine isn't
/// reached: "As last seen 3 min ago:", the time worded by the card's meta
/// line's own rule (`seen`, "seen 3 min ago"), or "As last seen:" when
/// that line gives none.
pub fn as_last_seen(seen: Option<Said>) -> Said {
    match seen {
        Some(seen) => machines::as_last_seen_ago(seen).into(),
        None => machines::as_last_seen().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yori_client::{FileLeftAlone, FileSetAside, LeftAlone};

    fn files() -> FilesNotRead {
        FilesNotRead {
            left_alone: vec![
                FileLeftAlone { kind: "sessions".into(), why: LeftAlone::NewerMajor(2) },
                FileLeftAlone { kind: "pins".into(), why: LeftAlone::Lacks(vec!["groups".into(), "colours".into()]) },
            ],
            set_aside: vec![
                FileSetAside { kind: "history".into(), copy: Some("/home/me/.yori/history.damaged".into()) },
                FileSetAside { kind: "chats".into(), copy: None },
            ],
        }
    }

    #[test]
    fn the_last_seen_heading_words_its_time_as_the_cards_meta_line_does() {
        let seen = crate::model::machines::seen(
            Some(std::time::UNIX_EPOCH),
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(180),
        );
        assert_eq!(as_last_seen(seen).in_english(), "As last seen 3 min ago:");
        assert_eq!(as_last_seen(None).in_english(), "As last seen:");
    }

    #[test]
    fn nothing_shows_while_not_told_or_with_no_file_and_the_last_told_shows_as_last_seen_once_unreached() {
        let at = std::time::UNIX_EPOCH;
        let none = || Some(FilesNotRead { left_alone: Vec::new(), set_aside: Vec::new() });
        let mut told = Told::default();
        assert_eq!(shown(&told, true), None, "not told: never \"none\"");
        assert_eq!(shown(&told, false), None);
        told.told(none(), at);
        assert_eq!(shown(&told, true), None, "told: none");
        told.told(Some(files()), at);
        assert_eq!(shown(&told, true), Some(FilesShown::Now(files_not_read_lines(&files()))));
        // The connection is lost: not told now, the last kept.
        told.told(None, at);
        assert_eq!(shown(&told, false), Some(FilesShown::AsLastSeen(files_not_read_lines(&files()))));
        // Reached again, not told yet: nothing, until it is.
        assert_eq!(shown(&told, true), None);
        told.told(none(), at);
        assert_eq!(shown(&told, true), None);
        assert_eq!(shown(&told, false), None, "the last told has none");
    }
}
