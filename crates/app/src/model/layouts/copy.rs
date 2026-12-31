//! A layout made into a file of the person's own, under a name they give.

use std::sync::Arc;

/// What of the layout a window shows goes into the new one's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Copying {
    /// What the window shows, all the person changed there written in it.
    AsShown,
    /// What its file says, whatever they changed.
    AsWritten,
    /// Duplicate the shipped file and open the copy in the window editor.
    ToEdit,
}

/// A request from one window, including its immutable source.
#[derive(Debug, Clone, PartialEq)]
pub struct NewFile {
    pub(crate) edit: Option<super::editor::Edit>,
    /// Unique in this app across windows and queue failures.
    pub id: u64,
    /// The open directory that supplied the accepted asset references.
    pub(crate) source: Option<super::Folder>,
    /// The validated directory spelling.
    pub name: super::names::LayoutName,
    /// Source bytes from the last good layout.
    pub text: Arc<str>,
    /// Changes to include. Empty for Duplicate.
    pub changes: Arc<[super::Changed]>,
    /// The destination the person agreed to replace, if any.
    pub over: Over,
}

/// Consent is specific to the complete, readable file.
#[derive(Debug, Clone, PartialEq)]
pub enum Over {
    /// Create only when absent. Return a snapshot if present.
    Inspect,
    /// The exact text read before the prompt.
    Asked(Arc<str>),
}

/// A config-thread response to one save operation.
#[derive(Debug, Clone, PartialEq)]
pub enum CopyResult {
    /// No write yet. Ask whether to replace these bytes.
    Confirm(Arc<str>),
    /// The verified layout was installed and listed.
    Written(super::Prepared),
    /// The file was installed outside the list of discoverable names.
    Unlisted,
}
