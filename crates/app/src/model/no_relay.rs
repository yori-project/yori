//! Why a machine has no relay, in words: what its daemon told
//! (`yori_client::NoRelay`), said the one way wherever the app says it (a card,
//! Share, Add a machine, Settings).

use crate::language::messages::machines;
use crate::language::{Message, Said, Theirs};
use yori_client::NoRelay;

/// Why `machine` has no relay: "lab-pi uses no relay (network.relay is
/// "off" there)", "lab-pi has no relay yet: …".
pub fn no_relay(machine: impl Into<Said>, why: NoRelay) -> Message {
    let setting = Theirs::code("network.relay");
    match why {
        NoRelay::Off => machines::no_relay_off(machine, setting),
        NoRelay::Unnamed => machines::no_relay_unnamed(machine, setting, Theirs::path("config.toml")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_is_said_as_its_daemon_told_it() {
        let says = |why| Said::from(no_relay(Theirs::name("lab-pi"), why)).in_english();
        assert_eq!(says(NoRelay::Off), "lab-pi uses no relay (network.relay is \"off\" there)");
        assert!(says(NoRelay::Unnamed).starts_with("lab-pi has no relay yet: Yori's hosted relay"));
    }
}
