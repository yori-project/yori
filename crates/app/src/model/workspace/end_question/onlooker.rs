//! Who is on a terminal besides this app's own connection, as a question
//! about ending it names them: the one rule the question and a refusal's
//! answer both follow, so the words name exactly whom the daemon counts.

use yori_client::{Member, PersonId, Role, Terminal, Watcher};

/// Someone a question about ending a terminal names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Onlooker {
    /// What they are called: a member's name, the machine's name for its
    /// owners, a device's name for one of your own.
    pub name: String,
    /// Whose they are.
    pub who: Who,
    /// Whom a checked end counts them as; `None` from a daemon that can't
    /// check an end, which names them only in its listing.
    pub id: Option<PersonId>,
}

/// Whose connection an [`Onlooker`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// Another person: a member, or a machine's owners as one person.
    Person,
    /// One of your own other devices: "your laptop".
    YourDevice,
    /// Another window on this same device (a `yori attach` here).
    WindowHere,
}

/// Everyone on `t` but this connection, in the listing's order: as its
/// daemon counts them ([`Terminal::others`]) when it says how it counts
/// each watcher; else by the listing's names, one per person, this
/// person's own connections left out and the machine's owners called
/// `owners`.
pub fn onlookers_of(t: &Terminal, owners: &str) -> Vec<Onlooker> {
    let counted = t.watchers.iter().filter(|m| !m.this_connection).all(|m| m.counted_as.is_some());
    if counted {
        return t.others().into_iter().map(|w| onlooker_of(t, w)).collect();
    }
    let mut on: Vec<Onlooker> = Vec::new();
    for m in t.watchers.iter().chain(t.driver.iter()).filter(|m| !m.is_you) {
        let name = if m.role == Role::Owner { owners.to_string() } else { m.name.clone() };
        let o = Onlooker { name, who: Who::Person, id: None };
        if !on.contains(&o) {
            on.push(o);
        }
    }
    on
}

/// `w`, someone a checked end counts on `t`: one of your own connections
/// is another window here when it is on this device (the same key, or
/// both on the machine's own socket), else your other device.
pub fn onlooker_of(t: &Terminal, w: Watcher) -> Onlooker {
    let who = match w.id {
        PersonId::Connection(id) => match t.watchers.iter().find(|m| m.id == id) {
            Some(m) if m.is_you && on_this_device(t, m) => Who::WindowHere,
            Some(m) if m.is_you => Who::YourDevice,
            _ => Who::Person,
        },
        PersonId::Owners | PersonId::Member(_) => Who::Person,
    };
    Onlooker { name: w.name, who, id: Some(w.id) }
}

/// Whether `m` is on the same device as this connection.
fn on_this_device(t: &Terminal, m: &Member) -> bool {
    t.watchers.iter().find(|w| w.this_connection).is_some_and(|me| me.fingerprint == m.fingerprint)
}

#[cfg(test)]
mod tests;
