//! The chats the app watches by itself, with no person asking: those this
//! home holds on a machine, and those of the sessions its listing gives
//! this app under the rule (a member's every session; an owner's shared
//! ones), so an owner's client opens a session's chat as soon as the
//! machine says it is shared, and a member stands where the chat says from
//! their join. At most [`MOST_OWN`] on a machine, held chats first, then the
//! listing's order; past it a chat is watched once a person opens it.

use super::super::super::chat::{ChatEffect, ChatKey, Chats, MOST_OWN, Watch};
use super::super::super::machines::{MachineId, SessionView};
use super::super::{Effect, Workspace};
use std::collections::BTreeSet;
use yori_client::{Role, SessionId};

impl Workspace {
    /// Machine `machine` listed its sessions, or said which chats this home
    /// holds there: the sessions that stopped meeting the rule leave the
    /// app's own, and the chats it doesn't watch yet are watched, room
    /// permitting. A chat it watched before is never opened again here.
    pub(in super::super) fn chat_listed(&mut self, machine: &MachineId) {
        let Some(order) = self.own_order(machine) else { return };
        let held = &self.chats.held[machine];
        let ruled: BTreeSet<&SessionId> =
            self.sessions_of(machine).iter().filter(|s| watched_by_itself(s)).map(|s| &s.id).collect();
        let stays =
            |key: &ChatKey| &key.machine != machine || ruled.contains(&key.session) || held.contains(&key.session);
        let own = self.chats.own.iter().filter(|key| stays(key)).cloned().collect();
        self.chats.own = own;
        self.watch_own(machine, &order, |chats, key| !chats.own.contains(key));
    }

    /// Machine `machine` was reached again: the app's own watches there
    /// that are over open again while their session is listed, room
    /// permitting, then the rest as a listing would.
    pub(super) fn own_chats_reached(&mut self, machine: &MachineId) {
        let Some(order) = self.own_order(machine) else { return };
        let listed: BTreeSet<SessionId> = self.sessions_of(machine).iter().map(|s| s.id.clone()).collect();
        self.watch_own(machine, &order, |chats, key| {
            let over = chats.get(key).is_some_and(|c| matches!(c.watch, Watch::Over(_)));
            !chats.own.contains(key) || (over && listed.contains(&key.session))
        });
    }

    /// The sessions whose chats the app watches by itself on `machine`, in
    /// the order they take its slots: the chats this home holds there, in
    /// the answer's order, then the listing's under the rule (a session in
    /// both comes twice: the app's own record, `own`, counts it once).
    /// `None` until the machine said which chats this home holds, so which
    /// take the slots never depends on which came first.
    fn own_order(&self, machine: &MachineId) -> Option<Vec<SessionId>> {
        let held = self.chats.held.get(machine)?;
        let ruled = self.sessions_of(machine).iter().filter(|s| watched_by_itself(s)).map(|s| &s.id);
        Some(held.iter().chain(ruled).cloned().collect())
    }

    /// Watch each chat of `order` that `wanted` picks and a person didn't
    /// open, while fewer than [`MOST_OWN`] of the app's own watch there;
    /// past that, the log says so once for the machine. One still watched
    /// from before (its session left the rule and came back) is the app's
    /// own again without taking a slot: it holds one already.
    fn watch_own(&mut self, machine: &MachineId, order: &[SessionId], wanted: impl Fn(&Chats, &ChatKey) -> bool) {
        let mut room = MOST_OWN.saturating_sub(own_watching(&self.chats, machine));
        for session in order {
            let key = ChatKey { machine: machine.clone(), session: session.clone() };
            if self.chats.by_person.contains(&key) {
                continue;
            }
            if self.chats.get(&key).is_some_and(|c| holds_a_channel(&c.watch)) {
                self.chats.own.insert(key);
                continue;
            }
            if !wanted(&self.chats, &key) {
                continue;
            }
            if room == 0 {
                return self.own_capped(machine);
            }
            self.open_chat(&key);
            self.chats.own.insert(key);
            room -= 1;
        }
    }

    /// The log says once for `machine` that the app watches no more by
    /// itself there.
    fn own_capped(&mut self, machine: &MachineId) {
        if !self.chats.capped.insert(machine.clone()) {
            return;
        }
        let name = self.machine_view(machine).map_or_else(|| machine.to_string(), |m| m.name.clone());
        let line = format!(
            "{name} has more chats than the app watches by itself ({MOST_OWN}): the rest are watched once opened"
        );
        self.effects.push(Effect::Chat(ChatEffect::Capped(line)));
    }
}

/// The rule: a session whose chat the app watches by itself (and whose pane bar
/// shows a chat button), as its machine lists it to this app: one it is a member
/// of (a Viewer or an Editor), or one it owns that is shared. One the launch
/// cache kept has no role, and isn't.
pub(super) fn watched_by_itself(session: &SessionView) -> bool {
    match session.listed_role() {
        Some(Role::Viewer | Role::Editor) => true,
        Some(Role::Owner) => session.shared,
        None => false,
    }
}

/// How many watches on `machine` the app opened by itself and that hold a
/// channel there: every one opening or open that a person didn't open,
/// whether or not its session still meets the rule (only a person and the
/// app itself open chats).
fn own_watching(chats: &Chats, machine: &MachineId) -> usize {
    chats
        .iter()
        .filter(|(key, c)| &key.machine == machine && !chats.by_person.contains(key) && holds_a_channel(&c.watch))
        .count()
}

/// Whether a watch holds a channel: opening or open.
fn holds_a_channel(watch: &Watch) -> bool {
    matches!(watch, Watch::Opening | Watch::Open)
}
