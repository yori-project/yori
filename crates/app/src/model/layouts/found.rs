//! What the config folder has of layouts: the name of each, and what the
//! files of those in use say.

use super::names::same;
use super::{Layout, Mistake, Wrong};
use std::sync::Arc;

/// The layouts of the config folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// Each one's name, as its folder has it, in order.
    pub names: Vec<String>,
    /// The file of each in use.
    pub files: Vec<FileRead>,
}

/// The file of a layout in use, as last read.
#[derive(Debug, Clone, PartialEq)]
pub struct FileRead {
    /// The name it is used by.
    pub name: String,
    /// The directory that supplied the accepted text, held across renames.
    pub(crate) folder: Option<Folder>,
    /// Its text, where it could be read.
    pub text: Option<Arc<str>>,
    /// What it says, or what is wrong with it.
    pub says: Result<Arc<Layout>, Mistake>,
}

/// A directory opened by the config reader. The same directory may be
/// reached by several layout names.
#[derive(Clone, Debug)]
pub(crate) enum Folder {
    Local { file: Arc<std::fs::File>, identity: (u64, u64) },
    Scene,
}
impl Folder {
    pub fn identity(&self) -> Option<(u64, u64)> {
        match self {
            Self::Local { identity, .. } => Some(*identity),
            Self::Scene => None,
        }
    }
}
impl PartialEq for Folder {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}
impl Eq for Folder {}
impl std::hash::Hash for Folder {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.identity().hash(state)
    }
}

impl Found {
    /// The name of the layout called `name`, as its folder has it.
    pub fn named(&self, name: &str) -> Option<&str> {
        self.names.iter().map(String::as_str).find(|found| same(found, name))
    }

    /// The file of the layout `name`, if it is in use.
    pub fn file(&self, name: &str) -> Option<&FileRead> {
        self.files.iter().find(|file| same(&file.name, name))
    }

    /// `names` are in use from now on, and no others. One that wasn't is as
    /// if it were gone until the folder is read again.
    pub fn use_only(&mut self, names: Vec<String>) {
        let unread = |name| FileRead { name, folder: None, text: None, says: Err(Wrong::gone().into()) };
        let file = |name: String| self.file(&name).cloned().unwrap_or_else(|| unread(name));
        let mut files = Vec::new();
        for name in names {
            if !files.iter().any(|old: &FileRead| same(&old.name, &name)) {
                files.push(file(name));
            }
        }
        self.files = files;
    }
}
