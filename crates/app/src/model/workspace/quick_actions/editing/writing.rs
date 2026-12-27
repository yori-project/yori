//! An edit of the quick actions written: handed to the config folder's thread
//! one at a time, those made meanwhile waiting their turn, and each step kept
//! once it is in the file so it can be undone.

use super::op::{FromForm, Planned, QuickOp, Then};
use crate::model::quick_actions::icon_file::ActionIcon;
use crate::model::quick_actions::{Change, Edited, Placed, QuickActions, RowAt, Step, Subject, Surface};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{KeysIn, Note};

/// The edit being written.
#[derive(Debug, Clone)]
pub(in crate::model::workspace::quick_actions) struct Doing {
    step: Step,
    way: Direction,
    words: String,
    then: Then,
    /// The form it is from, where a failure is said.
    draft: Option<u64>,
}

/// Whether an edit is new, or one from the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    New,
    Undo,
    Redo,
}

impl Workspace {
    /// Make the edit `op`: now, or in its turn while another is being
    /// written.
    pub fn quick_action_op(&mut self, op: QuickOp) {
        self.quick_actions.menu = None;
        self.version += 1;
        if self.quick_actions.is_writing() {
            self.quick_actions.queue(op);
        } else {
            self.apply_quick_op(op);
        }
    }

    pub(in crate::model::workspace::quick_actions) fn apply_quick_op(&mut self, op: QuickOp) {
        if self.start_snippet_id_step(&op) {
            return;
        }
        match op {
            QuickOp::Undo => self.step_history(Direction::Undo),
            QuickOp::Redo => self.step_history(Direction::Redo),
            QuickOp::Reset(surface) => self.reset_quick_actions(surface),
            op => {
                let from = op.form();
                match self.plan_quick_op(op) {
                    Ok(Some(planned)) => self.write_planned(planned, from),
                    Ok(None) => {}
                    Err(why) => self.refuse_quick_op(why, from.map(|f| f.draft)),
                }
            }
        }
    }

    fn write_planned(&mut self, planned: Planned, from: Option<FromForm>) {
        let Planned { edited, words, then } = planned;
        for (handle, id) in &edited.named {
            self.quick_actions.history.rename_handle(handle, id);
        }
        let typing = match &then {
            Then::Saved(_, handle) if from.is_some_and(|f| f.typing) => Some(handle.clone()),
            _ => None,
        };
        let mut before = edited.from.clone();
        edited.named.iter().for_each(|(handle, id)| before.rename_handle(handle, id));
        let step = Step { before, after: edited.to.clone(), surface: self.quick_actions.surface, typing };
        let doing = Doing { step, way: Direction::New, words, then, draft: from.map(|f| f.draft) };
        self.quick_actions.write(Change::Edit(Box::new(edited)), doing);
    }

    fn reset_quick_actions(&mut self, surface: Surface) {
        let before = self.quick_actions.file.clone();
        let mut after = before.clone();
        after.reset(surface);
        if after == before {
            return;
        }
        let change = Change::Reset { surface, before: before.surfaces.list(surface).to_vec() };
        let words = format!("Reset {}", surface.label());
        let step = Step { before, after, surface, typing: None };
        self.quick_actions.write(change, Doing { step, way: Direction::New, words, then: Then::Stay, draft: None });
    }

    fn step_history(&mut self, way: Direction) {
        let history = &mut self.quick_actions.history;
        let step = if way == Direction::Undo { history.take_undo() } else { history.take_redo() };
        let Some(step) = step else {
            let word = if way == Direction::Undo { "undo" } else { "redo" };
            return self.refuse_quick_op(format!("Nothing to {word}"), None);
        };
        let (from, to) = match way {
            Direction::Undo => (&step.after, &step.before),
            Direction::New | Direction::Redo => (&step.before, &step.after),
        };
        let edited = Edited { from: from.clone(), to: to.clone(), named: Vec::new() };
        let words = if way == Direction::Undo { "Undone" } else { "Done again" };
        self.quick_actions.surface = step.surface;
        let doing = Doing { step, way, words: words.into(), then: Then::Stay, draft: None };
        self.quick_actions.write(Change::Edit(Box::new(edited)), doing);
    }

    /// Say why an edit can't be made: on the form it is from, if that is still
    /// open, else under the list.
    pub(in crate::model::workspace::quick_actions) fn refuse_quick_op(&mut self, why: String, draft: Option<u64>) {
        self.version += 1;
        let form = self.quick_actions.draft.as_mut().filter(|d| Some(d.number) == draft);
        match form {
            Some(form) => form.error = Some(why),
            None => self.quick_actions.say(Note::Refused(why)),
        }
    }

    /// The config folder was read: these are the quick actions now, and the
    /// person's icons.
    pub fn quick_actions_loaded(&mut self, file: QuickActions, icons: Vec<ActionIcon>) {
        self.quick_actions.file = file;
        self.quick_actions.icons = icons;
        if !self.quick_actions.is_writing() {
            self.settle_quick_actions();
        }
        self.settle_quick_action_menus();
    }

    /// The config folder's thread said how the edit it was given went, the
    /// actions as they are now read before.
    pub fn on_quick_actions_changed(&mut self, result: Result<(), String>) {
        if !self.quick_actions.writing {
            return;
        }
        self.quick_actions.writing = false;
        self.version += 1;
        let waiting = self.take_waiting_after_draft();
        self.quick_actions.wrote = Some(result.clone());
        let doing = self.quick_actions.doing.take();
        if let Err(why) = result {
            self.quick_actions.pending_ops.clear();
            self.settle_quick_actions();
            self.refuse_quick_op(why, doing.and_then(|d| d.draft));
            self.stay_with_the_draft(waiting);
            return;
        }
        if let Some(doing) = doing {
            self.did_quick_op(doing);
        }
        self.write_next_quick_op();
        if self.quick_actions.is_writing() {
            if let Some(next) = waiting {
                self.restore_waiting_after_draft(next);
            }
            return;
        }
        self.settle_quick_actions();
        if let Some(next) = waiting {
            self.go_on(next);
        }
    }

    fn write_next_quick_op(&mut self) {
        while !self.quick_actions.is_writing()
            && let Some(op) = self.quick_actions.pending_ops.pop_front()
        {
            self.apply_quick_op(op);
        }
    }

    fn did_quick_op(&mut self, doing: Doing) {
        let Doing { step, way, words, then, .. } = doing;
        let read = &mut self.quick_actions;
        match &then {
            // The form shows it already, and says it at every letter typed.
            Then::Saved(..) => read.unsay(),
            _ => read.say(Note::Done(words)),
        }
        match way {
            Direction::New => read.history.did(step),
            Direction::Undo => read.history.undid(step),
            Direction::Redo => read.history.redid(step),
        }
        self.show_after(then);
    }

    fn show_after(&mut self, then: Then) {
        let read = &mut self.quick_actions;
        match then {
            Then::Stay => {}
            Then::Follow { from, to } if read.selected.as_ref() == Some(&from) => match to {
                Some(_) => read.selected = to,
                None => self.leave_quick_form(),
            },
            Then::Follow { .. } => {}
            Then::Select(row) => {
                read.draft = None;
                self.select_quick_row(row);
            }
            Then::NameGroup(row) => self.name_new_group(row),
            Then::Saved(draft, handle) => self.draft_saved(draft, &handle),
        }
    }

    /// A group just made is shown with its name selected, unless a new
    /// action's form is open, or the form would cover the list.
    fn name_new_group(&mut self, row: RowAt) {
        let read = &mut self.quick_actions;
        if read.draft.as_ref().is_some_and(|d| d.is_new()) {
            return;
        }
        let covers = read.panel_covers;
        self.select_quick_row(row);
        self.quick_actions.panel_open = !covers;
        if let Some(draft) = self.quick_actions.draft.as_mut().filter(|_| !covers) {
            draft.label.editor.select_all();
            self.quick_actions.keys = KeysIn::Name;
        }
    }

    /// What the draft of this number is of is the person's own, known by
    /// `handle`: its later edits are of that.
    fn draft_saved(&mut self, number: u64, handle: &str) {
        let read = &mut self.quick_actions;
        let Some(action) = read.file.find(handle).cloned() else { return };
        for op in &mut read.pending_ops {
            if let QuickOp::Save { draft, subject, .. } = op
                && *draft == number
            {
                *subject = Subject::Own(action.clone());
            }
        }
        let Some(draft) = read.draft.as_mut().filter(|d| d.number == number) else { return };
        let was = std::mem::replace(&mut draft.subject, Subject::Own(action));
        draft.error = None;
        if let Subject::Direct { row, .. } = was
            && read.selected.as_ref() == Some(&row)
        {
            let placed = Placed::Action(handle.into());
            read.selected = Some(RowAt { placed, ..row });
        }
    }
}
