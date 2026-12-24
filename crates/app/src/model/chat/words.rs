//! What a chat panel says in words: where this
//! home stands, offers, waiting devices, a stuck chat, the machine away,
//! the lines between messages, and why something wasn't done. The app's
//! own words for the client crate's values; nothing here decides anything.
//! Words that name a device first say how it is set: its name, then its
//! fingerprint in mono. [`refusals`] is why something wasn't done.

mod refusals;

use super::Chat;
use crate::language::messages::{chat as says, panes, words};
use crate::language::{Message, Said, Theirs};
pub use refusals::{end, failure, not_accepted, not_added, not_sent, refused, too_long};
use yori_client::chat::{DeviceKey, WhyWaits};
use yori_client::session_chat::{DeviceName, Happened, LetInBy, Remover, Restart, Standing};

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

/// What a line, a card or a banner says, and what in it is set apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// What it says.
    pub said: Said,
    /// Its first value, a name, is strong.
    pub strong: bool,
    /// The fingerprints in it, as said, each in mono.
    pub keys: Vec<String>,
}

/// Words that set nothing apart.
pub fn plain(said: impl Into<Said>) -> Words {
    Words { said: said.into(), strong: false, keys: Vec::new() }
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

/// A device's name as this home gives it (cleaned), else nothing.
pub fn name_of(device: &DeviceName) -> Option<String> {
    device.name.as_deref().map(yori_client::peer_text)
}

/// A device in a sentence: its name, then its fingerprint, and "(you)" for
/// this home's own.
fn device(device: &DeviceName) -> Said {
    let key = Theirs::id(device.fingerprint.short());
    let said: Said = match name_of(device) {
        Some(name) => says::device(Theirs::name(name), key).into(),
        None => key.into(),
    };
    if device.you {
        panes::name_you(said).into()
    } else {
        said
    }
}

/// A card's words about the device `of`: its name strong.
fn about(of: &DeviceName, said: impl FnOnce(Said) -> Message) -> Words {
    Words { said: said(device(of)).into(), strong: true, keys: vec![of.fingerprint.short()] }
}

/// The amber banner above the composer for where this home stands, when
/// it isn't in the chat and isn't offered one (the offer is a card).
pub fn banner(standing: Standing, session: &str, machine: &str) -> Option<Message> {
    let session = Theirs::name(session);
    Some(match standing {
        Standing::Inside | Standing::Offered { .. } => return None,
        Standing::Waiting => says::waiting(session, Theirs::code("yori chat")),
        Standing::Unopened => says::unopened(session, Theirs::name(machine)),
        Standing::Joining => says::let_in(),
        Standing::Behind => says::behind(session, Theirs::name(machine)),
        Standing::NeedsUpdate => says::needs_update(session),
        Standing::MachineWaits { why, .. } => waits(why, machine),
    })
}

/// That the machine can't have the chat back now, and why.
fn waits(why: WhyWaits, machine: &str) -> Message {
    says::cant_have(Theirs::name(machine), because(why))
}

/// Why a chat waits on its machine.
fn because(why: WhyWaits) -> Message {
    match why {
        WhyWaits::Unreadable => says::unreadable(),
        WhyWaits::NewerBuild => says::newer_build(),
        WhyWaits::Roles => says::roles_unread(),
        WhyWaits::RelayKeys => says::relay_keys(),
    }
}

/// The drop's offer on a chat stuck on `machine` that has waited `waited`
/// ms, to an owner's device, once it has waited an hour: its words; `None`
/// before then, or for a chat that isn't stuck.
pub fn drop_offer(why: WhyWaits, waited: u64, machine: &str) -> Option<Message> {
    let stuck = matches!(why, WhyWaits::Unreadable | WhyWaits::RelayKeys);
    (stuck && waited >= DROP_AFTER_MS).then(|| says::drop_offer(waits(why, machine), how_long(waited)))
}

/// `ms` as a person says it: "1h 20m", "2 days".
fn how_long(ms: u64) -> Message {
    let minutes = ms / 60_000;
    match minutes / 1440 {
        0 => words::for_hours(Theirs::number(minutes / 60), Theirs::number(minutes % 60)),
        days => words::days(days),
    }
}

/// The offer card's words: a device's, or the machine's
/// own in the words for an owner of it (`owner`) or anyone else.
pub fn offer(by: &DeviceName, the_machine: bool, owner: bool, machine: &str) -> Words {
    let name = Theirs::name(machine);
    let said = match (the_machine, owner) {
        (false, _) => return about(by, says::offer_device),
        (true, true) => says::offer_owner(name),
        (true, false) => says::offer_member(name),
    };
    Words { strong: true, ..plain(said) }
}

/// What a device is now, said at its row's right in people and devices
/// (`now`: this machine's clock, ms since 1970, for a hold's end).
pub fn device_now(what: &super::people::Now, now: u64) -> Option<Message> {
    use super::people::Now;
    Some(match what {
        Now::Nothing | Now::Add { .. } => return None,
        Now::ThisDevice => says::this_device(),
        Now::Away => says::away(),
        Now::Joined(at) => says::joined_at(Theirs::number(at)),
        Now::BeingLetIn => says::being_let_in(),
        Now::Waits => says::waits(),
        Now::HeldBack(remaining) => {
            let until = yori_client::history::words::Local::of(now.saturating_add(*remaining)).time();
            says::held_back(Theirs::number(until))
        }
    })
}

/// A waiting device's card.
pub fn waiting(of: &DeviceName) -> Words {
    about(of, says::device_waits)
}

/// The banner while the machine doesn't answer.
pub fn away(machine: &str) -> Message {
    says::machine_away(Theirs::name(machine))
}

/// What the composer says while it's empty.
pub fn hint(chat: &Chat, session: &str, machine: &str) -> Message {
    if chat.away {
        return says::hint_away(Theirs::name(machine));
    }
    if let super::Watch::Over(_) = chat.watch {
        return says::hint_over();
    }
    match chat.standing() {
        None => says::opening(),
        Some(Standing::Inside) => says::hint(Theirs::name(session)),
        Some(Standing::Waiting | Standing::Behind) => says::hint_waiting(),
        Some(Standing::Unopened) => says::hint_unopened(),
        Some(Standing::Joining) => says::joining(),
        Some(Standing::Offered { .. }) => says::hint_offered(),
        Some(Standing::NeedsUpdate | Standing::MachineWaits { .. }) => says::chat_waits(),
    }
}

/// Why nothing can be sent now, said under the composer.
pub fn cant_write(chat: &Chat) -> Message {
    match chat.standing() {
        Some(Standing::Inside) | None => says::closed(),
        Some(_) => says::not_in_chat(),
    }
}

/// What this home calls each device; nothing before its names are read.
pub type Who<'a> = &'a dyn Fn(&DeviceKey) -> Option<DeviceName>;

/// A line between messages, for the entries that aren't messages (`None`
/// for a message, not sent or maybe not sent: those are bubbles), with the
/// mark before it. `who` names a device.
pub fn line(what: &Happened, who: Who) -> Option<(Words, Mark)> {
    let (said, mark) = match what {
        Happened::Message { .. } | Happened::NotSent { .. } | Happened::MaybeNotSent { .. } => return None,
        Happened::Joined { device, .. } => (says::joined(called(who(device))), Mark::Lock),
        Happened::Left { device, by } => (left(called(who(device)), by, who), Mark::Lock),
        Happened::Restarted { let_in_by } => (restarted(*let_in_by, who), Mark::None),
        Happened::LetInAgain { by } => (let_in_again(*by, who), Mark::None),
        Happened::OlderChatsLetGo { count } => (says::older_let_go(u64::from(*count)), Mark::None),
        Happened::NotPassedOn { sender, missing } => {
            (says::not_passed_on(u64::from(*missing), called(who(sender))), Mark::Dots)
        }
    };
    let keys = devices(what).into_iter().filter_map(who).map(|of| of.fingerprint.short()).collect();
    Some((Words { keys, ..plain(said) }, mark))
}

/// The devices the line for `what` names.
fn devices(what: &Happened) -> Vec<&DeviceKey> {
    match what {
        Happened::Left { device, by: Remover::Device(by) } => vec![device, by],
        Happened::Joined { device, .. } | Happened::Left { device, .. } => vec![device],
        Happened::Restarted { let_in_by: LetInBy::Device(by) } | Happened::LetInAgain { by: LetInBy::Device(by) } => {
            vec![by]
        }
        Happened::NotPassedOn { sender, .. } => vec![sender],
        _ => Vec::new(),
    }
}

/// A device as a sentence names it, or "someone" before its name is read.
fn called(of: Option<DeviceName>) -> Said {
    of.map_or_else(|| panes::someone().into(), |of| device(&of))
}

fn left(device: Said, by: &Remover, who: Who) -> Message {
    match by {
        Remover::Machine => says::taken_out(device),
        Remover::Device(by) => says::removed(device, called(who(by))),
        Remover::Newcomer => says::newcomer(device),
    }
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

/// "The chat started over", and who let this home into the new one.
fn restarted(by: LetInBy, who: Who) -> Message {
    match by {
        LetInBy::ThisHome => says::restarted_here(),
        LetInBy::TheMachine => says::restarted_machine(),
        LetInBy::Device(by) => says::restarted_by(called(who(&by))),
    }
}

fn let_in_again(by: LetInBy, who: Who) -> Message {
    match by {
        LetInBy::ThisHome => says::again(),
        LetInBy::TheMachine => says::again_machine(),
        LetInBy::Device(by) => says::again_by(called(who(&by))),
    }
}

/// The line for a restart the home waits through (`ChatStatus::restarted`
/// is `Waiting`), shown at the end of the list.
pub fn restart_waiting(restart: Restart) -> Option<Message> {
    match restart {
        Restart::Waiting => Some(says::restarted()),
        Restart::LetIn(_) => None,
    }
}
