//! Who is in a session's chat, as people with their devices: each device in the
//! chat, waiting or held back, grouped by who it is as the session's machine
//! says (`ChatStatus::roles`, D26: every device of an owner of the machine is
//! one person; a member is their key), each person with their role, each
//! device with its name here, its fingerprint and what it is now.

use super::Chat;
use crate::language::messages::panes;
use crate::language::{Said, Theirs};
use crate::model::machines::MachineId;
use crate::model::presence;
use yori_client::chat::DeviceKey;
use yori_client::history::words::Local;
use yori_client::session_chat::{DeviceName, Happened, Placed};
use yori_client::{Fingerprint, Role};

/// One person in the chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// Their name: the machine's for its owners, a member's device's.
    pub name: String,
    /// It is this home's person.
    pub you: bool,
    /// Their role in the session; `None` for a device in the chat whose
    /// role is gone (the machine asks the chat to take it out).
    pub role: Option<Role>,
    /// The key their colour and initials go by: the machine's for its
    /// owners, a member's own.
    pub key: Fingerprint,
    /// Their colour: an entry of the theme's member colours.
    pub colour: usize,
    /// Their initials.
    pub initials: String,
    /// Their devices in the chat, waiting or held back.
    pub devices: Vec<Device>,
}

impl Person {
    /// What the panel calls them: "you", or their name.
    pub fn called(&self) -> Said {
        if self.you { panes::you().into() } else { Theirs::name(&self.name).into() }
    }
}

/// One device of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Its device key.
    pub key: DeviceKey,
    /// Its name here and fingerprint.
    pub name: DeviceName,
    /// Its dot.
    pub dot: Dot,
    /// What it is now, at the row's right.
    pub now: Now,
}

/// A device's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    /// In the chat, a window of it in the session now (presence).
    Here,
    /// In the chat, no window of it in the session now.
    Away,
    /// Waiting to be let in, or held back.
    Waiting,
}

/// What a device is now, said at its row's right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Now {
    /// This device.
    ThisDevice,
    /// Nothing to say.
    Nothing,
    /// In the chat, no window of it in the session now.
    Away,
    /// It joined today, at this time.
    Joined(String),
    /// It waits, and this home may add it: the Add button (`asking` while
    /// its add is under way).
    Add {
        /// Its add is under way.
        asking: bool,
    },
    /// It waits, and this home's client lets it in by itself.
    BeingLetIn,
    /// It waits for an owner's device to add it.
    Waits,
    /// Held back from being let in again, for this many ms more.
    HeldBack(u64),
}

/// What [`people`] goes by besides the chat.
pub struct Around<'a> {
    /// The session's machine, and its name.
    pub machine: (&'a MachineId, &'a str),
    /// The keys with a window in the session now (its presence).
    pub here: &'a [Fingerprint],
    /// Now, by this machine's clock (ms since 1970): which day is today.
    pub now: u64,
    /// This home is an owner of the session's machine, as the session's
    /// listing says (its role there).
    pub owner: bool,
}

/// The chat's people, this home's first, then the machine's owners, then
/// the members in the order the machine listed their devices.
pub fn people(chat: &Chat, around: &Around) -> Vec<Person> {
    let (Some(status), Some(names)) = (&chat.status, &chat.names) else { return Vec::new() };
    let role_of = |d: &DeviceKey| status.roles.iter().find(|(k, _)| k == d).map(|(_, r)| *r);
    let mut out: Vec<Person> = Vec::new();
    let every = status.devices.iter().chain(&status.waiting).chain(status.held_back.iter().map(|h| &h.device));
    for key in every {
        let role = role_of(key);
        let name = names.of_device(key);
        let device = Device { key: *key, dot: dot(chat, key, &name, around), now: now(chat, key, &name, around), name };
        let owner = role == Some(Role::Owner);
        let found = out.iter_mut().find(|p| owner && p.role == Some(Role::Owner));
        match found {
            Some(person) => person.devices.push(device),
            None => out.push(person_of(device, role, owner && around.owner, around)),
        }
    }
    out.sort_by_key(|p| (!p.you, p.role != Some(Role::Owner)));
    paint(&mut out);
    out
}

fn person_of(device: Device, role: Option<Role>, owners_are_you: bool, around: &Around) -> Person {
    let owner = role == Some(Role::Owner);
    let (name, key) = match owner {
        true => (around.machine.1.to_string(), Fingerprint::parse(around.machine.0.as_str())),
        false => (super::words::name_of(&device.name).unwrap_or_else(|| device.name.fingerprint.short()), None),
    };
    let you = if owner { owners_are_you } else { device.name.you };
    let key = key.unwrap_or(device.name.fingerprint);
    Person { name, you, role, key, colour: 0, initials: String::new(), devices: vec![device] }
}

/// Each person's colour and initials, as presence gives them among the
/// chat's people.
fn paint(people: &mut [Person]) {
    let colours = presence::colours(people.iter().map(|p| p.key));
    let named: Vec<(Fingerprint, String)> = people.iter().map(|p| (p.key, p.name.clone())).collect();
    let initials = presence::initials(&named);
    for p in people {
        p.colour = colours.get(&p.key).copied().unwrap_or(0);
        p.initials = initials.get(&p.key).cloned().unwrap_or_else(|| presence::initial(&p.name));
    }
}

fn dot(chat: &Chat, key: &DeviceKey, name: &DeviceName, around: &Around) -> Dot {
    let status = chat.status.as_ref();
    let in_chat = status.is_some_and(|s| s.devices.contains(key));
    match (in_chat, name.you || around.here.contains(&name.fingerprint)) {
        (false, _) => Dot::Waiting,
        (true, true) => Dot::Here,
        (true, false) => Dot::Away,
    }
}

fn now(chat: &Chat, key: &DeviceKey, name: &DeviceName, around: &Around) -> Now {
    let Some(status) = &chat.status else { return Now::Nothing };
    if let Some(held) = status.held_back.iter().find(|h| &h.device == key) {
        return Now::HeldBack(held.remaining);
    }
    if status.waiting.contains(key) {
        return waiting(chat, key, around.owner);
    }
    if name.you {
        return Now::ThisDevice;
    }
    if !around.here.contains(&name.fingerprint) {
        return Now::Away;
    }
    joined_today(chat, key, around.now).map_or(Now::Nothing, Now::Joined)
}

/// When `device` last joined the chat, if that was today by this machine's
/// clock ("14:01", the machine's time for the join).
fn joined_today(chat: &Chat, device: &DeviceKey, now: u64) -> Option<String> {
    let today = Local::of(now).date();
    chat.entries().iter().rev().find_map(|e| match (&e.what, e.placed) {
        (Happened::Joined { device: d, .. }, Placed::Ordered { at, .. }) if d == device => {
            let local = Local::of(at);
            (local.date() == today).then(|| local.time())
        }
        _ => None,
    })
}

fn waiting(chat: &Chat, key: &DeviceKey, owner: bool) -> Now {
    let Some(status) = &chat.status else { return Now::Nothing };
    if status.adding.contains(key) {
        return Now::BeingLetIn;
    }
    match chat.may_add(owner) {
        true => Now::Add { asking: chat.asking == Some(super::Asking::Add(*key)) },
        false => Now::Waits,
    }
}

impl Chat {
    /// Whether this home may add a waiting device: it is in the chat, and
    /// an owner of the session's machine (`owner`, as the session's
    /// listing says; a courtesy: the machine refuses anyone else).
    pub fn may_add(&self, owner: bool) -> bool {
        owner && self.standing() == Some(yori_client::session_chat::Standing::Inside)
    }
}
