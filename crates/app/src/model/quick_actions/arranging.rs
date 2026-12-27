//! The quick actions' lists arranged: where an entry can go and why not, each
//! step of one by the keys, and the edits that can be undone.

mod arrange;
mod history;
mod refusal;
mod stepping;

pub use arrange::{Landing, Lifted, NEW_GROUP, RowAt, Slot};
pub use history::{History, Step};
pub use refusal::Refusal;
pub use stepping::Way;
