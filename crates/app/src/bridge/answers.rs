//! What an answer to the window says when it isn't what was asked for: the
//! daemon's or the client crate's sentence, as they made it, or that the
//! machine can't be asked.

use crate::language::Said;
use crate::language::messages::refusals;

/// Why something failed, as the daemon or the client crate says it.
pub(super) fn as_sent(why: impl std::fmt::Display) -> Said {
    Said::AsSent(why.to_string())
}

/// The answer of a machine with no connection now.
pub(super) fn unconnected<T>() -> Result<T, Said> {
    Err(refusals::machine_not_connected().into())
}
