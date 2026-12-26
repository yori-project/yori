//! Settings → Quick actions' picture of a surface: its buttons as they would
//! be, with a new action's form in it.

use crate::model::quick_actions::{Action, Does, Placed, QuickActions, Subject, Surface};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::QuickItem;

/// A handle no action has: a new one's in the picture, until it is made.
const NOT_MADE: &str = "~new";

impl Workspace {
    /// The quick actions with the new action being made among them.
    pub fn quick_actions_with_draft(&self) -> QuickActions {
        let mut all = self.quick_actions.file.clone();
        let Some(draft) = &self.quick_actions.draft else { return all };
        let Subject::New { surface, parent } = &draft.subject else { return all };
        let placed = Placed::Action(NOT_MADE.into());
        all.actions.push(Action { handle: NOT_MADE.into(), definition: draft.definition() });
        all.append(*surface, parent.as_deref(), placed);
        all
    }

    /// The buttons of `surface`, the quick actions being `all`: each entry
    /// and how it is shown.
    pub fn quick_preview(&self, all: &QuickActions, surface: Surface) -> Vec<(Placed, QuickItem)> {
        all.items(surface, None).iter().map(|p| (p.clone(), self.quick_item(all, p))).collect()
    }

    /// The kind's word of what `placed` does.
    pub fn quick_kind_word(&self, all: &QuickActions, placed: &Placed) -> Option<&'static str> {
        let own = all.own(placed).map(|a| a.definition.does.kind());
        own.or_else(|| placed.does().as_ref().map(Does::kind))
    }
}
