//! What a chat panel says in words: where this
//! home stands, offers, waiting devices, a stuck chat, the machine away,
//! the lines between messages, and why something wasn't done. The app's
//! own words for the client crate's values; nothing here decides anything.
//! Words that name a device are runs: its name, then its fingerprint in
//! mono.

use super::Chat;
use yori_client::chat::{End, Refusal, WhyWaits};
use yori_client::session_chat::{
    DeviceName, Failure, Happened, LetInBy, NotAccepted, NotAdded, NotSent, Remover, Restart, Standing,
};

/// A message too long to send.
pub const TOO_LONG: &str = "A message is at most 4 KiB";

/// How long a stuck chat waits before an owner's device is offered to
/// drop it, in milliseconds.
pub const DROP_AFTER_MS: u64 = 60 * 60 * 1000;

/// How a run of words is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// As the text around it.
    Plain,
    /// Semibold: a device's name on a card.
    Strong,
    /// Mono, smaller: a fingerprint.
    Mono,
    /// An `http://` or `https://` address in a message: it opens as a
    /// terminal's link does.
    Link,
}

/// A run of words in one style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The words.
    pub text: String,
    /// How they're set.
    pub style: Style,
}

fn run(text: impl Into<String>, style: Style) -> Run {
    Run { text: text.into(), style }
}

/// Words in one plain run.
pub fn plain(text: impl Into<String>) -> Vec<Run> {
    vec![run(text, Style::Plain)]
}

/// A message's words (already made safe to show) as runs: each `http://`
/// or `https://` address in it a link (`model::link::web_links`, the one
/// rule for what is), the rest plain.
pub fn linked(text: &str) -> Vec<Run> {
    let mut out = Vec::new();
    let mut at = 0;
    for link in crate::model::link::web_links(text) {
        if link.start > at {
            out.push(run(&text[at..link.start], Style::Plain));
        }
        out.push(run(&text[link.clone()], Style::Link));
        at = link.end;
    }
    if at < text.len() || out.is_empty() {
        out.push(run(&text[at..], Style::Plain));
    }
    out
}

/// The runs as one string: what `state` says and a tooltip shows.
pub fn joined(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// A device's name as this home gives it (cleaned), else nothing.
pub fn name_of(device: &DeviceName) -> Option<String> {
    device.name.as_deref().map(yori_client::peer_text)
}

/// A device in a line: its name, then its fingerprint in mono, and
/// "(you)" for this home's own.
pub fn device(device: &DeviceName, name_style: Style) -> Vec<Run> {
    let short = device.fingerprint.short();
    let mut runs = match name_of(device) {
        Some(name) => vec![run(name, name_style), run(" ", Style::Plain), run(short, Style::Mono)],
        None => vec![run(short, Style::Mono)],
    };
    if device.you {
        runs.push(run(" (you)", Style::Plain));
    }
    runs
}

/// The amber banner above the composer for where this home stands, when
/// it isn't in the chat and isn't offered one (the offer is a card).
pub fn banner(standing: Standing, session: &str, machine: &str) -> Option<String> {
    Some(match standing {
        Standing::Inside | Standing::Offered { .. } => return None,
        Standing::Waiting => format!(
            "You wait to be let into {session}'s chat by an owner's device: the one that invited you lets you in \
             while its app or `yori chat` runs."
        ),
        Standing::Unopened => format!("{session} has no chat yet: an owner of {machine} opens it, then lets you in."),
        Standing::Joining => "You were let in: joining…".into(),
        Standing::Behind => {
            format!("This device fell behind {session}'s chat: {machine} takes it out, and you're let in again.")
        }
        Standing::NeedsUpdate => {
            format!("A newer yori wrote this home's state of {session}'s chat: update yori here to follow it.")
        }
        Standing::MachineWaits { why, .. } => waits(why, machine),
    })
}

/// That the machine can't have the chat back now, and why.
pub fn waits(why: WhyWaits, machine: &str) -> String {
    format!("{machine} can't have this chat back now ({}): chat waits.", because(why))
}

/// Why a chat waits on its machine.
fn because(why: WhyWaits) -> &'static str {
    match why {
        WhyWaits::Unreadable => "its disk can't read the chat's files",
        WhyWaits::NewerBuild => "a newer yori kept it: update that machine",
        WhyWaits::Roles => "who has a role there can't be read",
        WhyWaits::RelayKeys => "its relay keys can't be loaded",
    }
}

/// The drop's offer on a stuck chat that has waited `waited` ms, to an
/// owner's device, once it has waited an hour: its words; `None`
/// before then, or for a chat that isn't stuck.
pub fn drop_offer(why: WhyWaits, waited: u64) -> Option<String> {
    let stuck = matches!(why, WhyWaits::Unreadable | WhyWaits::RelayKeys);
    (stuck && waited >= DROP_AFTER_MS).then(|| {
        format!(
            "It has waited {}. Dropping it starts a new chat the next time an owner opens it; what each home kept \
             stays.",
            how_long(waited)
        )
    })
}

/// `ms` as a person says it: "3 h", "1 h 20 min", "2 days".
pub fn how_long(ms: u64) -> String {
    let minutes = ms / 60_000;
    let (days, hours, mins) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match (days, hours, mins) {
        (0, 0, m) => format!("{m} min"),
        (0, h, 0) => format!("{h} h"),
        (0, h, m) => format!("{h} h {m} min"),
        (1, _, _) => "1 day".into(),
        (d, _, _) => format!("{d} days"),
    }
}

/// The offer card's words: a device's, or the machine's
/// own in the words for an owner of it (`owner`) or anyone else.
pub fn offer(by: &DeviceName, the_machine: bool, owner: bool, machine: &str) -> Vec<Run> {
    if !the_machine {
        let mut runs = device(by, Style::Strong);
        runs.push(run(" wants to let you into this chat.", Style::Plain));
        return runs;
    }
    let mut runs = vec![run(machine, Style::Strong)];
    runs.push(run(
        match owner {
            true => format!(
                " is your machine and relays this chat. If {machine} lets you in, {machine} can read this chat from \
                 now on: accept only if you chat from {machine} or trust it with this chat."
            ),
            false => format!(
                ", the machine that relays this chat, wants to let you in. Accepting lets {machine} read this chat."
            ),
        },
        Style::Plain,
    ));
    runs
}

/// What a device is now, said at its row's right in people and devices
/// (`now`: this machine's clock, ms since 1970, for a hold's end).
pub fn device_now(what: &super::people::Now, now: u64) -> String {
    use super::people::Now;
    match what {
        Now::ThisDevice => "this device".into(),
        Now::Nothing | Now::Add { .. } => String::new(),
        Now::Away => "away".into(),
        Now::Joined(at) => format!("joined {at}"),
        Now::BeingLetIn => "being let in".into(),
        Now::Waits => "waits".into(),
        Now::HeldBack(remaining) => {
            format!("held back until {}", yori_client::history::words::Local::of(now.saturating_add(*remaining)).time())
        }
    }
}

/// A waiting device's card.
pub fn waiting(device: &DeviceName) -> Vec<Run> {
    let mut runs = self::device(device, Style::Strong);
    runs.push(run(" was let into the session another way and waits to join the chat.", Style::Plain));
    runs
}

/// The banner while the machine doesn't answer.
pub fn away(machine: &str) -> String {
    format!("{machine} isn't answering: new messages wait until it does.")
}

/// What the composer says while it's empty.
pub fn hint(chat: &Chat, session: &str, machine: &str) -> String {
    if chat.away {
        return format!("Waits until {machine} answers…");
    }
    if let super::Watch::Over(_) = chat.watch {
        return "The chat is over here".into();
    }
    match chat.standing() {
        None => "Opening…".into(),
        Some(Standing::Inside) => format!("Message {session}…"),
        Some(Standing::Waiting | Standing::Behind) => "Waits until you're let in…".into(),
        Some(Standing::Unopened) => "Waits for the chat to open…".into(),
        Some(Standing::Joining) => "Joining…".into(),
        Some(Standing::Offered { .. }) => "Accept to read and write…".into(),
        Some(Standing::NeedsUpdate | Standing::MachineWaits { .. }) => "Chat waits".into(),
    }
}

/// Why nothing can be sent now, said under the composer.
pub fn cant_write(chat: &Chat) -> String {
    match chat.standing() {
        Some(Standing::Inside) | None => "The chat isn't open to messages now".into(),
        Some(_) => "You aren't in this chat yet".into(),
    }
}

/// A line between messages, for the entries that aren't messages (`None`
/// for a message, not sent or maybe not sent: those are bubbles), with the
/// mark before it. `who` names a device.
pub fn line(what: &Happened, who: &dyn Fn(&[u8; 32]) -> Vec<Run>) -> Option<(Vec<Run>, Mark)> {
    let then = |mut runs: Vec<Run>, words: String| {
        runs.push(run(words, Style::Plain));
        runs
    };
    Some(match what {
        Happened::Message { .. } | Happened::NotSent { .. } | Happened::MaybeNotSent { .. } => return None,
        Happened::Joined { device, .. } => (then(who(device), " joined the chat".into()), Mark::Lock),
        Happened::Left { device, by } => {
            let how = match by {
                Remover::Machine => " left the chat: its machine took it out".to_string(),
                Remover::Device(by) => format!(" left the chat, removed by {}", joined(&who(by))),
                Remover::Newcomer => " left the chat, at the request of a device outside it".to_string(),
            };
            (then(who(device), how), Mark::Lock)
        }
        Happened::Restarted { let_in_by } => (plain(restarted(Some(*let_in_by), who)), Mark::None),
        Happened::LetInAgain { by } => (plain(let_in_again(*by, who)), Mark::None),
        Happened::OlderChatsLetGo { count } => {
            (plain(format!("Older chats of this session were let go ({count})")), Mark::None)
        }
        Happened::NotPassedOn { sender, missing } => {
            let whose = joined(&who(sender));
            let words = match missing {
                1 => format!("1 of {whose}'s earlier messages wasn't passed on"),
                n => format!("{n} of {whose}'s earlier messages weren't passed on"),
            };
            (plain(words), Mark::Dots)
        }
    })
}

/// The mark before a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// None.
    None,
    /// A lock: who is in the chat changed.
    Lock,
    /// Dots: something left out.
    Dots,
}

/// "The chat started over", and who let this home into the new one
/// (`None`: it waits to be let in).
fn restarted(by: Option<LetInBy>, who: &dyn Fn(&[u8; 32]) -> Vec<Run>) -> String {
    match by {
        None => "The chat started over: you wait to be let into the new one".into(),
        Some(LetInBy::ThisHome) => "The chat started over: you opened the new one".into(),
        Some(LetInBy::TheMachine) => "The chat started over: its machine let you in".into(),
        Some(LetInBy::Device(by)) => format!("The chat started over: {} let you into the new one", joined(&who(&by))),
    }
}

fn let_in_again(by: LetInBy, who: &dyn Fn(&[u8; 32]) -> Vec<Run>) -> String {
    match by {
        LetInBy::ThisHome => "You're in the chat again".into(),
        LetInBy::TheMachine => "Its machine let you in again".into(),
        LetInBy::Device(by) => format!("{} let you in again", joined(&who(&by))),
    }
}

/// The line for a restart the home waits through (`ChatStatus::restarted`
/// is `Waiting`), shown at the end of the list.
pub fn restart_waiting(restart: Restart) -> Option<String> {
    match restart {
        Restart::Waiting => Some(restarted(None, &|_| Vec::new())),
        Restart::LetIn(_) => None,
    }
}

/// The note under a bubble of this home's that wasn't sent.
pub const NOT_SENT: &str = "Not sent: say it again";
/// The note under a bubble of this home's that may not have been sent.
pub const MAYBE_NOT_SENT: &str = "May not have been sent: say it again if nobody saw it";
/// The note under a message being sent.
pub const SENDING: &str = "Sending…";

/// Why the chat's watch ended.
pub fn end(end: &End) -> String {
    match end {
        End::NoRole | End::NoSession => "You have no role in this session any more: its chat is over here".into(),
        End::SessionEnded => "The session ended, and its chat with it: what this home kept stays 30 days".into(),
        End::NewKey => "This machine was given a new key: open the chat again".into(),
        End::CutOff { why } => format!("{}: this home's chats there are over", yori_client::peer_text(why)),
        End::Refused(refusal) => refused(refusal),
        End::Failed(error) => format!("The chat couldn't be followed: {error}"),
    }
}

/// A step of this client's that failed beneath.
pub fn failure(failure: &Failure) -> String {
    format!("The chat stopped here: {failure}")
}

/// Why the machine refused.
pub fn refused(refusal: &Refusal) -> String {
    match refusal {
        Refusal::OwnersOnly | Refusal::NotYoursToRemove(_) => {
            "Only a device of an owner of this session's machine does that".into()
        }
        Refusal::HeldBack(_) => "That device said it couldn't follow the chat: it is held back for now".into(),
        Refusal::NotStuck => "This chat isn't stuck on its machine: nothing was dropped".into(),
        Refusal::Waits(why) => format!("The machine can't have this chat back now ({})", because(*why)),
        Refusal::NoSession => "You have no role in this session any more".into(),
        Refusal::NotThisHome => "Chat from this terminal's starter isn't kept on this machine".into(),
        other => passing(other).unwrap_or_else(|| format!("The machine refused it ({other:?})")),
    }
}

/// Why the machine refused something that may go another time.
fn passing(refusal: &Refusal) -> Option<String> {
    Some(match refusal {
        Refusal::NotKept | Refusal::StaleEpoch(_) | Refusal::CommitFirst(_) => {
            "The machine couldn't take it just now: try again".into()
        }
        Refusal::MachineFull(_) => "The machine holds too much chat: try again later".into(),
        Refusal::HoldingTooMuch(_) => {
            "The machine holds a lot you sent that others haven't read yet: try once they have".into()
        }
        Refusal::TooManyWaiting(most) => format!("The chat is full ({most} devices wait already): try later"),
        Refusal::Restarting => "The machine is restarting: try again in a moment".into(),
        _ => return None,
    })
}

/// Why a message wasn't sent.
pub fn not_sent(not_sent: &NotSent) -> String {
    match not_sent {
        NotSent::TooLong => TOO_LONG.into(),
        NotSent::NotInChat(_) => "You aren't in this chat yet".into(),
        NotSent::ChatBusy => "The chat kept changing while it was sent: try again".into(),
        NotSent::Refused(refusal) => refused(refusal),
        NotSent::Failed(f) => failure(f),
    }
}

/// Why a device wasn't added.
pub fn not_added(not_added: &NotAdded) -> String {
    match not_added {
        NotAdded::NotWaiting => "That device doesn't wait to be let in any more".into(),
        NotAdded::NotInChat => "You aren't in this chat, so you can't let anyone in".into(),
        NotAdded::Busy => "Another device is being let in: try again once that's through".into(),
        NotAdded::KeyPackage(why) => format!("That device's key package was refused ({})", yori_client::peer_text(why)),
        NotAdded::Refused(refusal) => refused(refusal),
        NotAdded::Failed(f) => failure(f),
    }
}

/// Why an offer wasn't accepted.
pub fn not_accepted(not_accepted: &NotAccepted) -> String {
    match not_accepted {
        NotAccepted::NotOffered => "That welcome isn't offered any more".into(),
    }
}
