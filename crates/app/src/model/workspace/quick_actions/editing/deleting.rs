//! A quick action deleted everywhere, once the person has said yes, and an
//! icon of theirs added for the one being edited.

use crate::language::Said;
use crate::language::messages::snippets as says;
use crate::model::quick_actions::{Action, ChosenIcon, Placed, Surface};
use crate::model::workspace::Workspace;
use crate::model::workspace::prompt::{Asked, Prompt};
use crate::model::workspace::quick_actions::{Note, QuickOp};

impl Workspace {
    /// Ask to delete the action known by `handle`, naming each place it
    /// leaves.
    pub fn ask_to_delete_quick_action(&mut self, handle: &str) {
        let Some(action) = self.quick_actions.file.find(handle).cloned() else { return };
        let file = &self.quick_actions.file;
        let placed = Placed::Action(action.handle.clone());
        let on = Surface::UI_ORDER.into_iter().filter(|s| file.surfaces.list(*s).contains(&placed));
        let groups = file.actions.iter().filter(|a| a.definition.does.items().contains(&placed));
        let groups = groups.map(|g| {
            if g.definition.label.is_empty() {
                "an unnamed group".into()
            } else {
                format!("group `{}`", g.definition.label)
            }
        });
        let places: Vec<String> = on.map(|s| s.label().to_string()).chain(groups).collect();
        let leaves = if places.is_empty() { String::new() } else { format!(" It leaves {}.", places.join(", ")) };
        let ask = if action.definition.label.is_empty() && action.definition.does.is_group() {
            format!("Delete this quick action group?{leaves}")
        } else {
            format!("Delete the quick action `{}`?{leaves}", action.definition.label)
        };
        self.version += 1;
        self.win_mut().prompt = Some(Prompt {
            text: Said::AsSent(ask),
            confirm: says::delete().into(),
            dimmed: None,
            action: Asked::DeleteQuickAction(action),
            pane: None,
        });
    }

    /// The question was answered yes: `action` goes.
    pub(in crate::model::workspace) fn delete_quick_action(&mut self, action: Action) {
        self.quick_action_op(QuickOp::Delete(action));
    }

    /// The config folder's thread copied an icon into `icons/actions/`, for
    /// the draft of this number, or couldn't.
    pub fn on_action_icon_added(&mut self, result: Result<String, String>, draft_number: Option<u64>) {
        self.version += 1;
        let draft = self.quick_actions.draft.as_mut();
        let asked = draft.filter(|d| draft_number.is_none_or(|n| d.number == n));
        match (result, asked) {
            (Ok(file), Some(_)) => {
                self.change_quick_action_draft(|d| d.does.set_icon(ChosenIcon::File(file)));
            }
            (Err(why), Some(draft)) => draft.error = Some(why),
            (Err(why), None) => self.quick_actions.say(Note::Refused(why)),
            (Ok(_), None) => {}
        }
    }
}
