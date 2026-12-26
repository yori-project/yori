//! Why a run failed, or its warning, in the card's plain words.

use crate::language::messages::connect;
use crate::language::{Message, Said, Theirs};

/// Why a run failed (or its warning), in one plain line,
/// for `dest`, named `name` here: the common ones in the card's words,
/// the rest as `yori connect` said them.
pub fn plain_why(why: &str, dest: &str, name: &str) -> Said {
    let lower = why.to_lowercase();
    udp_unreachable(why, &lower, name)
        .or_else(|| known_failure(&lower, dest))
        .or_else(|| cancelled(why))
        .map(Said::from)
        .unwrap_or_else(|| Said::AsSent(capital(why.lines().next().unwrap_or(why).trim())))
}

/// A failure the card says in its own words: any of its words in what
/// `yori connect` said (lowercased), and what the card says for the
/// destination.
type KnownFailure = (&'static [&'static str], fn(&str) -> Message);

/// The failures the card says in its own words, in the order they are
/// looked for.
const KNOWN_FAILURES: [KnownFailure; 7] = [
    (&["server-builds"], |_| connect::no_build(Theirs::code("just server-builds"))),
    (&["permission denied", "publickey", "too many authentication"], |dest| {
        connect::key_refused(Theirs::address(dest))
    }),
    (&["could not resolve hostname", "name or service not known"], |dest| connect::host_not_found(host_named(dest))),
    (&["connection refused"], |dest| connect::ssh_refused(host_named(dest))),
    (&["timed out", "no route to host", "network is unreachable"], |dest| connect::host_silent(host_named(dest))),
    (&["host key verification failed"], |dest| connect::host_key_not_trusted(host_named(dest))),
    (&["ctrl-c"], |_| connect::stopped()),
];

/// The UDP warning: "… UDP port 4710 on build isn't reachable from here …".
fn udp_unreachable(why: &str, lower: &str, name: &str) -> Option<Message> {
    let at = lower.find("udp port ")?;
    let port: String = why[at + 9..].chars().take_while(char::is_ascii_digit).collect();
    (!port.is_empty() && lower.contains("reachable"))
        .then(|| connect::udp_blocked(Theirs::number(port), Theirs::name(name)))
}

/// The first of [`KNOWN_FAILURES`] whose words `lower` holds, said for `dest`.
fn known_failure(lower: &str, dest: &str) -> Option<Message> {
    KNOWN_FAILURES.iter().find(|(words, _)| words.iter().any(|w| lower.contains(w))).map(|(_, said)| said(dest))
}

/// A run the person cancelled before anything changed on the machine.
fn cancelled(why: &str) -> Option<Message> {
    why.strip_prefix("nothing was changed on ")
        .filter(|rest| !rest.contains(':'))
        .map(|rest| connect::cancelled(Theirs::address(rest)))
}

/// The host of `dest`, as a sentence names it.
fn host_named(dest: &str) -> Theirs {
    Theirs::name(short_host(dest))
}

/// The host of an SSH destination: `deploy@build.example.com:22` is
/// `build.example.com`; `[::1]:22` is `::1`.
pub(super) fn short_host(dest: &str) -> String {
    let host = dest.rsplit('@').next().unwrap_or(dest);
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => host.split(':').next().unwrap_or(host),
    };
    if host.is_empty() { dest.to_string() } else { host.to_string() }
}

/// `t` with its first letter a capital.
pub(super) fn capital(t: &str) -> String {
    let mut chars = t.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
