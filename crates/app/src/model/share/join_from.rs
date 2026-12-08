//! "They join from" (the ShareAnywhere board): the two
//! places a key code works from, and the words the dialog says of each.
//! The relay named is what the machine's daemon told, read from a `y1:`
//! address by the client crate; nothing here works one out.

use super::Works;
use yori_client::JoinFrom;

/// Both places, in the order the dialog offers them.
pub const PLACES: [JoinFrom; 2] = [JoinFrom::Networks, JoinFrom::Anywhere];

/// A place as its segment says it: "studio-mac's networks", "Anywhere,
/// through its relay".
pub fn place_words(from: JoinFrom, machine: &str) -> String {
    match from {
        JoinFrom::Networks => format!("{machine}'s networks"),
        JoinFrom::Anywhere => "Anywhere, through its relay".into(),
    }
}

/// As `state` says it.
pub fn place_word(from: JoinFrom) -> &'static str {
    match from {
        JoinFrom::Networks => "networks",
        JoinFrom::Anywhere => "anywhere",
    }
}

/// The line under the choice: what a code for `from` means. `relay` is
/// the machine's home relay as a person reads it, where it is known;
/// "its relay" where it isn't yet.
pub fn where_line(from: JoinFrom, machine: &str, relay: Option<&str>) -> String {
    match from {
        JoinFrom::Networks => {
            format!("For someone on a network {machine} is on: their machine finds it there, or dials it by name.")
        }
        JoinFrom::Anywhere => {
            let waits = match relay {
                Some(relay) => format!("{machine} waits at its relay, {relay}, while the invite lives."),
                None => format!("{machine} waits at its relay while the invite lives."),
            };
            format!(
                "For someone on any network. {waits} The relay only passes encrypted packets between the two \
                 machines: it can't read anything, and it can't let anyone in."
            )
        }
    }
}

/// The relay in a `y1:` address, as a person reads it: `None` for one
/// the client crate doesn't read as a `y1:` address (it is then named
/// only as "its relay").
pub fn relay_of(address: &str) -> Option<String> {
    yori_client::read_key_address(address).ok()
}

/// The line under a key code: how long it works, and from where.
pub fn works_line(anywhere: bool, works: Works, machine: &str) -> String {
    let rest = "Give it to them alone: the six digits you both compare are what let only them in.";
    match anywhere {
        true => format!("Works for {}, once, from anywhere. {rest}", works.words()),
        false => format!("Works for {}, once. Or another address of {machine} they can reach. {rest}", works.words()),
    }
}

/// The line under a code for anywhere, by "Copy address".
pub fn address_line(machine: &str) -> String {
    format!("{machine}'s y1: address, its key and its relay, is in that line.")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn each_place_says_what_it_means_in_the_boards_words() {
        assert_eq!(place_words(JoinFrom::Networks, "studio-mac"), "studio-mac's networks");
        assert_eq!(place_words(JoinFrom::Anywhere, "studio-mac"), "Anywhere, through its relay");
        assert_eq!(
            where_line(JoinFrom::Networks, "studio-mac", Some("relay.example.org")),
            "For someone on a network studio-mac is on: their machine finds it there, or dials it by name."
        );
        assert_eq!(
            where_line(JoinFrom::Anywhere, "studio-mac", Some("relay.example.org")),
            "For someone on any network. studio-mac waits at its relay, relay.example.org, while the invite lives. \
             The relay only passes encrypted packets between the two machines: it can't read anything, and it \
             can't let anyone in."
        );
        assert!(where_line(JoinFrom::Anywhere, "studio-mac", None).contains("studio-mac waits at its relay while"));
        assert_eq!(
            works_line(true, Works::TenMinutes, "studio-mac"),
            "Works for 10 minutes, once, from anywhere. Give it to them alone: the six digits you both compare are \
             what let only them in."
        );
        assert_eq!(
            works_line(false, Works::OneHour, "studio-mac"),
            "Works for 1 hour, once. Or another address of studio-mac they can reach. Give it to them alone: the six \
             digits you both compare are what let only them in."
        );
        assert_eq!(address_line("studio-mac"), "studio-mac's y1: address, its key and its relay, is in that line.");
    }

    /// A `y1:` address as a machine writes one (the key is the curve's
    /// base point: any valid key reads).
    pub(crate) const ADDRESS: &str = "y1:lbtgmztgmztgmztgmztgmztgmztgmztgmztgmztgmztgmztgmzta@relay.example.org";

    #[test]
    fn the_relay_is_read_from_a_y1_address_and_nothing_else() {
        assert_eq!(relay_of(ADDRESS).as_deref(), Some("relay.example.org"));
        assert_eq!(relay_of("studio-mac"), None);
    }
}
