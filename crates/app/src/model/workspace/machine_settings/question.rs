//! The question a card's foot asks before removing or leaving a machine,
//! asked on the card itself, and its answer.

use super::super::{Effect, Workspace};
use super::{CardLine, Foot, foot};
use crate::language::Message;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{machines, refusals, sharing};
use crate::model::machines::{MachineId, MachineView};
use yori_client::SessionId;

/// The question a card's foot asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// "Remove build?": this home stops dialing it, its panes here close.
    Remove,
    /// "Leave kai-box?": every session it shares with this home is left for
    /// good, then this home stops dialing it.
    Leave,
    /// "Stop reaching kai-box?": only this home stops dialing it; its
    /// access there stays.
    RemoveAnyway,
}

impl Question {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Question::Remove => "remove",
            Question::Leave => "leave",
            Question::RemoveAnyway => "remove-anyway",
        }
    }

    /// The button that does it.
    pub fn confirm(self) -> Message {
        match self {
            Question::Remove | Question::RemoveAnyway => sharing::remove(),
            Question::Leave => machines::leave(),
        }
    }
}

/// Whether `m`'s card offers `question` now.
pub(super) fn offers(m: &MachineView, question: Question) -> bool {
    match foot(m) {
        Foot::Remove => question == Question::Remove,
        Foot::Leave => question == Question::Leave,
        Foot::LeaveOrRemoveAnyway => question != Question::Remove,
    }
}

impl Workspace {
    /// "Remove…", "Leave…" or "Remove anyway…" on a card: its foot
    /// asks first. Leaving a machine that isn't connected is refused at
    /// once, saying why: it has to answer.
    pub fn ask_on_card(&mut self, machine: &MachineId, question: Question) -> Result<(), Said> {
        self.uncopy();
        let m = self.machines.get(machine).ok_or_else(refusals::no_longer_dialed)?;
        if machine == self.machines.local_id() {
            return Err(refusals::not_this_machine().into());
        }
        if !offers(m, question) {
            return Err(refusals::not_offered(Theirs::name(&m.name), Theirs::code(question.as_str())).into());
        }
        if question == Question::Leave && !m.reach.answers() {
            let why: Said = refusals::leave_needs_it(Theirs::name(&m.name)).into();
            self.machine_settings.card(machine).foot = CardLine::refused(why.clone());
            return Err(why);
        }
        // One question at a time, and no field typed in meanwhile.
        for card in self.machine_settings.cards.values_mut() {
            card.asking = None;
        }
        self.machine_settings.typing = None;
        let card = self.machine_settings.card(machine);
        card.asking = Some(question);
        card.foot = None;
        self.machine_settings.reveal = Some(machine.clone());
        Ok(())
    }

    /// The question a card asks, in its words: each forgets the
    /// machine, so each says its chats go at once.
    pub fn card_question(&self, machine: &MachineId, question: Question) -> Option<Said> {
        let m = self.machines.get(machine)?;
        let (name, chats) = (Theirs::name(&m.name), machines::chats_deleted());
        let asked = match question {
            Question::Remove => match self.panes.values().filter(|p| &p.machine == machine).count() {
                0 => machines::remove_question(name, chats),
                open => machines::remove_question_open(name, open as u64, chats),
            },
            Question::Leave => {
                let sessions = Said::list_all(m.shared_sessions().into_iter().map(|r| Theirs::name(r.name).into()));
                let sessions = sessions.unwrap_or_else(|| machines::its_sessions().into());
                machines::leave_and_forget(machines::leave_question(sessions, name.clone()), name, chats)
            }
            Question::RemoveAnyway => machines::remove_anyway_question(name, chats),
        };
        Some(asked.into())
    }

    /// Cancel: the question goes, nothing done (Escape too).
    pub fn cancel_card_question(&mut self) {
        for card in self.machine_settings.cards.values_mut() {
            card.asking = None;
        }
    }

    /// The question answered yes: the machine's panes close here, as
    /// the sidebar's "Remove…" closes them, then it is left (every session
    /// it shares, for Leave) and forgotten. The card goes once the daemon
    /// says it no longer dials it.
    pub fn confirm_card_question(&mut self) -> Result<(), Said> {
        let Some((machine, question)) = self.machine_settings.asking().map(|(m, q)| (m.clone(), q)) else {
            return Ok(());
        };
        let m = self.machines.get(&machine).ok_or_else(refusals::no_longer_dialed)?;
        // What the card offers may have changed since it asked (the
        // machine reconnected, or refused this home): a question it no
        // longer offers is closed, nothing done.
        if !offers(m, question) {
            let why: Said = refusals::changed_meanwhile(Theirs::name(&m.name)).into();
            let card = self.machine_settings.card(&machine);
            card.asking = None;
            card.foot = CardLine::refused(why.clone());
            return Err(why);
        }
        let leave: Vec<SessionId> = match question {
            Question::Leave => m.shared_sessions().into_iter().map(|r| r.session).collect(),
            Question::Remove | Question::RemoveAnyway => Vec::new(),
        };
        if question == Question::Leave && !m.reach.answers() {
            let why: Said = refusals::leave_needs_it(Theirs::name(&m.name)).into();
            let card = self.machine_settings.card(&machine);
            card.asking = None;
            card.foot = CardLine::refused(why.clone());
            return Err(why);
        }
        let card = self.machine_settings.card(&machine);
        card.asking = None;
        card.removing = true;
        card.foot = None;
        self.hide_tabs_of(&machine, None);
        self.effects.retain(|e| !matches!(e, Effect::Leave { machine: m, .. } if *m == machine));
        self.effects.push(Effect::Forget { machine, leave, forget: true });
        Ok(())
    }

    /// Removing or leaving a machine was refused (the bridge's words):
    /// said on its card, while it has one, else in the footer.
    pub fn on_not_forgotten(&mut self, machine: &MachineId, why: Said) {
        match self.machine_settings.cards.get_mut(machine).filter(|c| c.removing) {
            Some(card) => {
                card.removing = false;
                card.foot = CardLine::refused(why.clone());
                if !self.settings_shown() {
                    self.say(why);
                }
            }
            None => self.say(why),
        }
    }
}
