//! What became of keys typed into a pane that didn't reach its program.

use crate::language::Said;
use crate::language::messages::panes;

/// Why keys typed into a pane weren't taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    /// Its machine, not answering, has been given as many keys as it takes.
    KeysNotSent,
    /// The daemon refused them, and why.
    Said(Said),
}

impl InputError {
    /// The client crate's error `why`, heard while the pane's machine answers
    /// or, `waiting`, doesn't. Keys typed one at a time while it doesn't fill
    /// the client's queue (`Error::Busy`) before its 64 KiB bound
    /// (`Error::KeysNotSent`): to the person it is the same.
    pub(super) fn of(why: String, waiting: bool) -> InputError {
        let not_sent = why == yori_client::Error::KeysNotSent.to_string();
        if not_sent || waiting && why == yori_client::Error::Busy.to_string() {
            return InputError::KeysNotSent;
        }
        InputError::Said(Said::AsSent(why))
    }

    /// What the pane says of it.
    pub fn words(&self) -> Said {
        match self {
            InputError::KeysNotSent => panes::keys_not_sent().into(),
            InputError::Said(why) => why.clone(),
        }
    }
}
