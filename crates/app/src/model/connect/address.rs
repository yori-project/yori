//! SSH addresses: the hosts suggested from `~/.ssh/config`, and what can't
//! be an address or a machine's name.

use super::{Connect, FieldId, MAX_SUGGESTIONS, Page};

/// `~/.ssh/config`'s `Host` names without wildcards (`*`, `?`) or
/// negations (`!`), in order, each once, at most [`MAX_SUGGESTIONS`].
/// `Match` blocks and `Include`d files are not followed: suggestions only.
pub fn ssh_hosts(config: &str) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for name in config.lines().flat_map(host_names) {
        if is_plain_host(name) && !hosts.iter().any(|h| h == name) && hosts.len() < MAX_SUGGESTIONS {
            hosts.push(name.to_string());
        }
    }
    hosts
}

/// The names a `Host` line gives, quotes taken off, up to its comment;
/// none for any other line.
fn host_names(line: &str) -> impl Iterator<Item = &str> {
    let line = line.trim();
    let (word, rest) = line.split_once(|c: char| c.is_whitespace() || c == '=').unwrap_or((line, ""));
    let rest = if word.eq_ignore_ascii_case("host") { rest.split('#').next().unwrap_or_default() } else { "" };
    rest.trim_start_matches(|c: char| c.is_whitespace() || c == '=')
        .split_whitespace()
        .map(|name| name.trim_matches('"'))
}

/// A host's name by itself: no pattern, negation or option, printable ASCII only.
fn is_plain_host(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['*', '?', '!', '='])
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_graphic())
}

/// Why `address` can't be what ssh goes to, if it can't: empty, with
/// spaces, or an option (`-oProxyCommand=…`) instead of a destination.
pub(super) fn refuse_address(address: &str) -> Option<String> {
    if address.is_empty() {
        return Some("where is it? type its SSH address (`user@host`, or a host from your ssh config)".into());
    }
    if address.starts_with('-') {
        return Some(format!("`{address}` isn't an address: it starts with `-`"));
    }
    if address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Some("an SSH address has no spaces (`user@host`)".into());
    }
    None
}

/// Why `name` can't be what a machine is called, if it can't.
pub(super) fn refuse_name(name: &str) -> Option<String> {
    if name.starts_with('-') {
        return Some(format!("`{name}` can't be a name: it starts with `-`"));
    }
    if name.chars().any(|c| c.is_control() || c == '/' || c == ':') {
        return Some("a machine's name has no `/`, `:` or control characters".into());
    }
    None
}

/// Whether the SSH address `ssh` is `host` (`host`, or `user@host`).
pub fn is_host(ssh: &str, host: &str) -> bool {
    ssh == host || ssh.rsplit_once('@').is_some_and(|(_, h)| h == host)
}
impl Connect {
    /// A suggestion was picked: the address becomes it.
    pub fn suggest(&mut self, host: &str) -> Result<(), String> {
        if !self.hosts.iter().any(|h| h == host) {
            return Err(format!("{host:?} isn't one of the suggestions"));
        }
        self.page = Page::List;
        self.fields.insert(FieldId::Address, host.to_string());
        self.editing = Some(FieldId::Address);
        Ok(())
    }

    /// The suggestions for the address field: the hosts that start with
    /// what's typed (all of them while it's empty), not the one typed.
    pub fn suggestions(&self) -> Vec<&str> {
        let typed = self.field(FieldId::Address).trim();
        self.hosts.iter().map(String::as_str).filter(|h| h.starts_with(typed) && *h != typed).collect()
    }
}
