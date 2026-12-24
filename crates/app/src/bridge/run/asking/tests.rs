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

#[cfg(unix)]
#[tokio::test]
async fn an_editor_that_opens_says_nothing_and_one_that_isnt_there_says_why() {
    let opens = |program: &str| why_not_opened_by(vec![program.to_string()]);
    assert_eq!(opens("true").await, None);
    assert_eq!(opens("false").await.as_deref(), Some("the editor couldn't open /src"));
    let missing = opens("/nowhere/yori-no-editor").await;
    assert!(missing.is_some_and(|why| why.starts_with("couldn't open /src in the editor: ")));
}

#[cfg(unix)]
async fn why_not_opened_by(argv: Vec<String>) -> Option<String> {
    why_not_opened(&argv, "/src".into()).await.map(|why| why.in_english())
}
