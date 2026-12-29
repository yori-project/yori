//! A layout made into a file of the person's own, under a name they give.

use std::sync::Arc;

/// What of the layout a window shows goes into the new one's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Copying {
    /// What the window shows, all the person changed there written in it.
    AsShown,
    /// What its file says, whatever they changed.
    AsWritten,
}

/// A layout's file to write.
#[derive(Debug, Clone, PartialEq)]
pub struct NewFile {
    /// The layout's name.
    pub name: String,
    /// All of the file.
    pub text: String,
    /// What may be there already.
    pub over: Over,
}

/// The file a new one may take the place of.
#[derive(Debug, Clone, PartialEq)]
pub enum Over {
    /// None: one that is there stays, and nothing is written.
    Nothing,
    /// The one there, which the person was asked about: the one with this
    /// text, where it was read.
    Asked(Option<Arc<str>>),
}
