//! People with access to a session, as the Share dialog lists them: you, its machine's owners, its members and its unused invites.

use super::{Access, Share, ends_in};
use crate::language::messages::{sharing, sidebar, words};
use crate::language::{Message, Said, Theirs};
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
    /// The name their machine gives them; none for this home or an invite
    /// ([`Person::called`] is what the row says).
    pub name: String,
    /// Their key (none for an invite).
    pub key: Option<Fingerprint>,
    /// Their role here (an invite's: what it grants).
    pub role: Role,
    /// What they do now: "here · driving api/1", "here · watching", "not
    /// here"; this machine's or its name for you; an invite's time left.
    pub doing: Said,
    /// The line under their name.
    pub sub: Said,
    /// Their colour, an entry of the theme's `[members]`.
    pub colour: usize,
    /// Their initials.
    pub initials: String,
    /// An invite's id.
    pub invite: Option<InviteId>,
}

impl Person {
    /// What their row calls them: "You" for this home, "Key code, unused"
    /// for an invite, else their name.
    pub fn called(&self) -> Said {
        match self.kind {
            Kind::You => sharing::you().into(),
            Kind::Invite => sharing::unused_code().into(),
            Kind::Owner | Kind::Member => Theirs::name(&self.name).into(),
        }
    }
}

/// What a person does in `session` now, from its listing: "here · driving
/// api/1", "here · watching", "not here".
pub fn doing(session: Option<&crate::model::machines::SessionView>, key: &Fingerprint, machine: &MachineId) -> Said {
    doing_of(session, |m| presence::key_of(m, machine).as_ref() == Some(key))
}

/// What the person whose connections `theirs` picks does in `session` now,
/// as [`doing`] says it: a key's, or every connection of the machine's
/// owners as one person.
pub fn doing_of(
    session: Option<&crate::model::machines::SessionView>,
    theirs: impl Fn(&yori_client::Member) -> bool,
) -> Said {
    let Some(session) = session else { return sharing::not_here().into() };
    let mut driving = Vec::new();
    let mut here = false;
    for t in &session.terminals {
        if t.driver.as_ref().is_some_and(&theirs) {
            driving.push(Theirs::name(format!("{}/{}", session.name, t.name)).into());
        }
        here |= t.watchers.iter().any(&theirs) || t.driver.as_ref().is_some_and(&theirs);
    }
    match (here, Said::list(driving)) {
        (_, Some(driving)) => words::joined(sharing::here(), sharing::driving(driving)).into(),
        (true, None) => words::joined(sharing::here(), sharing::watches()).into(),
        (false, None) => sharing::not_here().into(),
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

/// The row of a person who is `doing` that, their line under their name
/// `sub`, their colour and initials not given yet.
fn row(kind: Kind, (key, role): (Option<Fingerprint>, Role), doing: Said, sub: Message) -> Person {
    Person {
        kind,
        name: String::new(),
        key,
        role,
        doing,
        sub: sub.into(),
        colour: 0,
        initials: String::new(),
        invite: None,
    }
}

/// Your row: an owner, on this machine or the session's.
fn you_row(share: &Share, you: Option<Fingerprint>, this_machine: bool) -> Person {
    let where_you = share.where_said(this_machine);
    let sub = words::joined(role_word(Role::Owner), where_you.clone());
    row(Kind::You, (you, Role::Owner), where_you, sub)
}

/// Someone else's row: "editor · here · watching · key 4f2c…a91e" under
/// their name.
fn someone(kind: Kind, name: &str, (key, role): (Fingerprint, Role), doing: Said) -> Person {
    let who = words::joined(role_word(role), doing.clone());
    let sub = words::joined(who, sharing::key(Theirs::id(key.short())));
    Person { name: name.to_string(), ..row(kind, (Some(key), role), doing, sub) }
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
        rows.push(someone(Kind::Owner, &d.name, (d.fingerprint, Role::Owner), now_doing));
    }
    rows
}

/// Each member with a role in the session.
fn member_rows(share: &Share, access: &Access, session: Option<&crate::model::machines::SessionView>) -> Vec<Person> {
    let mut rows = Vec::new();
    for m in &access.trusted.members {
        let Some(given) = m.sessions.iter().find(|g| g.session == share.session) else { continue };
        let now_doing = doing(session, &m.fingerprint, &share.machine);
        rows.push(someone(Kind::Member, &m.name, (m.fingerprint, given.role), now_doing));
    }
    rows
}

/// The session's unused invites, the soonest to end first.
fn invite_rows(share: &Share, access: &Access, now: SystemTime) -> Vec<Person> {
    let mut invites: Vec<&Invite> = access.invites.iter().filter(|i| i.session == share.session).collect();
    invites.sort_by_key(|i| i.expires);
    let mut rows = Vec::new();
    for i in invites {
        let can = if i.role == Role::Editor { sharing::may_drive() } else { sidebar::watch_only() };
        let left = ends_in(i.expires, now);
        let sub = words::joined(can, left.clone());
        rows.push(Person { invite: Some(i.id), ..row(Kind::Invite, (None, i.role), left.into(), sub) });
    }
    rows
}

/// Each row's colour and initials, among the session's people (`present`):
/// yours as the session's machine names you, where its listing does, else
/// from the machine's name (`machine_name`).
fn mark(rows: &mut [Person], present: &[(Fingerprint, String)], machine_name: &str) {
    let named: Vec<(Fingerprint, String)> = rows.iter().filter_map(|r| Some((r.key?, r.name.clone()))).collect();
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
