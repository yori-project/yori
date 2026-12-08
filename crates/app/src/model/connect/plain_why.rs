//! Why a run failed, or its warning, in the card's plain words.

/// Why a run failed (or its warning), in one plain line,
/// for `dest`, named `name` here: the common ones in the card's words,
/// the rest as `yori connect` said them.
pub fn plain_why(why: &str, dest: &str, name: &str) -> String {
    let lower = why.to_lowercase();
    udp_unreachable(why, &lower, name)
        .or_else(|| known_failure(&lower, dest))
        .or_else(|| cancelled(why))
        .unwrap_or_else(|| capital(why.lines().next().unwrap_or(why).trim()))
}

/// A failure the card says in its own words: any of its words in what
/// `yori connect` said (lowercased), and what the card says for the
/// destination.
type KnownFailure = (&'static [&'static str], fn(&str) -> String);

/// The failures the card says in its own words, in the order they are
/// looked for.
const KNOWN_FAILURES: [KnownFailure; 7] = [
    (&["server-builds"], |_| "No Linux build to send: run `just server-builds` here".into()),
    (&["permission denied", "publickey", "too many authentication"], |dest| format!("SSH refused the key for {dest}")),
    (&["could not resolve hostname", "name or service not known"], |dest| {
        format!("{} wasn't found: check its address", short_host(dest))
    }),
    (&["connection refused"], |dest| format!("{} refused SSH: is sshd running there?", short_host(dest))),
    (&["timed out", "no route to host", "network is unreachable"], |dest| {
        format!("{} didn't answer SSH", short_host(dest))
    }),
    (&["host key verification failed"], |dest| {
        format!("SSH didn't trust {}'s host key: check it in a terminal", short_host(dest))
    }),
    (&["ctrl-c"], |_| "Stopped".into()),
];

/// The UDP warning: "… UDP port 4710 on build isn't reachable from here …".
fn udp_unreachable(why: &str, lower: &str, name: &str) -> Option<String> {
    let at = lower.find("udp port ")?;
    let port: String = why[at + 9..].chars().take_while(char::is_ascii_digit).collect();
    (!port.is_empty() && lower.contains("reachable"))
        .then(|| format!("UDP {port} isn't reachable on {name}: open it in its firewall"))
}

/// The first of [`KNOWN_FAILURES`] whose words `lower` holds, said for `dest`.
fn known_failure(lower: &str, dest: &str) -> Option<String> {
    KNOWN_FAILURES.iter().find(|(words, _)| words.iter().any(|w| lower.contains(w))).map(|(_, said)| said(dest))
}

/// A run the person cancelled before anything changed on the machine.
fn cancelled(why: &str) -> Option<String> {
    why.strip_prefix("nothing was changed on ")
        .filter(|rest| !rest.contains(':'))
        .map(|rest| format!("Cancelled: nothing was changed on {rest}"))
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

/// `t` with its first letter small, unless it starts a word in capitals (`UDP`).
pub(super) fn lower_first(t: &str) -> String {
    let mut chars = t.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if !b.is_uppercase() => a.to_lowercase().chain(t.chars().skip(1)).collect(),
        _ => t.to_string(),
    }
}
