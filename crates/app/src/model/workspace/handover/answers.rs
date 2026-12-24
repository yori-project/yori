use super::super::Workspace;
use crate::model::handover::protocol::{Answer, Destination, Failure, Outcome, Phase};

impl Workspace {
    pub(crate) fn on_handover(&mut self, answer: Answer) {
        let original = self.layout.current();
        let matches = self
            .view_of(answer.key.window)
            .and_then(|view| view.handover.as_ref())
            .is_some_and(|draft| draft.generation == answer.key.generation);
        if !matches {
            return;
        }
        self.enter(answer.key.window);
        match answer.outcome {
            Outcome::Invalidated => self.handover_invalidated(),
            Outcome::Observed(result) => self.handover_observed(result),
            Outcome::Started(result) => self.handover_started(result),
            Outcome::Pasted(result) => self.handover_pasted_result(result),
        }
        self.enter(original);
    }

    fn handover_invalidated(&mut self) {
        let Some(draft) = &self.win().handover else { return };
        if matches!(draft.phase, Phase::Sent(_)) {
            return;
        }
        let phase = draft.phase.clone();
        if let Phase::Starting(pane) = phase {
            self.withdraw_handover_placeholder(pane);
        }
        let Some(draft) = &mut self.win_mut().handover else { return };
        draft.phase = match phase {
            Phase::Inspecting | Phase::Editing | Phase::Unavailable => Phase::Unavailable,
            _ => Phase::Uncertain,
        };
        draft.shown = true;
        draft.notice =
            Some("connection changed; edits are preserved, but prior checked identities cannot be reused".into());
    }

    fn handover_observed(&mut self, result: Result<(), Failure>) {
        let Some(draft) = &mut self.win_mut().handover else { return };
        if draft.phase != Phase::Inspecting {
            return;
        }
        match result {
            Ok(()) => {
                draft.phase = Phase::Editing;
                draft.notice = Some("source checked; review the brief and choose an agent before starting".into());
            }
            Err(failure) => {
                draft.phase = Phase::Unavailable;
                draft.notice = Some(failure.message());
            }
        }
    }

    fn handover_started(&mut self, result: Result<yori_client::Started, Failure>) {
        let Some(draft) = &self.win().handover else { return };
        let Phase::Starting(pane) = draft.phase else { return };
        let phase = match &result {
            Ok(started) => Phase::Destination(Destination {
                pane,
                place: crate::model::machines::Place::new(draft.machine().clone(), started.session.clone()),
                terminal: started.terminal.clone(),
            }),
            Err(Failure::Uncertain) => Phase::Uncertain,
            Err(_) => Phase::Unavailable,
        };
        let notice = match &result {
            Ok(_) => "agent started; inspect its visible prompt before explicit paste".into(),
            Err(failure) => failure.message(),
        };
        if matches!(result, Err(Failure::Uncertain)) {
            self.withdraw_handover_placeholder(pane);
        } else {
            self.on_started(pane, result.map_err(|failure| crate::language::Said::AsSent(failure.message())));
        }
        let Some(draft) = &mut self.win_mut().handover else { return };
        draft.shown = !matches!(phase, Phase::Destination(_));
        draft.phase = phase;
        draft.notice = Some(notice);
    }

    fn withdraw_handover_placeholder(&mut self, pane: crate::model::layout::PaneId) {
        let Some((place, terminal)) = self.strip.pane_keys.get(&pane).cloned() else { return };
        if !super::super::tabs::is_provisional(&place) {
            return;
        }
        self.strip.pending.retain(|pending| pending.place != place || pending.op.waits_for() != Some(terminal));
        self.rebuild();
        self.send_ops();
        self.layout_changed = true;
    }

    fn handover_pasted_result(&mut self, result: Result<u32, Failure>) {
        let Some(draft) = &mut self.win_mut().handover else { return };
        let Phase::Sending(destination) = &draft.phase else { return };
        let destination = destination.clone();
        match result {
            Ok(bytes) => {
                draft.phase = Phase::Sent(destination);
                draft.notice = Some(format!("{bytes} bytes sent without Enter; agent acceptance is not confirmed"));
            }
            Err(failure) => {
                draft.phase =
                    if failure == Failure::Uncertain { Phase::Uncertain } else { Phase::Destination(destination) };
                draft.notice = Some(failure.message());
            }
        }
    }
}
