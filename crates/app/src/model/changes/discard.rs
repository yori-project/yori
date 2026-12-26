//! Discard: which Not staged file or hunk shows its icon, the words of
//! its button and question, and what its answer says. Whether one is
//! offered is the client crate's answer from the read, never decided here.

use super::shown_path::shown_path;
use super::writes::Made;
use super::{List, View};
use crate::language::messages::{changes, commands, refusals};
use crate::language::{Message, Said, Theirs};
use yori_client::git::{Discard, DiscardKind, NotDiscarded, NotOffered};

/// A Not staged file's discard, as its row's icon shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What it does: its label and its icon.
    pub kind: DiscardKind,
    /// It asks first (all but Restore file).
    pub asks: bool,
    /// Why it is dimmed, its tooltip's words; `None` while it can be clicked.
    pub dimmed: Option<Said>,
}

impl View {
    /// What `path`'s row in Not staged offers, if the read offers its
    /// discard: dimmed while the machine can't be reached.
    pub fn offer(&self, path: &str) -> Option<Offer> {
        let discard = self.read.as_ref()?.discard_file(path).ok()?;
        Some(Offer { kind: discard.kind(), asks: question(&discard).is_some(), dimmed: self.unreachable.clone() })
    }

    /// Whether hunk `index` (from 0) of `path` in Not staged shows Discard hunk.
    pub fn hunk_offered(&self, path: &str, index: usize) -> bool {
        self.read.as_ref().is_some_and(|r| r.discard_hunk(path, index).is_ok())
    }

    /// The discard of `path`'s not-staged changes, or why not.
    pub fn file_discard(&self, path: &str) -> Result<Discard, Said> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        let read = self.read.as_ref().ok_or_else(refusals::changes_unread)?;
        read.discard_file(path).map_err(|n| not_offered(n, path, None))
    }

    /// The discard of hunk `index` (from 0) of `path`'s not-staged diff, or
    /// why not: refused, too, until the last change's read is in.
    pub fn hunk_discard(&self, path: &str, index: usize) -> Result<Discard, Said> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        self.hunk_ready()?;
        let read = self.read.as_ref().ok_or_else(refusals::changes_unread)?;
        read.discard_hunk(path, index).map_err(|n| not_offered(n, path, Some(index)))
    }

    /// Whether `discard`, asked about, may join the queue now it is
    /// answered: a hunk's only while no change runs and the last one's read
    /// is in, as when it was asked (its patch is checked against that read).
    pub fn discard_ready(&self, discard: &Discard) -> Result<(), Said> {
        match discard.kind() {
            DiscardKind::Hunk => self.hunk_ready(),
            DiscardKind::Changes | DiscardKind::Delete | DiscardKind::Restore => Ok(()),
        }
    }

    /// The discard the git menu's Discard row and a bare
    /// `changes.discard-file` make: of the file shown, or why not, the
    /// machine's reach before the file.
    pub fn shown_discard(&self) -> Result<Discard, Said> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        self.file_discard(&self.shown_not_staged()?)
    }

    /// The file shown, if it is in Not staged.
    pub fn shown_not_staged(&self) -> Result<String, Said> {
        match &self.selected {
            Some((List::Unstaged, path)) => Ok(path.clone()),
            _ => Err(refusals::select_not_staged().into()),
        }
    }
}

/// What a discard of `kind` says on its button, its icon's tooltip and
/// its question's confirm.
pub fn label(kind: DiscardKind) -> Message {
    match kind {
        DiscardKind::Changes => changes::discard_changes(),
        DiscardKind::Delete => changes::delete_file(),
        DiscardKind::Restore => changes::restore_file(),
        DiscardKind::Hunk => commands::discard_hunk(),
    }
}

/// The question asked before `discard`, every time; `None` for Restore
/// file, which throws nothing away.
pub fn question(discard: &Discard) -> Option<Message> {
    let path = Theirs::path(shown_path(discard.path()));
    match discard.kind() {
        DiscardKind::Changes => Some(changes::discard_question(path)),
        DiscardKind::Delete => Some(changes::delete_question(path)),
        DiscardKind::Hunk => Some(changes::discard_hunk_question(path)),
        DiscardKind::Restore => None,
    }
}

/// What the view's own line says once `discard` came back: nothing when it
/// was made; else why not, the file named.
pub fn discard_said(discard: &Discard, result: Result<Result<(), NotDiscarded>, Said>) -> Result<Made, Said> {
    let path = Theirs::path(shown_path(discard.path()));
    match result {
        Ok(Ok(())) => Ok(Made::Whole),
        Ok(Err(NotDiscarded::Changed)) => Err(changes::changed_since(path).into()),
        Ok(Err(NotDiscarded::NotRoundTrip)) => Err(changes::not_round_trip().into()),
        Ok(Err(NotDiscarded::Kept { copy, why })) => {
            Err(changes::kept(path, Theirs::path(shown_path(&copy)), Theirs::error(why)).into())
        }
        Err(why) => Err(changes::cant_discard(path, why).into()),
    }
}

/// Why the read doesn't offer `path`'s discard (`hunk`: of that hunk, from 0).
fn not_offered(why: NotOffered, path: &str, hunk: Option<usize>) -> Said {
    use NotOffered::*;
    // A repository of its own is listed as its folder, `inner/`: named as `inner`.
    let name = Theirs::path(shown_path(path.trim_end_matches('/')));
    match why {
        NoSuchHunk => refusals::no_such_hunk(name, Theirs::number(hunk.map_or(0, |n| n + 1))).into(),
        NotListed | Conflict | NestedRepository | IntentToAdd | NotReadWhole | TooBig | NotChecked | NotAFile => {
            about_the_file(why, name).into()
        }
        NotUncommitted | Submodule | Renamed | NotUtf8 | NotModified | HunkTooBig => about_its_kind(why).into(),
    }
}

/// Why `name`'s discard isn't offered, for the reasons that name the file.
fn about_the_file(why: NotOffered, name: Theirs) -> Message {
    match why {
        NotOffered::NotListed => refusals::file_not_listed(name),
        NotOffered::Conflict => refusals::file_conflict(name),
        NotOffered::NestedRepository => refusals::own_repository(name),
        NotOffered::IntentToAdd => refusals::marked_to_add(name),
        NotOffered::NotReadWhole => refusals::not_read_whole(name),
        NotOffered::TooBig => refusals::too_big_to_check(name),
        NotOffered::NotChecked => refusals::file_unchecked(name),
        NotOffered::NotAFile => refusals::not_a_file(name),
        _ => unreachable!("{why:?} doesn't name the file: `not_offered` words it"),
    }
}

/// Why a discard isn't offered, for the reasons that are the file's kind.
fn about_its_kind(why: NotOffered) -> Message {
    match why {
        NotOffered::NotUncommitted => refusals::show_uncommitted(),
        NotOffered::Submodule => refusals::submodule_inside(),
        NotOffered::Renamed => refusals::rename_discard(),
        NotOffered::NotUtf8 => refusals::name_not_utf8(),
        NotOffered::NotModified => refusals::only_text_hunks(),
        NotOffered::HunkTooBig => refusals::hunk_too_big(),
        _ => unreachable!("{why:?} names the file or the hunk: `not_offered` words it"),
    }
}

#[cfg(test)]
mod tests;
