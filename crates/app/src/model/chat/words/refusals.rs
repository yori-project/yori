//! Why something of a chat wasn't done, or why it is over, in words.

use super::because;
use crate::language::messages::chat as says;
use crate::language::{Message, Said, Theirs};
use crate::model::chat::composer::MOST_SENT;
use yori_client::chat::{End, Refusal};
use yori_client::session_chat::{Failure, NotAccepted, NotAdded, NotSent};

/// A message too long to send.
pub fn too_long() -> Message {
    says::too_long(Theirs::number(MOST_SENT / 1024))
}

/// What another machine said, made safe to show.
fn sent(why: &str) -> Said {
    Said::AsSent(yori_client::peer_text(why))
}

/// Why the chat's watch ended.
pub fn end(end: &End) -> Message {
    match end {
        End::NoRole | End::NoSession => says::no_role(),
        End::SessionEnded => says::session_ended(),
        End::NewKey => says::new_key(),
        End::CutOff { why } => says::cut_off(sent(why)),
        End::Refused(refusal) => refused(refusal),
        End::Failed(error) => says::not_followed(Said::AsSent(error.to_string())),
    }
}

/// A step of this client's that failed beneath.
pub fn failure(failure: &Failure) -> Message {
    says::stopped(Said::AsSent(failure.to_string()))
}

/// Why the machine refused.
pub fn refused(refusal: &Refusal) -> Message {
    match refusal {
        Refusal::OwnersOnly | Refusal::NotYoursToRemove(_) => says::owners_only(),
        Refusal::HeldBack(_) => says::held_back_now(),
        Refusal::NotStuck => says::not_stuck(),
        Refusal::Waits(why) => says::cant_have_now(because(*why)),
        Refusal::NoSession => says::no_role(),
        Refusal::NotThisHome => says::not_this_home(),
        other => passing(other).unwrap_or_else(|| says::refused(Theirs::code(format!("{other:?}")))),
    }
}

/// Why the machine refused something that may go another time.
fn passing(refusal: &Refusal) -> Option<Message> {
    Some(match refusal {
        Refusal::NotKept | Refusal::StaleEpoch(_) | Refusal::CommitFirst(_) => says::try_again(),
        Refusal::MachineFull(_) => says::machine_full(),
        Refusal::HoldingTooMuch(_) => says::too_much_unread(),
        Refusal::TooManyWaiting(most) => says::full(Theirs::number(most)),
        Refusal::Restarting => says::restarting(),
        _ => return None,
    })
}

/// Why a message wasn't sent.
pub fn not_sent(not_sent: &NotSent) -> Message {
    match not_sent {
        NotSent::TooLong => too_long(),
        NotSent::NotInChat(_) => says::not_in_chat(),
        NotSent::ChatBusy => says::busy(),
        NotSent::Refused(refusal) => refused(refusal),
        NotSent::Failed(f) => failure(f),
    }
}

/// Why a device wasn't added.
pub fn not_added(not_added: &NotAdded) -> Message {
    match not_added {
        NotAdded::NotWaiting => says::not_waiting(),
        NotAdded::NotInChat => says::cant_let_in(),
        NotAdded::Busy => says::letting_in(),
        NotAdded::KeyPackage(why) => says::key_refused(sent(why)),
        NotAdded::Refused(refusal) => refused(refusal),
        NotAdded::Failed(f) => failure(f),
    }
}

/// Why an offer wasn't accepted.
pub fn not_accepted(not_accepted: &NotAccepted) -> Message {
    match not_accepted {
        NotAccepted::NotOffered => says::not_offered(),
    }
}
