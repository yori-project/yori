//! Discard: which Not staged file or hunk shows its icon, the words of
//! its button and question, and what its answer says. Whether one is
//! offered is the client crate's answer from the read, never decided here.

use super::shown_path::shown_path;
use super::{List, View};
use yori_client::git::{Discard, DiscardKind, NotDiscarded, NotOffered};

/// A Not staged file's discard, as its row's icon shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What it does: its label and its icon.
    pub kind: DiscardKind,
    /// It asks first (all but Restore file).
    pub asks: bool,
    /// Why it is dimmed, its tooltip's words; `None` while it can be clicked.
    pub dimmed: Option<String>,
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
    pub fn file_discard(&self, path: &str) -> Result<Discard, String> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        let read = self.read.as_ref().ok_or("the changes haven't been read yet")?;
        read.discard_file(path).map_err(|n| not_offered(n, path, None))
    }

    /// The discard of hunk `index` (from 0) of `path`'s not-staged diff, or
    /// why not: refused, too, until the last change's read is in.
    pub fn hunk_discard(&self, path: &str, index: usize) -> Result<Discard, String> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        self.hunk_ready("discard")?;
        let read = self.read.as_ref().ok_or("the changes haven't been read yet")?;
        read.discard_hunk(path, index).map_err(|n| not_offered(n, path, Some(index)))
    }

    /// Whether `discard`, asked about, may join the queue now it is
    /// answered: a hunk's only while no change runs and the last one's read
    /// is in, as when it was asked (its patch is checked against that read).
    pub fn discard_ready(&self, discard: &Discard) -> Result<(), String> {
        match discard.kind() {
            DiscardKind::Hunk => self.hunk_ready("discard"),
            DiscardKind::Changes | DiscardKind::Delete | DiscardKind::Restore => Ok(()),
        }
    }

    /// The discard the git menu's Discard row and a bare
    /// `changes.discard-file` make: of the file shown, or why not, the
    /// machine's reach before the file.
    pub fn shown_discard(&self) -> Result<Discard, String> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        self.file_discard(&self.shown_not_staged()?)
    }

    /// The file shown, if it is in Not staged.
    pub fn shown_not_staged(&self) -> Result<String, String> {
        match &self.selected {
            Some((List::Unstaged, path)) => Ok(path.clone()),
            _ => Err("select a file in Not staged first".into()),
        }
    }
}

/// What a discard of `kind` says on its button, its icon's tooltip and
/// its question's confirm.
pub fn label(kind: DiscardKind) -> &'static str {
    match kind {
        DiscardKind::Changes => "Discard changes",
        DiscardKind::Delete => "Delete file",
        DiscardKind::Restore => "Restore file",
        DiscardKind::Hunk => "Discard hunk",
    }
}

/// The question asked before `discard`, every time; `None` for Restore
/// file, which throws nothing away.
pub fn question(discard: &Discard) -> Option<String> {
    let path = shown_path(discard.path());
    match discard.kind() {
        DiscardKind::Changes => Some(format!("Discard the changes to {path}? This can't be undone.")),
        DiscardKind::Delete => Some(format!("Delete {path}? It was never committed, so this can't be undone.")),
        DiscardKind::Hunk => Some(format!("Discard this hunk of {path}? This can't be undone.")),
        DiscardKind::Restore => None,
    }
}

/// What the view's own line says once `discard` came back: nothing when it
/// was made; else why not, the file named.
pub fn discard_said(discard: &Discard, result: Result<Result<(), NotDiscarded>, String>) -> Result<String, String> {
    let path = shown_path(discard.path());
    match result {
        Ok(Ok(())) => Ok(String::new()),
        Ok(Err(NotDiscarded::Changed)) => Err(format!("{path} changed since it was read: read again")),
        Ok(Err(NotDiscarded::NotRoundTrip)) => {
            Err("its line endings or filter don't give its bytes back: discard the whole file".into())
        }
        Ok(Err(NotDiscarded::Kept { copy, why })) => {
            Err(format!("{path} couldn't be written; your version was kept as {}: {why}", shown_path(&copy)))
        }
        Err(why) => Err(format!("couldn't discard {path}: {why}")),
    }
}

/// Why the read doesn't offer `path`'s discard (`hunk`: of that hunk, from 0).
fn not_offered(why: NotOffered, path: &str, hunk: Option<usize>) -> String {
    use NotOffered::*;
    // A repository of its own is listed as its folder, `inner/`: named as `inner`.
    let name = shown_path(path.trim_end_matches('/'));
    match why {
        NoSuchHunk => format!("{name} has no hunk {}", hunk.map_or(0, |n| n + 1)),
        NotListed | Conflict | NestedRepository | IntentToAdd | NotReadWhole | TooBig | NotChecked | NotAFile => {
            about_the_file(why, &name)
        }
        NotUncommitted | Submodule | Renamed | NotUtf8 | NotModified | HunkTooBig => about_its_kind(why).into(),
    }
}

/// Why `name`'s discard isn't offered, for the reasons that name the file.
fn about_the_file(why: NotOffered, name: &str) -> String {
    match why {
        NotOffered::NotListed => format!("{name} isn't listed in Not staged"),
        NotOffered::Conflict => format!("{name} is a conflict: resolve it instead"),
        NotOffered::NestedRepository => format!("{name} is a repository of its own: discard its changes in a terminal"),
        NotOffered::IntentToAdd => format!("{name} is marked to be added: unstage it first"),
        NotOffered::NotReadWhole => format!("{name} wasn't read whole: discard it in a terminal"),
        NotOffered::TooBig => format!("{name} is too big to check: discard it in a terminal"),
        NotOffered::NotChecked => format!("{name} couldn't be checked: read again"),
        NotOffered::NotAFile => format!("{name} isn't a file"),
        _ => unreachable!("{why:?} doesn't name the file: `not_offered` words it"),
    }
}

/// Why a discard isn't offered, for the reasons that are the file's kind.
fn about_its_kind(why: NotOffered) -> &'static str {
    match why {
        NotOffered::NotUncommitted => "show Uncommitted to discard",
        NotOffered::Submodule => "a submodule's changes are discarded inside it",
        NotOffered::Renamed => "a rename is discarded in a terminal",
        NotOffered::NotUtf8 => "its name isn't UTF-8: discard it in a terminal",
        NotOffered::NotModified => "only a changed text file's hunks are discarded one by one",
        NotOffered::HunkTooBig => "that hunk is too big to discard on its own: discard the file",
        _ => unreachable!("{why:?} names the file or the hunk: `not_offered` words it"),
    }
}

#[cfg(test)]
mod tests;
