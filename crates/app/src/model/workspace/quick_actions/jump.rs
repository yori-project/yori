//! Quick actions in Jump anywhere (`⌘K`) and `quick_action.run <id>`:
//! user-defined actions only, hidden by `machines` omitted, dimmed listed with
//! their reason, and snippet actions showing the snippet's command preview.

use super::super::Workspace;
use super::run::QuickOutcome;
use super::spot::PressedAt;
use crate::model::jump::{Item, Target};
use crate::model::quick_actions::{Does, Placed};

impl Workspace {
    /// User-defined quick actions for Jump anywhere, evaluated at the focused
    /// pane (else starred machine). Built-ins are omitted because Jump lists
    /// their commands already.
    pub(in super::super) fn quick_action_items(&self) -> Vec<Item> {
        let Some(spot) = self.spot(&PressedAt::Jump) else { return Vec::new() };
        let local = self.machines.local_id();
        self.quick_actions
            .file
            .actions
            .iter()
            .filter(|action| !action.definition.does.is_group())
            .filter_map(|action| {
                let placed = Placed::Action(action.handle.clone());
                let button = self.button_at(&placed, &spot)?;
                let (snippet, detail) = match (&button.dimmed, &button.command) {
                    (Some(dimmed), _) => (false, dimmed.why.clone()),
                    (None, Some(command)) => (true, command.clone()),
                    (None, None) => (false, jump_hint(&button.does, &spot.machine != local).into()),
                };
                Some(Item {
                    target: Target::QuickAction {
                        id: action.handle.clone(),
                        snippet,
                        target_key: button.target.jump_key(),
                    },
                    title: crate::language::Said::AsSent(button.name),
                    detail: Some(crate::language::Said::AsSent(detail)),
                    key: None,
                    runs: None,
                })
            })
            .collect()
    }

    /// Ensure Jump quick action `id`'s current execution destination still matches `expected_target_key`.
    pub fn check_quick_action_jump_target(
        &self,
        id: &str,
        expected_target_key: &str,
    ) -> Result<(), crate::language::Said> {
        let placed = if self.quick_actions.file.find(id).is_some() {
            Placed::Action(id.into())
        } else {
            Placed::parse(id).ok_or_else(|| crate::language::Said::AsSent(format!("no quick action `{id}`")))?
        };
        let current =
            self.spot(&PressedAt::Jump).and_then(|spot| self.button_at(&placed, &spot)).map(|b| b.target.jump_key());
        if current.as_deref() != Some(expected_target_key) {
            return Err(crate::language::Said::AsSent("Quick action target changed; select it again.".into()));
        }
        Ok(())
    }

    /// Parse `args` of `quick_action.run <id>` into a [`Placed`] and run it as
    /// Jump anywhere would. Accepts both explicit ids and content-hash handles
    /// (`~...`) of hand-written actions without an `id`.
    pub fn run_quick_action_id(&mut self, args: &[String]) -> Result<QuickOutcome, String> {
        let [id] = args else {
            return Err("say which quick action: quick_action.run <id>".into());
        };
        let placed = if self.quick_actions.file.find(id).is_some() {
            Placed::Action(id.clone())
        } else {
            Placed::parse(id).ok_or_else(|| format!("no quick action `{id}`"))?
        };
        self.run_quick_action(&placed, &PressedAt::Jump)
    }
}

fn jump_hint(does: &Does, remote: bool) -> &'static str {
    match does {
        Does::Snippet { .. } => "snippet",
        Does::Agent { .. } => "agent",
        Does::Panel(_) => "panel",
        Does::Extension(_) if remote => "local ext",
        Does::Extension(_) => "ext",
        Does::Builtin(_) => "built-in",
        Does::Group { .. } => "group",
    }
}
