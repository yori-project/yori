//! How a machine's path is said (the `PathOnCard` and
//! `RelayToggle` boards): the mark a row and a
//! card draw, and their words, from the path the app's own
//! connection to the machine has (`yori_client::Path`) and whether this
//! machine goes direct at all, as its daemon says. Nothing is worked out
//! here but the wording: a direct path's address, "LAN", the relay and the
//! move are all the client crate's facts.

use super::machines::round_trip;
use std::time::Duration;
use yori_client::{DirectPaths, Path};

/// What is said after a path while this machine's networks can't be read.
const OFF: &str = "direct paths are off";

/// The mark drawn for a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Two filled ends joined: straight to it.
    Direct,
    /// Two ends through a box above them: through its relay.
    Relay,
    /// Two ends joined by moving dashes in the accent: a move to direct.
    Moving,
}

impl Mark {
    /// The mark for `path`.
    pub fn of(path: &Path) -> Mark {
        match path {
            Path::Direct { .. } => Mark::Direct,
            Path::Relayed { .. } => Mark::Relay,
            Path::MovingToDirect { .. } => Mark::Moving,
        }
    }

    /// `state`'s word for it (`sidebar.machines[].state`), and what the
    /// mark says to a screen reader.
    pub fn word(self) -> &'static str {
        match self {
            Mark::Direct => "direct",
            Mark::Relay => "relay",
            Mark::Moving => "moving",
        }
    }
}

/// A path and its round trip in words, as a card's path line and Jump
/// anywhere say it: "direct · LAN · 2 ms", "direct · 203.0.113.24 · 38
/// ms", "through relay.example.org · 142 ms", "moving to direct · was
/// through relay.example.org".
pub fn words(path: &Path, rtt: Duration) -> String {
    match path {
        Path::Direct { lan: true, .. } => format!("direct · LAN · {}", round_trip(rtt)),
        Path::Direct { at, lan: false } => format!("direct · {} · {}", at.ip(), round_trip(rtt)),
        Path::Relayed { relay } => format!("through {relay} · {}", round_trip(rtt)),
        Path::MovingToDirect { relay } => format!("moving to direct · was through {relay}"),
    }
}

/// What a machine row's tooltip says first of a machine that answers:
/// [`words`], and while this machine's networks can't be read, that
/// direct paths are off (the board says nothing more then, so `None`
/// leaves the version out).
pub fn row_lead(path: &Path, rtt: Duration, direct_paths: DirectPaths) -> (String, ShowsVersion) {
    match direct_paths {
        DirectPaths::On => (words(path, rtt), ShowsVersion::Yes),
        DirectPaths::OffNetworksUnreadable => (format!("{} · {OFF}", words(path, rtt)), ShowsVersion::No),
    }
}

/// Whether a row's tooltip goes on with the machine's version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowsVersion {
    /// The version follows.
    Yes,
    /// Nothing follows.
    No,
}

/// The sidebar's quiet note while this machine's networks can't be read
/// (the `PathOnCard` board's).
pub const UNREADABLE_NOTE: &str = "Direct paths are off: this machine’s networks can’t be read. Every machine is \
                                   reached through its relay, and a move is noticed only when the relay stops \
                                   answering.";

#[cfg(test)]
mod tests {
    use super::*;

    fn direct(at: &str, lan: bool) -> Path {
        Path::Direct { at: at.parse().unwrap(), lan }
    }

    fn relayed() -> Path {
        Path::Relayed { relay: "relay.example.org".into() }
    }

    fn moving() -> Path {
        Path::MovingToDirect { relay: "relay.example.org".into() }
    }

    const MS: Duration = Duration::from_millis(38);

    #[test]
    fn each_path_has_its_mark_and_state_word() {
        assert_eq!(Mark::of(&direct("192.168.1.24:4710", true)).word(), "direct");
        assert_eq!(Mark::of(&relayed()).word(), "relay");
        assert_eq!(Mark::of(&moving()).word(), "moving");
    }

    #[test]
    fn a_path_in_words_says_lan_or_the_address_the_relay_or_the_move() {
        assert_eq!(words(&direct("192.168.1.24:4710", true), Duration::from_millis(2)), "direct · LAN · 2 ms");
        assert_eq!(words(&direct("203.0.113.24:4710", false), MS), "direct · 203.0.113.24 · 38 ms");
        assert_eq!(words(&direct("[2001:db8::7]:4710", false), MS), "direct · 2001:db8::7 · 38 ms");
        assert_eq!(words(&relayed(), Duration::from_millis(142)), "through relay.example.org · 142 ms");
        assert_eq!(words(&moving(), MS), "moving to direct · was through relay.example.org");
    }

    #[test]
    fn a_row_s_tooltip_says_direct_paths_are_off_and_then_nothing_more() {
        let on = row_lead(&relayed(), Duration::from_millis(9), DirectPaths::On);
        assert_eq!(on, ("through relay.example.org · 9 ms".into(), ShowsVersion::Yes));
        let off = row_lead(&relayed(), Duration::from_millis(9), DirectPaths::OffNetworksUnreadable);
        assert_eq!(off, ("through relay.example.org · 9 ms · direct paths are off".into(), ShowsVersion::No));
    }
}
