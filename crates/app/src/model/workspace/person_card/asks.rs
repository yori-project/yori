//! What a person card's buttons ask of the daemon, as the Share dialog
//! asks it, and the answers: each ask numbered, and an answer taken only
//! by the card of the window that asked, still holding that ask.

use super::super::super::layout::WindowId;
use super::super::super::machines::MachineId;
use super::super::super::person_card::{Controls, Drawn, Open, PersonCard, Stage};
use super::super::super::share::{Asker, Changed, ShareEffect};
use super::super::{Effect, Workspace};
use crate::language::messages::sharing;
use crate::language::{Said, Theirs};
use yori_client::{Role, Untrusting};

impl Workspace {
    /// A role chosen on the card: asked of the daemon, unless the card
    /// offers no choice now (dimmed, or busy), or it is their role already.
    pub fn person_card_set_role(&mut self, role: Role) {
        let Some((drawn, now)) = self.card_member() else { return };
        if now == role {
            return;
        }
        let (by, ask) = self.card_ask();
        let card = self.card_mut().expect("a card offers the choice");
        card.stage = Stage::Changing { role, ask };
        card.said = None;
        let (machine, who, session) = (drawn.machine, drawn.key, drawn.session);
        self.effects.push(Effect::Share(ShareEffect::SetRole { machine, who, session, role, by }));
    }

    /// "Remove from api…": what removing them would end is asked of the
    /// daemon first, and asked of the person in the card.
    pub fn person_card_ask_remove(&mut self) {
        let Some((drawn, _)) = self.card_member() else { return };
        let (by, ask) = self.card_ask();
        let card = self.card_mut().expect("a card offers Remove");
        card.stage = Stage::Previewing { ask };
        card.said = None;
        let (machine, who, session) = (drawn.machine, drawn.key, drawn.session);
        self.effects.push(Effect::Share(ShareEffect::Preview { machine, who, session, by }));
    }

    /// "Remove kai from api" once asked: exactly what was previewed, while
    /// the machine can be asked.
    pub fn person_card_remove(&mut self) {
        let Some((drawn, _, Stage::Asking(preview))) = self.card_undimmed() else { return };
        let preview = preview.clone();
        let (by, ask) = self.card_ask();
        self.card_mut().expect("a card asks").stage = Stage::Removing { ask };
        self.effects.push(Effect::Share(ShareEffect::Remove { machine: drawn.machine, preview: *preview, by }));
    }

    /// "Keep" while a Remove is asked: nothing is removed. Whether one was.
    pub fn person_card_keep(&mut self) -> bool {
        let Some(card) = self.card_mut().filter(|c| matches!(c.stage, Stage::Asking(_))) else { return false };
        card.stage = Stage::Shown;
        true
    }

    /// Each turn, in every window: a card whose member controls aren't
    /// shown now goes back to [`Stage::Shown`], so nothing asked before
    /// can act after its buttons went.
    pub(in super::super) fn person_card_turn(&mut self) {
        let back = self.layout.current();
        let windows: Vec<WindowId> = self.windows.keys().copied().collect();
        for window in windows {
            self.enter(window);
            let waiting = matches!(&self.win().person_card, Some(Open::Card(c)) if c.stage != Stage::Shown);
            let controls = self.person_card_shown().map(|(_, shown)| shown.controls);
            if waiting && !matches!(controls, Some(Controls::Member { .. })) {
                self.card_mut().expect("a card waits").stage = Stage::Shown;
            }
        }
        self.enter(back);
    }

    /// A change the card of `window` asked under `ask` was made, or
    /// refused. A removal made is said in that window's footer, card or
    /// not; a refusal in the card, or the footer once it is gone.
    pub(in super::super) fn on_card_changed(
        &mut self,
        window: WindowId,
        ask: u64,
        machine: &MachineId,
        what: Changed,
        result: Result<(), Said>,
    ) {
        let held = self.card_in(window).is_some_and(|c| c.stage.ask() == Some(ask));
        match (result, what) {
            (Ok(()), Changed::Removed { name, sessions, .. }) => {
                if held {
                    self.windows.get_mut(&window).expect("its card is held").person_card = None;
                }
                if let Some(sessions) = Said::list(sessions.into_iter().map(|s| Theirs::name(s).into())) {
                    self.say_in(window, sharing::was_removed(Theirs::name(name), sessions));
                }
            }
            (Ok(()), _) if held => self.card_in(window).expect("held").stage = Stage::Shown,
            (Ok(()), _) => {}
            (Err(why), _) if held => {
                let card = self.card_in(window).expect("held");
                card.stage = Stage::Shown;
                card.said = Some(why);
            }
            (Err(why), _) => self.say_in(window, why),
        }
        self.access_read_now(machine);
    }

    /// What removing them would end, as the card of `window` asked under
    /// `ask`: asked of the person, if that card still waits for it.
    pub(in super::super) fn on_card_previewed(&mut self, window: WindowId, ask: u64, result: Result<Untrusting, Said>) {
        let Some(card) = self.card_in(window).filter(|c| c.stage == Stage::Previewing { ask }) else { return };
        match result {
            Ok(preview) => card.stage = Stage::Asking(Box::new(preview)),
            Err(why) => {
                card.stage = Stage::Shown;
                card.said = Some(why);
            }
        }
    }

    /// Whom the window's card is of and their role, while it offers the
    /// member controls undimmed and asks nothing.
    fn card_member(&self) -> Option<(Drawn, Role)> {
        let (drawn, role, stage) = self.card_undimmed()?;
        (*stage == Stage::Shown).then_some((drawn, role))
    }

    /// Whom the window's card is of, their role and what it is doing, while
    /// it offers the member controls undimmed: the machine can be asked.
    fn card_undimmed(&self) -> Option<(Drawn, Role, &Stage)> {
        let Some(Open::Card(card)) = &self.win().person_card else { return None };
        let (drawn, shown) = self.person_card_shown()?;
        match shown.controls {
            Controls::Member { role, dimmed: None } => Some((drawn, role, &card.stage)),
            _ => None,
        }
    }

    /// A new ask's number, and the card that asks it.
    fn card_ask(&mut self) -> (Asker, u64) {
        self.next_ask += 1;
        let ask = self.next_ask;
        (Asker::Card { window: self.layout.current(), ask }, ask)
    }

    /// The window's card, if one is open.
    fn card_mut(&mut self) -> Option<&mut PersonCard> {
        let window = self.layout.current();
        self.card_in(window)
    }

    /// The card of `window`, if one is open there.
    fn card_in(&mut self, window: WindowId) -> Option<&mut PersonCard> {
        match self.windows.get_mut(&window)?.person_card.as_mut()? {
            Open::Card(card) => Some(card),
            Open::List { .. } => None,
        }
    }
}
