//! What the text of either file of the saved state says, or why this
//! version can't use it.

use super::stamp::Stamped;
use super::{KNOWS, ONE_WINDOW, PART_1, Saved, VERSION};
use crate::language::messages::config;
use crate::language::{Said, Theirs};
use crate::model::cache::tab::tab_in;
use yori_proto::keeping::{NotRead, OrUnknown, read_json};

/// Why this version can't use a file. It is left as it is and never
/// written over.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum NotUsable {
    /// The system didn't give it.
    NotRead(Theirs),
    /// It isn't one.
    Malformed(Said),
    /// A later release wrote it, and what that needs.
    Newer(Said),
}

/// The state in `text`.
pub(super) fn read(text: &str) -> Result<Stamped, NotUsable> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| NotUsable::Malformed(Theirs::error(e).into()))?;
    match value.get("version").and_then(|v| v.as_u64()) {
        Some(v) if [VERSION, ONE_WINDOW, PART_1].map(u64::from).contains(&v) => {}
        Some(v) if v > u64::from(VERSION) => return Err(NotUsable::Newer(config::version(Theirs::number(v)).into())),
        _ => return Err(NotUsable::Malformed(config::version_unknown().into())),
    }
    match read_json::<Stamped>(text, KNOWS) {
        Ok(read) => Ok(Stamped { saved: understood(without_others_tabs(read.saved), &value), ..read }),
        Err(NotRead::NeedsFeatures(needs)) => Err(NotUsable::Newer(Theirs::code(needs.lacking.join(", ")).into())),
        Err(NotRead::Malformed(e)) => Err(NotUsable::Malformed(Theirs::error(e).into())),
    }
}

/// `saved` with part 1's tabs only from a format 1 file: only format 1
/// kept tabs; format 2's would be another build's mistake.
fn without_others_tabs(mut saved: Saved) -> Saved {
    if saved.version != PART_1 {
        saved.tabs.clear();
        saved.active = 0;
    }
    saved
}

/// `saved`, read from the file `value`, with every tab of a session's
/// layout that this release can't turn into one of its own (an id or a
/// ratio it doesn't read) kept as the file has it, unshown, like one whose
/// kind it doesn't know.
fn understood(mut saved: Saved, value: &serde_json::Value) -> Saved {
    for (l, layout) in saved.layouts.iter_mut().enumerate() {
        for (t, tab) in layout.tabs.iter_mut().enumerate() {
            if let OrUnknown::Known(known) = tab
                && tab_in(known).is_none()
            {
                *tab = OrUnknown::Unknown(value["layouts"][l]["tabs"][t].clone());
            }
        }
    }
    saved
}
