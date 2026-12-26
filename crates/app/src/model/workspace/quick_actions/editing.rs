//! Editing the quick actions in Settings: what is listed and shown there, what
//! the person does to them, and each edit written and undone.

mod deleting;
mod library;
mod op;
mod panel;
mod preview;
mod row_menu;
pub(in crate::model::workspace) mod snippet_id;
#[cfg(test)]
mod tests;
pub(super) mod writing;

pub use library::{LibraryRow, QuickItem};
pub use op::QuickOp;
pub use panel::QuickPanel;
pub use row_menu::{MenuItem, MenuOf, RowCommand, RowMenu};
