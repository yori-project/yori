//! A chat's entries as the panel shows them: in the client crate's order
//! (`session_chat::in_order`, the order `yori chat` prints), an entry told
//! again with the number of one told before in that one's place, and at
//! most [`MOST`] of them, the oldest let go first.

use yori_client::session_chat::{Entry, in_order};

/// The most entries a chat keeps in the app: the backlog an opening asks
/// for is as many (`Backlog::Last`), and the rest stays in the home's
/// kept chat, read whole by `yori chat`.
pub const MOST: usize = 1000;

/// A chat's entries, in the order shown.
#[derive(Debug, Default)]
pub(super) struct Entries {
    list: Vec<Entry>,
    let_go: bool,
}

impl Entries {
    /// Keep `entry`: in the place of the one with its number, if one was
    /// told, else among the rest, at its place.
    pub fn keep(&mut self, entry: Entry) {
        let same = entry.number().and_then(|n| self.list.iter().position(|e| e.number() == Some(n)));
        match same {
            Some(at) => self.list[at] = entry,
            None => self.list.push(entry),
        }
        in_order(&mut self.list);
        if self.list.len() > MOST {
            let over = self.list.len() - MOST;
            self.list.drain(..over);
            self.let_go = true;
        }
    }

    /// The entries, in the order shown.
    pub fn list(&self) -> &[Entry] {
        &self.list
    }

    /// Earlier entries were let go.
    pub fn let_go(&self) -> bool {
        self.let_go
    }
}
