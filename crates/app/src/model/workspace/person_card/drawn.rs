//! Whom each place draws now, as that place draws them: the pane bar, a
//! sidebar row, the "Shared with you" owner, the driver's ask card, the
//! chat's sender groups and people view, and the history tab. A card
//! takes its avatar from here, so it shows the avatar clicked, and finds
//! nobody once that key isn't drawn there.

use super::super::super::chat::ChatKey;
use super::super::super::layout::PaneId;
use super::super::super::machines::MachineId;
use super::super::super::panebar;
use super::super::super::person_card::{Drawn, Place, SidebarRow};
use super::super::super::presence::{self, Avatar, DRAWN};
use super::super::Workspace;
use super::now_ms;
use yori_client::session_chat::MessageNumber;
use yori_client::{Fingerprint, Role, SessionId};

impl Workspace {
    /// The machine of the session `place` is in.
    pub fn place_machine(&self, place: &Place) -> Option<MachineId> {
        match place {
            Place::PaneBar { pane, .. } | Place::PaneBarMore { pane } | Place::Asker { pane, .. } => {
                Some(self.panes.get(pane)?.machine.clone())
            }
            Place::History { pane, .. } => Some(self.history.get(pane)?.machine.clone()),
            Place::Session { machine, .. }
            | Place::SessionMore { machine, .. }
            | Place::SharedOwner { machine, .. } => Some(machine.clone()),
            Place::ChatSender { chat, .. } | Place::ChatPerson { chat, .. } => Some(chat.machine.clone()),
        }
    }

    /// Whom `place` draws now, as it draws them; `None` once it doesn't
    /// draw that key (or is a "+N").
    pub fn drawn(&self, place: &Place) -> Option<Drawn> {
        match place {
            Place::PaneBar { pane, key } => self.drawn_in_bar(*pane, key),
            Place::Asker { pane, key } => {
                let p = self.panes.get(pane)?;
                let a = panebar::asker(self, p).filter(|a| a.key == Some(*key))?;
                of_avatar(&a, p.machine.clone(), p.session.clone()?, None)
            }
            Place::Session { machine, session, row, key } => {
                let others = self.row_people(machine, session, row)?;
                let a = others.into_iter().find(|a| a.key == Some(*key))?;
                of_avatar(&a, machine.clone(), session.clone(), None)
            }
            Place::SharedOwner { machine, session } => self.drawn_owner(machine, session),
            Place::ChatSender { chat, first } => self.drawn_sender(chat, first),
            Place::ChatPerson { chat, key } => self.drawn_chat_person(chat, key),
            Place::History { pane, entry, key } => self.drawn_in_history(*pane, *entry, key),
            Place::PaneBarMore { .. } | Place::SessionMore { .. } => None,
        }
    }

    /// "+N"'s people: those past the avatars drawn there, each with the
    /// place that draws them.
    pub fn more_people(&self, more: &Place) -> Vec<(Place, Avatar)> {
        let (people, place): (Vec<Avatar>, Box<dyn Fn(Fingerprint) -> Place + '_>) = match more {
            Place::PaneBarMore { pane } => {
                let Some(p) = self.panes.get(pane) else { return Vec::new() };
                (panebar::people(self, p), Box::new(|key| Place::PaneBar { pane: *pane, key }))
            }
            Place::SessionMore { machine, session, row } => {
                let Some(others) = self.row_people(machine, session, row) else { return Vec::new() };
                let (machine, session, row) = (machine.clone(), session.clone(), row.clone());
                let of = move |key| Place::Session {
                    machine: machine.clone(),
                    session: session.clone(),
                    row: row.clone(),
                    key,
                };
                (others, Box::new(of))
            }
            _ => return Vec::new(),
        };
        people.into_iter().skip(DRAWN).filter_map(|a| Some((place(a.key?), a))).collect()
    }

    /// The others in `session` a sidebar row of it draws: none once that
    /// row's terminal isn't listed in it.
    fn row_people(&self, machine: &MachineId, session: &SessionId, row: &SidebarRow) -> Option<Vec<Avatar>> {
        let listed = self.sessions_of(machine).iter().find(|s| &s.id == session)?;
        if let Some(terminal) = &row.terminal
            && !listed.terminals.iter().any(|t| &t.id == terminal)
        {
            return None;
        }
        Some(presence::others_in(listed, machine, self.machines.local_id()))
    }

    fn drawn_in_bar(&self, pane: PaneId, key: &Fingerprint) -> Option<Drawn> {
        let p = self.panes.get(&pane)?;
        let a = panebar::people(self, p).into_iter().find(|a| a.key == Some(*key))?;
        of_avatar(&a, p.machine.clone(), p.session.clone()?, Some(pane))
    }

    /// The owner of a machine that shares `session` with you, while
    /// "Shared with you" draws its row.
    fn drawn_owner(&self, machine: &MachineId, session: &SessionId) -> Option<Drawn> {
        let m = self.machines.get(machine)?;
        if !m.shared_sessions().iter().any(|r| &r.session == session) {
            return None;
        }
        let listed = m.sessions.iter().find(|s| &s.id == session);
        let a = presence::owner_of(&m.name, machine, listed)?;
        Some(Drawn { owners: true, ..of_avatar(&a, machine.clone(), session.clone(), None)? })
    }

    /// The sender of the group `first` starts, as its avatar draws them:
    /// their person's key where that person is an owner (the machine's
    /// owners are one person), else their device's own. None once the
    /// chat holds no such message.
    fn drawn_sender(&self, chat: &ChatKey, first: &MessageNumber) -> Option<Drawn> {
        let held = self.chats.get(chat)?;
        if !held.entries().iter().any(|e| e.number() == Some(first)) {
            return None;
        }
        let (names, device) = (held.names.as_ref()?, &first.sender);
        let people = self.chat_people(chat, now_ms());
        let face = super::super::chat::face_of(Some(names), &people, device);
        let person = people.iter().find(|p| p.devices.iter().any(|d| &d.key == device));
        let owners = person.is_some_and(|p| p.role == Some(Role::Owner));
        let name = names.of_device(device);
        Some(Drawn {
            machine: chat.machine.clone(),
            session: chat.session.clone(),
            key: person.filter(|_| owners).map_or(name.fingerprint, |p| p.key),
            name: face.name,
            initials: face.initials,
            colour: face.colour,
            you: person.map_or(name.you, |p| p.you),
            owners,
            looking_in: None,
        })
    }

    fn drawn_chat_person(&self, chat: &ChatKey, key: &Fingerprint) -> Option<Drawn> {
        let people = self.chat_people(chat, now_ms());
        let p = people.iter().find(|p| &p.key == key)?;
        Some(Drawn {
            machine: chat.machine.clone(),
            session: chat.session.clone(),
            key: p.key,
            name: p.name.clone(),
            initials: p.initials.clone(),
            colour: p.colour,
            you: p.you,
            owners: p.role == Some(Role::Owner),
            looking_in: None,
        })
    }

    fn drawn_in_history(&self, pane: PaneId, entry: u64, key: &Fingerprint) -> Option<Drawn> {
        let v = self.history.get(&pane)?;
        let lines = v.lines();
        let line = lines.iter().find(|l| l.entry.number == entry)?;
        let face = line.people.iter().find(|f| f.key == Some(*key))?;
        let colours = self.history_colours(v, &lines);
        Some(Drawn {
            machine: v.machine.clone(),
            session: v.session.clone(),
            key: *key,
            name: face.name.clone(),
            initials: face.initials.clone(),
            colour: super::super::history_colour(face, &colours),
            you: MachineId::of(key) == *self.machines.local_id(),
            owners: false,
            looking_in: None,
        })
    }
}

/// A person as an avatar draws them, in `session` on `machine`, in the bar
/// of `looking_in` if it is a pane bar's.
fn of_avatar(a: &Avatar, machine: MachineId, session: SessionId, looking_in: Option<PaneId>) -> Option<Drawn> {
    Some(Drawn {
        machine,
        session,
        key: a.key?,
        name: a.name.clone(),
        initials: a.initials.clone(),
        colour: a.colour,
        you: a.you,
        owners: false,
        looking_in,
    })
}
