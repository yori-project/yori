//! The question a card's foot asks before removing or leaving a machine,
//! asked on the card itself, and its answer.

use super::super::{Effect, Workspace};
use super::{CardLine, Foot, foot};
use crate::language::Said;
use crate::model::machines::{MachineId, MachineView};
use yori_client::SessionId;

/// What forgetting a machine does to this home's chats, said in every
/// question before it forgets one.
pub const CHATS_DELETED: &str = "This home's chats of its sessions are deleted at once.";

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
    pub fn confirm(self) -> &'static str {
        match self {
            Question::Remove | Question::RemoveAnyway => "Remove",
            Question::Leave => "Leave",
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
        let m = self.machines.get(machine).ok_or("that machine is no longer dialed")?;
        if machine == self.machines.local_id() {
            return Err("this machine can't be removed".into());
        }
        if !offers(m, question) {
            return Err(format!("{} offers no {} here", m.name, question.as_str()).into());
        }
        if question == Question::Leave && !m.reach.answers() {
            let why = format!(
                "couldn't leave: {} isn't connected now, and leaving gives up your access there, which it has to do",
                m.name
            );
            self.machine_settings.card(machine).foot = CardLine::refused(why.clone());
            return Err(why.into());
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
    pub fn card_question(&self, machine: &MachineId, question: Question) -> String {
        let Some(m) = self.machines.get(machine) else { return String::new() };
        let name = &m.name;
        match question {
            Question::Remove => {
                let panes = match self.panes.values().filter(|p| &p.machine == machine).count() {
                    0 => String::new(),
                    1 => "; its open pane here closes".into(),
                    n => format!("; its {n} open panes here close"),
                };
                format!(
                    "Remove {name}? This home stops reaching it{panes}. Its sessions keep running there. \
                     {CHATS_DELETED} To use it again, pair or connect it again."
                )
            }
            Question::Leave => {
                let rows = m.shared_sessions();
                let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
                let them = match names.as_slice() {
                    [] => "its sessions".to_string(),
                    [one] => one.to_string(),
                    [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
                };
                let it = if names.len() == 1 { "it" } else { "them" };
                format!(
                    "Leave {them} on {name}? You stop watching {it}; joining again needs a new invite. This home \
                     stops reaching {name}. {CHATS_DELETED}"
                )
            }
            Question::RemoveAnyway => format!(
                "Stop reaching {name}? Your access there stays until you leave from a connected machine or its \
                 owner removes you. {CHATS_DELETED}"
            ),
        }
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
        let m = self.machines.get(&machine).ok_or("that machine is no longer dialed")?;
        // What the card offers may have changed since it asked (the
        // machine reconnected, or refused this home): a question it no
        // longer offers is closed, nothing done.
        if !offers(m, question) {
            let why = format!("{} changed meanwhile: ask again", m.name);
            let card = self.machine_settings.card(&machine);
            card.asking = None;
            card.foot = CardLine::refused(why.clone());
            return Err(why.into());
        }
        let leave: Vec<SessionId> = match question {
            Question::Leave => m.shared_sessions().into_iter().map(|r| r.session).collect(),
            Question::Remove | Question::RemoveAnyway => Vec::new(),
        };
        if question == Question::Leave && !m.reach.answers() {
            let why = format!(
                "couldn't leave: {} isn't connected now, and leaving gives up your access there, which it has to do",
                m.name
            );
            let card = self.machine_settings.card(&machine);
            card.asking = None;
            card.foot = CardLine::refused(why.clone());
            return Err(why.into());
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
    pub fn on_not_forgotten(&mut self, machine: &MachineId, why: String) {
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
