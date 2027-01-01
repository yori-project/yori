//! Effects by the terminals they are about: an attachment goes by its
//! terminal's own name, whichever of the panes that show it something was
//! done in.

use super::super::Workspace;
use super::Effect;
use crate::model::layout::PaneId;

impl Workspace {
    /// What was asked for this turn, each by its terminal's own name.
    pub(in super::super) fn effects_by_terminal(&mut self) -> Vec<Effect> {
        let mut effects = std::mem::take(&mut self.effects);
        for pane in effects.iter_mut().filter_map(Effect::attached_mut) {
            *pane = self.panes.name_of_latest(*pane).unwrap_or(*pane);
        }
        self.panes.forget_gone();
        effects
    }
}

impl Effect {
    /// The pane whose attachment it is for.
    fn attached_mut(&mut self) -> Option<&mut PaneId> {
        match self {
            Effect::Attach { pane, .. }
            | Effect::Detach { pane }
            | Effect::Input { pane, .. }
            | Effect::Resize { pane, .. }
            | Effect::Take { pane }
            | Effect::HandBack { pane }
            | Effect::Give { pane, .. }
            | Effect::Ask { pane }
            | Effect::CancelAsk { pane }
            | Effect::NotNow { pane, .. }
            | Effect::Seen { pane, .. }
            | Effect::LookingAt { pane, .. }
            | Effect::Fed { pane, .. } => Some(pane),
            _ => None,
        }
    }
}
