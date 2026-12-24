//! Stage all and Unstage all: the icons at the right of Not staged's and
//! Staged's headings, whether each is drawn, why one is dimmed, and the
//! paths it sends: every file the list shows as last read, never more.

use super::shown_path::shown_path;
use super::writes::Made;
use super::writes::written_paths;
use super::{List, View};
use crate::language::messages::{changes, refusals};
use crate::language::{Message, Said, Theirs};
use yori_client::git::diff::FileDiff;
use yori_client::git::{Compare, ListWrite, Listed, list_fits};

/// Stage all or Unstage all, as its heading draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllButton {
    /// Why it is dimmed, its tooltip's words; `None` while it can be clicked.
    pub dimmed: Option<Said>,
}

impl View {
    /// The icon at the right of `list`'s heading: Stage all on Not staged,
    /// Unstage all on Staged. `None` where none is drawn: another list, an
    /// empty one, or a compare other than Uncommitted.
    pub fn all_button(&self, list: List) -> Option<AllButton> {
        let drawn = self.compare == Compare::Uncommitted
            && matches!(list, List::Unstaged | List::Staged)
            && !self.files(list).is_empty();
        drawn.then(|| AllButton { dimmed: self.all_write(list).err() })
    }

    /// The change `list`'s icon makes: every path it lists, as each file's
    /// checkbox would write it, or why it can't, in this order: the machine can't be
    /// reached, another compare, an empty list, the read was cut, a
    /// repository of its own listed (Stage all), too many paths for one exec.
    pub fn all_write(&self, list: List) -> Result<ListWrite, Said> {
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        if self.compare != Compare::Uncommitted {
            return Err(refusals::show_uncommitted().into());
        }
        let read = self.read.as_ref().ok_or_else(refusals::changes_unread)?;
        let paths = self.all_paths(list, read.cut())?;
        Ok(if list == List::Unstaged { read.stage_list(paths) } else { read.unstage_list(paths) })
    }

    /// Every path `list` lists, as each file's checkbox would write it, or why they can't
    /// go in one change: none, the read was `cut`, a repository of its
    /// own listed to stage, too many for one exec.
    fn all_paths(&self, list: List, cut: bool) -> Result<Vec<String>, Said> {
        let files = self.files(list);
        if files.is_empty() {
            let nothing =
                if list == List::Unstaged { refusals::nothing_to_stage() } else { refusals::nothing_to_unstage() };
            return Err(nothing.into());
        }
        if cut {
            return Err(refusals::changes_cut().into());
        }
        if list == List::Unstaged
            && let Some(inner) = files.iter().find(|f| is_own_repository(f))
        {
            return Err(own_repository(inner).into());
        }
        let paths: Vec<String> = files.iter().flat_map(|f| written_paths(list, f)).collect();
        if !list_fits(&paths) {
            return Err(refusals::too_many_files().into());
        }
        Ok(paths)
    }
}

/// What staging or unstaging a list's files made: the files passed over as
/// gone since the read, and those whose names aren't UTF-8, which were never
/// sent, are said on the view's own line.
pub fn listed_said(listed: Listed) -> Made {
    let gone = (listed.gone > 0).then(|| changes::listed_gone(listed.gone as u64).into());
    let unnamed = (listed.unnamed > 0).then(|| changes::listed_unnamed(listed.unnamed as u64).into());
    Said::line(gone.into_iter().chain(unnamed)).map_or(Made::Whole, Made::InPart)
}

/// Whether `file` is a folder git lists alone, its path ending in `/`: a
/// repository of its own inside this one, which `git add` would record as
/// a bare pointer to it.
pub(super) fn is_own_repository(file: &FileDiff) -> bool {
    file.path.ends_with('/')
}

/// Why `file`, a repository of its own, isn't staged from the view.
pub(super) fn own_repository(file: &FileDiff) -> Message {
    refusals::own_repository(Theirs::path(shown_path(file.path.trim_end_matches('/'))))
}

#[cfg(test)]
mod tests;
