//! People with access to a session, as the Share dialog lists them: you, its machine's owners, its members and its unused invites.

use super::{Access, Share, ends_in};
use crate::model::machines::MachineId;
use crate::model::presence;
use crate::model::role_words::role_word;
use std::time::SystemTime;
use yori_client::{Fingerprint, Invite, InviteId, Role};

/// What kind of row of People with access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// This home: "You".
    You,
    /// Another device of the machine's owner: an Owner, no choice.
    Owner,
    /// A member with a role in this session: the role choice and Remove.
    Member,
    /// An unused invite: Revoke.
    Invite,
}

impl Kind {
    /// As `state` says it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::You => "you",
            Kind::Owner => "owner",
            Kind::Member => "member",
            Kind::Invite => "invite",
        }
    }
}

/// One row of People with access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// What it is.
    pub kind: Kind,
    /// Their name ("You" for this home), or "Key code, unused".
    pub name: String,
    /// Their key (none for an invite).
    pub key: Option<Fingerprint>,
    /// Their role here (an invite's: what it grants).
    pub role: Role,
    /// What they do now: "here · driving api/1", "here · watching", "not
    /// here"; this machine's or its name for you; an invite's time left.
    pub doing: String,
    /// The line under their name.
    pub sub: String,
    /// Their colour, an entry of the theme's `[members]`.
    pub colour: usize,
    /// Their initials.
    pub initials: String,
    /// An invite's id.
    pub invite: Option<InviteId>,
}

/// What a person does in `session` now, from its listing: "here · driving
/// api/1", "here · watching", "not here".
pub fn doing(session: Option<&crate::model::machines::SessionView>, key: &Fingerprint, machine: &MachineId) -> String {
    doing_of(session, |m| presence::key_of(m, machine).as_ref() == Some(key))
}

/// What the person whose connections `theirs` picks does in `session` now,
/// as [`doing`] says it: a key's, or every connection of the machine's
/// owners as one person.
pub fn doing_of(
    session: Option<&crate::model::machines::SessionView>,
    theirs: impl Fn(&yori_client::Member) -> bool,
) -> String {
    let Some(session) = session else { return "not here".into() };
    let mut driving = Vec::new();
    let mut here = false;
    for t in &session.terminals {
        if t.driver.as_ref().is_some_and(&theirs) {
            driving.push(format!("{}/{}", session.name, t.name));
        }
        here |= t.watchers.iter().any(&theirs) || t.driver.as_ref().is_some_and(&theirs);
    }
    match (here, driving.is_empty()) {
        (_, false) => format!("here · driving {}", driving.join(", ")),
        (true, true) => "here · watching".into(),
        (false, true) => "not here".into(),
    }
}

/// People with access to `share`'s session, in order: you; the
/// machine's other devices (owners); each member with a role in it; then
/// its unused invites. `access` is who has access as last read, `local`
/// this home's machine (its key), `session` its listing.
pub fn people(
    share: &Share,
    access: Option<&Access>,
    local: &MachineId,
    session: Option<&crate::model::machines::SessionView>,
    now: SystemTime,
) -> Vec<Person> {
    let you = Fingerprint::parse(local.as_str());
    let mut rows = vec![you_row(share, you, &share.machine == local)];
    if let Some(access) = access {
        rows.extend(owner_rows(share, access, you, session));
        rows.extend(member_rows(share, access, session));
        rows.extend(invite_rows(share, access, now));
    }
    // Colours and initials as everywhere: among the
    // session's people, each person's own.
    let present = session.map(|s| presence::session_people(s, &share.machine)).unwrap_or_default();
    mark(&mut rows, &present, &share.machine_name);
    rows
}

/// A row of `kind`, its colour and initials not given yet and nothing said
/// of what it does.
fn row(kind: Kind, name: String, key: Option<Fingerprint>, role: Role) -> Person {
    Person {
        kind,
        name,
        key,
        role,
        doing: String::new(),
        sub: String::new(),
        colour: 0,
        initials: String::new(),
        invite: None,
    }
}

/// Your row: an owner, on this machine or the session's.
fn you_row(share: &Share, you: Option<Fingerprint>, this_machine: bool) -> Person {
    let where_you = if this_machine { "this machine".to_string() } else { share.machine_name.clone() };
    let sub = format!("owner · {where_you}");
    Person { doing: where_you, sub, ..row(Kind::You, "You".into(), you, Role::Owner) }
}

/// The machine's other devices, each an owner.
fn owner_rows(
    share: &Share,
    access: &Access,
    you: Option<Fingerprint>,
    session: Option<&crate::model::machines::SessionView>,
) -> Vec<Person> {
    let mut rows = Vec::new();
    for d in access.trusted.devices.iter().filter(|d| Some(d.fingerprint) != you) {
        let now_doing = doing(session, &d.fingerprint, &share.machine);
        let sub = format!("owner · {now_doing} · key {}", d.fingerprint.short());
        rows.push(Person {
            doing: now_doing,
            sub,
            ..row(Kind::Owner, d.name.clone(), Some(d.fingerprint), Role::Owner)
        });
    }
    rows
}

/// Each member with a role in the session.
fn member_rows(share: &Share, access: &Access, session: Option<&crate::model::machines::SessionView>) -> Vec<Person> {
    let mut rows = Vec::new();
    for m in &access.trusted.members {
        let Some(given) = m.sessions.iter().find(|g| g.session == share.session) else { continue };
        let now_doing = doing(session, &m.fingerprint, &share.machine);
        let sub = format!("{} · {now_doing} · key {}", role_word(given.role), m.fingerprint.short());
        rows.push(Person {
            doing: now_doing,
            sub,
            ..row(Kind::Member, m.name.clone(), Some(m.fingerprint), given.role)
        });
    }
    rows
}

/// The session's unused invites, the soonest to end first.
fn invite_rows(share: &Share, access: &Access, now: SystemTime) -> Vec<Person> {
    let mut invites: Vec<&Invite> = access.invites.iter().filter(|i| i.session == share.session).collect();
    invites.sort_by_key(|i| i.expires);
    let mut rows = Vec::new();
    for i in invites {
        let can = if i.role == Role::Editor { "can drive" } else { "watch only" };
        let left = ends_in(i.expires, now);
        let sub = format!("{can} · {left}");
        let invite = Some(i.id);
        rows.push(Person { doing: left, sub, invite, ..row(Kind::Invite, "Key code, unused".into(), None, i.role) });
    }
    rows
}

/// Each row's colour and initials, among the session's people (`present`):
/// yours as the session's machine names you, where its listing does, else
/// from the machine's name (`machine_name`).
fn mark(rows: &mut [Person], present: &[(Fingerprint, String)], machine_name: &str) {
    let named: Vec<(Fingerprint, String)> = rows
        .iter()
        .filter_map(|r| Some((r.key?, if r.kind == Kind::You { String::new() } else { r.name.clone() })))
        .collect();
    let initials = presence::initials(&named.iter().filter(|(_, n)| !n.is_empty()).cloned().collect::<Vec<_>>());
    for r in rows {
        let Some(key) = r.key else { continue };
        r.colour = presence::colour_of(&key, present);
        r.initials = match r.kind {
            // Yours as the session's machine names you, where its listing does.
            Kind::You => present
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, n)| presence::initial(n))
                .unwrap_or_else(|| presence::initial(machine_name)),
            _ => initials.get(&key).cloned().unwrap_or_else(|| presence::initial(&r.name)),
        };
    }
}
