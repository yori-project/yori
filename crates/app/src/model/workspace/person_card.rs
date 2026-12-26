//! The person card in a window: opened from an avatar or "+N", what it
//! says from what the daemon told, and closed. [`asks`] is what its
//! buttons ask of the daemon and the answers; [`drawn`] whom each place
//! draws.

mod asks;
mod drawn;
#[cfg(test)]
mod tests;

use super::super::machines::Unreachable;
use super::super::person_card::{Drawn, Facts, Open, PersonCard, Place, Shown, shown};
use super::Workspace;
use yori_client::Fingerprint;

impl Workspace {
    /// A click on an avatar or "+N" at `place`: its card, or its list, in
    /// place of whatever menu or card is open. Nothing for a key the place
    /// doesn't draw now, or a "+N" with nobody past it.
    pub fn open_person(&mut self, place: Place) {
        let open = if place.is_more() {
            if self.more_people(&place).is_empty() {
                return;
            }
            Open::List { more: place }
        } else {
            if self.drawn(&place).is_none() {
                return;
            }
            Open::Card(PersonCard::new(place.clone(), place))
        };
        let win = self.win_mut();
        win.jump = None;
        win.new_tab_menu = None;
        win.pane_menu = None;
        win.ssh_card = None;
        win.switcher = None;
        win.dropdown = None;
        win.person_card = Some(open);
    }

    /// A name in the open list: that person's card, drawn at the list's
    /// "+N".
    pub fn open_person_from_list(&mut self, of: Place) {
        let Some(Open::List { more }) = self.win().person_card.clone() else { return };
        if self.drawn(&of).is_none() {
            return;
        }
        self.win_mut().person_card = Some(Open::Card(PersonCard::new(of, more)));
    }

    /// Close the window's card or list.
    pub fn close_person_card(&mut self) {
        self.win_mut().person_card = None;
    }

    /// Escape on the card: out of a Remove being asked, else closed.
    pub fn person_card_escape(&mut self) {
        if !self.person_card_keep() {
            self.close_person_card();
        }
    }

    /// The window's card: whom it is of and what it says now; `None`
    /// while no card is open or its place no longer draws them.
    pub fn person_card_shown(&self) -> Option<(Drawn, Shown)> {
        let Some(Open::Card(card)) = &self.win().person_card else { return None };
        let drawn = self.drawn(&card.of)?;
        let shown = self.shown_of(&drawn);
        Some((drawn, shown))
    }

    /// What a card of `drawn` says, from the session's listing, who has
    /// access as read, the chat's roles and whether its machine answers.
    fn shown_of(&self, drawn: &Drawn) -> Shown {
        let machine = self.machines.get(&drawn.machine);
        let listing = self.sessions_of(&drawn.machine).iter().find(|s| s.id == drawn.session);
        let viewer_owns = machine.is_some_and(|m| !m.is_shared());
        let looking = drawn.looking_in.and_then(|p| self.panes.get(&p)).map(|p| p.presence.looking.as_slice());
        let facts = Facts {
            machine_name: machine.map_or("", |m| m.name.as_str()),
            session_name: listing.map_or(drawn.session.as_str(), |s| s.name.as_str()),
            viewer_owns,
            listing,
            access: self.access_of(&drawn.machine).filter(|_| viewer_owns),
            chat_roles: self.chat_roles(drawn),
            looking: looking.unwrap_or_default(),
            unreachable: machine.and_then(|m| Some(Unreachable::of(&m.reach)?.words(&m.name).into())),
        };
        shown(drawn, &facts)
    }

    /// The roles the session's chat gives its people, by key.
    fn chat_roles(&self, drawn: &Drawn) -> Vec<(Fingerprint, yori_client::Role)> {
        let key = super::super::chat::ChatKey { machine: drawn.machine.clone(), session: drawn.session.clone() };
        let people = self.chat_people(&key, now_ms());
        people.into_iter().filter_map(|p| Some((p.key, p.role?))).collect()
    }
}

/// Now, by this machine's clock, in ms since 1970: what a chat's people
/// reckon "today" from.
fn now_ms() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}
