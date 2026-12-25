//! What is opened by the system the app runs on, in the program its person
//! chose for it there.

/// Something the window has the system open, never the client thread: a
/// harness build only counts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemOpen {
    /// The page at this address, in the default browser.
    Page(String),
    /// The text file at this path, in what the system opens text files with.
    TextFile(String),
}
