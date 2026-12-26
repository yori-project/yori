//! What was done to the quick actions, so it can be undone and done again. A
//! step keeps the actions before and after it; only what differs between the
//! two is written back, so a change made to the file meanwhile stays.

use crate::model::quick_actions::{QuickActions, Surface};

/// The most steps kept.
const MOST: usize = 100;

/// One thing done.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The actions before it.
    pub before: QuickActions,
    /// The actions after it.
    pub after: QuickActions,
    /// The surface it was done on.
    pub surface: Surface,
    /// The action whose name it typed: typing on is the same step.
    pub typing: Option<String>,
}

/// The steps done, and those undone since.
#[derive(Debug, Default)]
pub struct History {
    past: Vec<Step>,
    future: Vec<Step>,
}

impl History {
    /// `step` was done.
    pub fn did(&mut self, step: Step) {
        self.future.clear();
        if let Some(last) = self.past.last_mut()
            && last.typing.is_some()
            && last.typing == step.typing
            && last.after == step.before
        {
            last.after = step.after;
            return;
        }
        self.past.push(step);
        if self.past.len() > MOST {
            self.past.remove(0);
        }
    }

    /// Typing after this is a step of its own.
    pub fn stop_typing(&mut self) {
        if let Some(last) = self.past.last_mut() {
            last.typing = None;
        }
    }

    /// The step to undo, taken.
    pub fn take_undo(&mut self) -> Option<Step> {
        self.past.pop()
    }

    /// The step to do again, taken.
    pub fn take_redo(&mut self) -> Option<Step> {
        self.future.pop()
    }

    /// `step` was undone.
    pub fn undid(&mut self, step: Step) {
        self.future.push(Step { typing: None, ..step });
    }

    /// `step` was done again.
    pub fn redid(&mut self, step: Step) {
        self.past.push(step);
    }

    /// Whether there is something to undo.
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Whether there is something undone to do again.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// The action known by `old` is known by `new` from now on.
    pub fn rename_handle(&mut self, old: &str, new: &str) {
        for step in self.past.iter_mut().chain(&mut self.future) {
            step.before.rename_handle(old, new);
            step.after.rename_handle(old, new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::quick_actions::{Builtin, Placed};

    fn with(list: &[Builtin]) -> QuickActions {
        let mut actions = QuickActions::default();
        *actions.surfaces.list_mut(Surface::TopBar) = list.iter().copied().map(Placed::Builtin).collect();
        actions
    }

    fn step(before: &[Builtin], after: &[Builtin], typing: Option<&str>) -> Step {
        let typing = typing.map(str::to_string);
        Step { before: with(before), after: with(after), surface: Surface::TopBar, typing }
    }

    #[test]
    fn typing_a_name_is_one_step_until_it_stops() {
        let (a, b, c) = (&[Builtin::Find][..], &[Builtin::CopyPath][..], &[Builtin::SplitDown][..]);
        let mut history = History::default();
        history.did(step(&[], a, Some("x")));
        history.did(step(a, b, Some("x")));
        history.stop_typing();
        history.did(step(b, c, Some("x")));
        assert_eq!(history.take_undo(), Some(step(b, c, Some("x"))));
        assert_eq!(history.take_undo(), Some(step(&[], b, None)));
        assert!(!history.can_undo());
    }

    #[test]
    fn something_new_forgets_what_was_undone() {
        let mut history = History::default();
        history.did(step(&[], &[Builtin::Find], None));
        let undone = history.take_undo().unwrap();
        history.undid(undone.clone());
        assert_eq!(history.take_redo(), Some(undone.clone()));
        history.undid(undone);
        history.did(step(&[], &[Builtin::CopyPath], None));
        assert_eq!(history.take_redo(), None);
    }
}
