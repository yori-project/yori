//! Why a machine has no relay, in words: what its daemon told
//! (`yori_client::NoRelay`), said the one way wherever the app says it (a card,
//! Share, Add a machine, Settings).

use yori_client::NoRelay;

/// Why `name` has no relay: "lab-pi uses no relay (network.relay is
/// "off" there)", "lab-pi has no relay yet: …".
pub fn no_relay(name: &str, why: NoRelay) -> String {
    match why {
        NoRelay::Off => format!("{name} uses no relay (network.relay is \"off\" there)"),
        NoRelay::Unnamed => format!(
            "{name} has no relay yet: Yori's hosted relay has no name yet, so network.relay has to be set in its \
             config.toml"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_is_said_as_its_daemon_told_it() {
        assert_eq!(no_relay("lab-pi", NoRelay::Off), "lab-pi uses no relay (network.relay is \"off\" there)");
        assert!(no_relay("lab-pi", NoRelay::Unnamed).starts_with("lab-pi has no relay yet: Yori's hosted relay"));
    }
}
