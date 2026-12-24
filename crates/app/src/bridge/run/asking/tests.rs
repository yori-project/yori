//! How a daemon's refusal to list a folder is kept.

use super::*;
use crate::language::Said;
use crate::model::files::Refusal;

#[test]
fn only_the_daemons_own_reason_says_a_folder_isnt_there() {
    let gone = listing_refused(yori_client::Error::NotThere("/x".into()));
    assert_eq!(gone, Refusal::NotThere(Said::AsSent("there is nothing at /x".into())));
    // The same words from an older daemon, with no reason, say nothing of it.
    let words = listing_refused(yori_client::Error::Refused("there is nothing at /x".into()));
    assert_eq!(words, Refusal::Other(Said::AsSent("there is nothing at /x".into())));
}
