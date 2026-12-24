//! Opening a language file of the person's to be edited.

use super::Workspace;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use std::path::{Path, PathBuf};

impl Workspace {
    /// Open `file`, which is on this machine, in the person's editor; what
    /// stops it is said in the footer.
    pub fn open_language_file(&mut self, file: Result<PathBuf, Said>) {
        let opened = file.and_then(|file| {
            let at = |why| refusals::file_is_at(why, Theirs::path(file.display().to_string())).into();
            self.open_here(&file).map_err(at)
        });
        if let Err(why) = opened {
            self.say(why);
        }
    }

    /// Open `file` in the editor chosen, else in the catalog's first if it is
    /// known to be installed.
    fn open_here(&mut self, file: &Path) -> Result<(), Said> {
        let local = self.machines.local_id().clone();
        if self.editor.is_none() && self.pin_editor(&local).is_none() {
            return Err(refusals::no_editor_here().into());
        }
        self.open_in_editor(&local, vec![file.to_path_buf()])
    }
}

#[cfg(test)]
mod tests;
