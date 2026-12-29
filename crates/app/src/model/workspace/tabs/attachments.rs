//! Attaching a terminal the first time one of its views can show it.

use super::super::{Effect, Workspace};
use crate::language::messages::refusals;
use crate::model::layout::PaneId;
use crate::model::machines::Place;
use crate::model::pane::Status;
use yori_client::{TerminalId, TerminalState};

impl Workspace {
    /// Attach `pane` if it has a terminal, isn't attached yet, and its
    /// machine answers; else say what it waits for.
    pub(in super::super) fn attach_if_ready(&mut self, pane: PaneId, place: &Place) {
        let Some(p) = self.panes.get(&pane).filter(|p| !p.attach_sent) else { return };
        let Some(terminal) = &p.terminal else { return };
        if self.machines.get(&place.machine).is_none() {
            return;
        }
        let shown = self.has_a_place(pane);
        let note = self.waiting_note(&place.machine).or_else(|| (!shown).then(|| refusals::not_shown_yet().into()));
        let listed = self.listed_terminal(&place.machine, terminal).map(|(_, state)| state);
        let refused = self.attach_refused(&place.machine);
        let note = note.or_else(|| self.too_many_in_blocks(pane));
        let Some(p) = self.panes.get_mut(&pane) else { return };
        if let Some(note) = note {
            p.status = Status::Waiting(note);
            return;
        }
        match (listed, refused) {
            // Gone from its machine's list (its holder died): the daemon
            // takes the pane out of its tab.
            (None | Some(TerminalState::Lost), _) => p.status = Status::EndedWhileClosed,
            (Some(_), Some(why)) => p.status = Status::Failed(why),
            (Some(_), None) => self.request_attachment(pane),
        }
    }

    /// A start reply can arrive before the listing, or after a block
    /// already opened the listed terminal.
    pub(super) fn started_terminal(&mut self, pane: PaneId, place: Place, terminal: TerminalId) {
        if self.panes.share_open(pane, &place.machine, &terminal) {
            self.attach_if_ready(pane, &place);
            return;
        }
        let shown = self.has_a_place(pane);
        let Some(p) = self.panes.get_mut(&pane) else { return };
        p.terminal = Some(terminal);
        p.session = Some(place.session);
        if shown {
            self.request_attachment(pane);
        } else {
            p.status = Status::Waiting(refusals::not_shown_yet().into());
        }
    }

    fn request_attachment(&mut self, pane: PaneId) {
        let p = self.panes.get_mut(&pane).expect("open terminal");
        let terminal = p.terminal.clone().expect("the terminal has started");
        p.status = Status::Attaching;
        p.counts.resize_revision += 1;
        p.attach_sent = true;
        self.effects.push(Effect::Attach {
            machine: p.machine.clone(),
            pane: p.id,
            terminal,
            session: p.session.clone(),
            size: p.cells,
        });
    }
}
