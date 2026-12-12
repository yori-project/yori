//! Stage all and Unstage all: the icons at the right of Not staged's and
//! Staged's headings, whether each is drawn, why one is dimmed, and the
//! paths it sends: every file the list shows as last read, never more.

use super::shown_path::shown_path;
use super::writes::written_paths;
use super::{List, View};
use yori_client::git::diff::FileDiff;
use yori_client::git::{Compare, List as ListOf, ListWrite, Listed, list_fits};

/// Stage all or Unstage all, as its heading draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllButton {
    /// Why it is dimmed, its tooltip's words; `None` while it can be clicked.
    pub dimmed: Option<String>,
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
    pub fn all_write(&self, list: List) -> Result<ListWrite, String> {
        let verb = if list == List::Unstaged { "stage" } else { "unstage" };
        if let Some(why) = &self.unreachable {
            return Err(why.clone());
        }
        if self.compare != Compare::Uncommitted {
            return Err(format!("show Uncommitted to {verb} all"));
        }
        let read = self.read.as_ref().ok_or("the changes haven't been read yet")?;
        let paths = self.all_paths(list, verb, read.cut())?;
        Ok(if list == List::Unstaged { read.stage_list(paths) } else { read.unstage_list(paths) })
    }

    /// Every path `list` lists, as each file's checkbox would write it, or why they can't
    /// go in one change: none, the read was `cut`, a repository of its
    /// own listed to stage, too many for one exec.
    fn all_paths(&self, list: List, verb: &str, cut: bool) -> Result<Vec<String>, String> {
        let files = self.files(list);
        if files.is_empty() {
            return Err(format!("there's nothing to {verb}"));
        }
        if cut {
            return Err(format!("Not every change is listed: {verb} them in a terminal"));
        }
        if list == List::Unstaged
            && let Some(inner) = files.iter().find(|f| is_own_repository(f))
        {
            return Err(own_repository(inner));
        }
        let paths: Vec<String> = files.iter().flat_map(|f| written_paths(list, f)).collect();
        if !list_fits(&paths) {
            return Err(format!("Too many files to {verb} at once: {verb} them in a terminal"));
        }
        Ok(paths)
    }
}

/// What the view's own line says once `write`'s files were staged or
/// unstaged: the files passed over as gone since the read, and those whose
/// names aren't UTF-8, which were never sent; nothing when there were none.
pub fn listed_said(write: &ListWrite, listed: Listed) -> String {
    let verb = match write.list() {
        ListOf::Stage => "stage",
        ListOf::Unstage => "unstage",
    };
    let gone = match listed.gone {
        0 => None,
        1 => Some("1 listed file was gone: read again".to_string()),
        n => Some(format!("{n} listed files were gone: read again")),
    };
    let unnamed = match listed.unnamed {
        0 => None,
        1 => Some(format!("1 listed file's name isn't UTF-8: {verb} it in a terminal")),
        n => Some(format!("{n} listed files' names aren't UTF-8: {verb} them in a terminal")),
    };
    gone.into_iter().chain(unnamed).collect::<Vec<_>>().join("; ")
}

/// Whether `file` is a folder git lists alone, its path ending in `/`: a
/// repository of its own inside this one, which `git add` would record as
/// a bare pointer to it.
pub(super) fn is_own_repository(file: &FileDiff) -> bool {
    file.path.ends_with('/')
}

/// Why `file`, a repository of its own, isn't staged from the view.
pub(super) fn own_repository(file: &FileDiff) -> String {
    let name = shown_path(file.path.trim_end_matches('/'));
    format!("{name} is a repository of its own: add it in a terminal")
}

#[cfg(test)]
mod tests;
