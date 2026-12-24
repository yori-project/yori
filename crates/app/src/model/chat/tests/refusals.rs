//! What each refusal says: the person acts on these words, so each must be
//! the one its cause has.

use super::*;
use yori_client::session_chat::NotAdded;

#[test]
fn each_refusal_of_the_machine_says_its_own_cause() {
    for (refusal, says) in [
        (Refusal::OwnersOnly, "Only an owner of this session's machine does that"),
        (Refusal::NotYoursToRemove(KAI), "Only an owner of this session's machine does that"),
        (Refusal::HeldBack(1), "That device said it couldn't follow the chat: it is held back for now"),
        (Refusal::NotStuck, "This chat isn't stuck: nothing was dropped"),
        (
            Refusal::Waits(WhyWaits::RelayKeys),
            "The machine can't have this chat back now (its relay keys can't be loaded)",
        ),
        (Refusal::NoSession, "You have no role in this session any more: its chat is over here"),
        (Refusal::NotThisHome, "Chat from this terminal's starter isn't kept on this machine"),
        (Refusal::NotKept, "The machine couldn't take it just now: try again"),
        (Refusal::MachineFull(1), "The machine holds too much chat: try again later"),
        (Refusal::HoldingTooMuch(1), "Too much you sent is still unread: try again once others have read it"),
        (Refusal::TooManyWaiting(5), "Too many devices wait to join (5): try later"),
        (Refusal::Restarting, "The machine is restarting: try again in a moment"),
        (Refusal::EmptyCommit, "The machine refused it (EmptyCommit)"),
    ] {
        assert_eq!(english(words::refused(&refusal)), says, "{refusal:?}");
    }
}

#[test]
fn each_reason_a_device_wasnt_added_says_its_own_cause() {
    for (why, says) in [
        (NotAdded::NotWaiting, "That device doesn't wait to be let in any more"),
        (NotAdded::NotInChat, "You aren't in this chat, so you can't let anyone in"),
        (NotAdded::Busy, "Another device is being let in: try again once it's in"),
        (NotAdded::KeyPackage("too old".into()), "That device's key package was refused (too old)"),
    ] {
        assert_eq!(english(words::not_added(&why)), says, "{why:?}");
    }
}
