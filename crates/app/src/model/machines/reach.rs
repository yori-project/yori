//! How a machine is reached, and how its state and when it was last seen are said.

use crate::language::messages::{machines, refusals, words};
use crate::language::{Said, Theirs};
use std::time::{Duration, SystemTime};

/// How a machine is reached, as the app's client of it says.
#[derive(Debug, Clone, PartialEq)]
pub enum Reach {
    /// This machine's own daemon.
    Local,
    /// Being dialed.
    Connecting,
    /// Connected, with its round trip and how it is reached
    /// ([`super::machine_path`](crate::model::machine_path) says it).
    Online {
        /// The round trip, as the transport measures it.
        rtt: Duration,
        /// Directly, through its relay, or moving to direct, as the app's
        /// own connection to it has it.
        path: yori_client::Path,
    },
    /// Connected, but nothing has come from it for 10 s.
    NotAnswering,
    /// Not reached, and why; when it was last connected, if it was.
    Offline {
        /// Why the last dial failed.
        why: String,
        /// Nothing answered at all: it is just off or out of reach, and its
        /// tooltip leaves `why` out.
        silent: bool,
        /// When it was last connected.
        last_seen: Option<SystemTime>,
    },
    /// It refused this home's key: it no longer trusts this machine, and
    /// isn't dialed again.
    NotTrusted {
        /// Its words.
        why: String,
    },
    /// Not kept connected (past [`KEPT`](super::KEPT) machines with no tab open, the
    /// collapsed ones first), so not checked.
    NotChecked,
}

#[cfg(test)]
impl Reach {
    /// Tests: online in `rtt`, straight to an address on no LAN.
    pub fn online(rtt: Duration) -> Reach {
        Reach::Online { rtt, path: yori_client::Path::Direct { at: "192.0.2.7:4710".parse().unwrap(), lan: false } }
    }
}

impl Reach {
    /// `state`'s word for it (`sidebar.machines[].state`).
    pub fn word(&self) -> &'static str {
        match self {
            Reach::Local => "local",
            Reach::Connecting => "connecting",
            Reach::Online { path, .. } => crate::model::machine_path::Mark::of(path).word(),
            Reach::NotAnswering => "not-answering",
            Reach::Offline { .. } => "offline",
            Reach::NotTrusted { .. } => "not-trusted",
            Reach::NotChecked => "not-checked",
        }
    }

    /// The part after the state's word, for `state`'s `detail`: the round
    /// trip, since when it's offline (if it is known), or why it refused.
    pub fn detail(&self, now: SystemTime) -> Option<Said> {
        match self {
            Reach::Online { rtt, .. } => Some(round_trip(*rtt).into()),
            Reach::Offline { last_seen, .. } => seen(*last_seen, now),
            Reach::NotTrusted { why } => Some(Said::AsSent(why.clone())),
            _ => None,
        }
    }

    /// The row's meta text: nothing while it answers (its
    /// dot says so; its path, "direct · LAN · 18 ms", is in its tooltip), else what needs
    /// you: "connecting…", "not answering", "offline · seen 3 min ago".
    pub fn meta(&self, now: SystemTime) -> Option<Said> {
        (!self.answers()).then(|| self.words(now))
    }

    /// The row's meta text while the row is hovered, its buttons and star
    /// drawn beside it: an age in short ("offline · 2d ago", [`seen_short`]), so the
    /// machine's name keeps its room; anything else as [`Reach::meta`].
    pub fn meta_short(&self, now: SystemTime) -> Option<Said> {
        match self {
            Reach::Offline { last_seen: Some(at), .. } => {
                let age = now.duration_since(*at).unwrap_or_default();
                Some(words::joined(machines::offline(), seen_short(age)).into())
            }
            _ => self.meta(now),
        }
    }

    /// Its state in words, whatever it is: "local", "direct ·
    /// LAN · 18 ms", "through relay.example.org · 140 ms", "not answering",
    /// "offline · seen 3 min ago": Jump anywhere's and a card's.
    pub fn words(&self, now: SystemTime) -> Said {
        match self {
            Reach::Local => machines::local().into(),
            Reach::Connecting => machines::connecting().into(),
            Reach::Online { rtt, path } => crate::model::machine_path::words(path, *rtt),
            Reach::NotAnswering => machines::not_answering().into(),
            Reach::Offline { last_seen, .. } => match seen(*last_seen, now) {
                Some(seen) => words::joined(machines::offline(), seen).into(),
                None => machines::offline().into(),
            },
            Reach::NotTrusted { .. } => machines::doesnt_trust().into(),
            Reach::NotChecked => machines::not_checked().into(),
        }
    }

    /// Whether requests reach it now: connected and answering.
    pub fn answers(&self) -> bool {
        matches!(self, Reach::Local | Reach::Online { .. })
    }

    /// Whether what it last listed is shown dimmed: it isn't answering now.
    pub fn dimmed(&self) -> bool {
        !self.answers() && *self != Reach::Connecting
    }

    /// Why nothing can be done there now, in words for the person, when
    /// it isn't answering: "build isn't answering".
    pub fn refusal(&self, name: &str) -> Option<Said> {
        let name = Theirs::name(name);
        let why = match self {
            Reach::Local | Reach::Online { .. } => return None,
            Reach::Connecting => refusals::not_connected_yet(name),
            Reach::NotAnswering => refusals::not_answering(name),
            Reach::Offline { .. } => refusals::offline(name),
            Reach::NotTrusted { .. } => refusals::not_trusted(name),
            Reach::NotChecked => refusals::not_checked(name),
        };
        Some(why.into())
    }

    /// When its meta text next changes by itself ("seen 3 min ago" turning
    /// 4), so the window draws then, and only then: at most once a minute
    /// ([`yori_client::seen_changes`]).
    pub fn next_change(&self, now: SystemTime) -> Option<SystemTime> {
        let Reach::Offline { last_seen: Some(at), .. } = self else { return None };
        Some(now + yori_client::seen_changes(now.duration_since(*at).unwrap_or_default()))
    }
}

/// "18 ms", rounded to 1 ms; under 1 ms "<1 ms".
pub fn round_trip(rtt: Duration) -> Theirs {
    if rtt < Duration::from_millis(1) {
        Theirs::number("<1 ms")
    } else {
        Theirs::number(format!("{} ms", (rtt.as_secs_f64() * 1000.0).round() as u64))
    }
}

/// "seen 3 min ago" ("seen just now" under a minute, then hours and
/// days: as `yori machines` says it, [`yori_client::seen_words`]), or
/// nothing when no client of this home is known to have reached it. When
/// it was last reached is kept by this home's daemon
/// ([`MachineView::last_seen`](super::MachineView::last_seen)) and by this run's client of the machine, the
/// later of the two said, so a machine reached yesterday says so after the app
/// is opened again. "never seen" is never said.
pub fn seen(last_seen: Option<SystemTime>, now: SystemTime) -> Option<Said> {
    let age = now.duration_since(last_seen?).unwrap_or_default().as_secs();
    let ago = match age {
        0..60 => words::just_now(),
        60..3600 => words::minutes_ago(age / 60),
        3600..86_400 => words::hours_ago(age / 3600),
        _ => words::days_ago(age / 86_400),
    };
    Some(machines::seen(ago).into())
}

/// When it was last reached, in short, for a hovered row ([`Reach::meta_short`]):
/// "now" under a minute ("just now" doesn't leave an 8-letter name its
/// room in the 262 px sidebar), then "3m ago", "5h ago", "2d ago", changing
/// when [`seen`]'s words do ([`yori_client::seen_changes`]).
pub fn seen_short(age: Duration) -> Said {
    let age = age.as_secs();
    match age {
        0..60 => words::now(),
        60..3600 => words::m_ago(age / 60),
        3600..86_400 => words::h_ago(age / 3600),
        _ => words::d_ago(age / 86_400),
    }
    .into()
}
