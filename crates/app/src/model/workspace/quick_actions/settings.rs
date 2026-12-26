//! Settings → Quick actions workspace model: surface selection, immediate
//! list edits (add, remove, reorder, reset), draft lifecycle, two-step save
//! for hand-written snippets without an id (M5v open question 7A), delete
//! confirmation, and live preview resolution.

use super::super::prompt::{Asked, Prompt};
use super::super::snippets::{Next, QuickOp};
use super::super::{Section, Workspace};
use crate::model::quick_actions::{
    Action, Change, ChosenIcon, Definition, Does, MAX_ACTIONS, MAX_PLACED, Membership, Placed, QuickActionDraft,
    QuickStart, Surface,
};
use crate::model::snippets::{Change as SnippetChange, Snippet, Text as SnippetText};

/// A quick-action save paused until a hand-written snippet without an `id`
/// receives one in `snippets.toml` (M5v open question 7A).
#[derive(Debug, Clone)]
pub(in super::super) struct PendingSnippetSave {
    /// The snippet as seen before `snippets.toml` was edited.
    pub snippet: Snippet,
    /// Original action being edited (`None` for a new action).
    pub from: Option<Action>,
    /// Definition to write once the snippet's new `id` is known.
    pub to: Definition,
    /// Surface memberships to write alongside the action.
    pub lists: Vec<Membership>,
}

impl Workspace {
    /// Whether Settings shows its Quick actions section and has the focus.
    pub fn quick_actions_shown(&self) -> bool {
        self.settings_shown() && self.settings_section == Section::QuickActions
    }

    /// Whether the Quick actions form is open and focused.
    pub fn quick_action_form_shown(&self) -> bool {
        self.quick_actions_shown() && self.quick_actions.draft.is_some()
    }

    /// Switch Settings → Quick actions to `surface`.
    pub fn select_quick_action_surface(&mut self, surface: Surface) {
        if self.quick_actions.surface == surface && self.quick_actions.draft.is_none() {
            return;
        }
        if self.draft_holds(Next::QuickActionSurface(surface)) {
            return;
        }
        self.quick_actions.surface = surface;
        self.quick_actions.row = None;
        self.quick_actions.said = None;
        self.version += 1;
    }

    /// Open a quick action draft from `start`.
    pub fn start_quick_action_draft(&mut self, start: QuickStart) {
        if self.draft_holds(Next::QuickActionDraft(start.clone())) {
            return;
        }
        self.open_settings();
        self.show_section(Section::QuickActions);
        self.section_menu_left();
        self.quick_actions.drafts += 1;
        self.quick_actions.said = None;
        let draft = QuickActionDraft::new(self.quick_actions.drafts, start, &self.quick_actions.file.surfaces);
        self.quick_actions.draft = Some(draft);
        self.version += 1;
    }

    /// Mutate the open quick action draft, ignored while writing.
    pub fn change_quick_action_draft<T>(&mut self, change: impl FnOnce(&mut QuickActionDraft) -> T) -> Option<T> {
        if self.quick_actions.is_writing() {
            return None;
        }
        let draft = self.quick_actions.draft.as_mut()?;
        draft.error = None;
        draft.reveal = true;
        let done = change(draft);
        draft.label.follow_caret();
        self.version += 1;
        Some(done)
    }

    /// Leave the open quick action draft, asking first if it has unsaved edits.
    pub fn cancel_quick_action_draft(&mut self) {
        self.version += 1;
        let _ = self.draft_holds(Next::Nothing);
    }

    /// Save the open quick action draft (`⌘Enter` or "Save").
    pub fn save_quick_action_draft(&mut self, reading: bool) {
        self.version += 1;
        if self.quick_actions.is_writing() {
            return;
        }
        let Some(draft) = self.quick_actions.draft.as_ref() else { return };
        if reading {
            return self.set_quick_draft_error("a paste is still being read".into());
        }
        if draft.is_composing() {
            return self.set_quick_draft_error("finish what the input method is composing first".into());
        }
        let to = match draft.build_definition() {
            Ok(def) => def,
            Err(why) => return self.set_quick_draft_error(why),
        };
        if draft.editing.is_none() && self.quick_actions.file.actions.len() >= MAX_ACTIONS {
            return self.set_quick_draft_error(format!("there can be {MAX_ACTIONS} quick actions: delete one first"));
        }
        let lists = match self.memberships_for(draft) {
            Ok(lists) => lists,
            Err(why) => return self.set_quick_draft_error(why),
        };
        let from = draft.editing.clone();
        if self.start_snippet_id_step(&from, &to, &lists) {
            return;
        }
        self.quick_actions.write(Change::Save { from, to, lists });
    }

    fn set_quick_draft_error(&mut self, why: String) {
        if let Some(draft) = self.quick_actions.draft.as_mut() {
            draft.error = Some(why);
        }
    }

    /// If `to` targets a hand-written snippet that lacks an `id` (`~...`),
    /// write an `id` to `snippets.toml` first (M5v open question 7A).
    fn start_snippet_id_step(&mut self, from: &Option<Action>, to: &Definition, lists: &[Membership]) -> bool {
        let Does::Snippet { id, .. } = &to.does else { return false };
        if !id.starts_with('~') {
            return false;
        }
        let Some(snippet) = self.snippets.find(id).cloned() else {
            self.set_quick_draft_error(format!("Snippet '{id}' not found"));
            return true;
        };
        let text = match SnippetText::new(&snippet.name, &snippet.command) {
            Ok(t) => t,
            Err(why) => {
                self.set_quick_draft_error(why);
                return true;
            }
        };
        self.quick_actions.pending_snippet = Some(PendingSnippetSave {
            snippet: snippet.clone(),
            from: from.clone(),
            to: to.clone(),
            lists: lists.to_vec(),
        });
        self.quick_actions.writing = true;
        self.snippets.queue_edit_for_quick_action(SnippetChange::Edit { from: snippet, to: text });
        true
    }

    /// Called after `snippets.toml` finishes writing a hand-written snippet's
    /// new id (M5v open question 7A).
    pub(in super::super) fn finish_pending_snippet_save(&mut self, result: Result<(), String>) -> bool {
        let Some(mut pending) = self.quick_actions.pending_snippet.take() else { return false };
        if let Err(why) = result {
            self.quick_actions.writing = false;
            self.set_quick_draft_error(why);
            let waiting = self.take_waiting_after_draft();
            self.stay_with_the_draft(waiting);
            return true;
        }
        let found = self.snippets.list.iter().find(|s| {
            !s.handle.starts_with('~') && s.name == pending.snippet.name && s.command == pending.snippet.command
        });
        let Some(assigned) = found else {
            self.quick_actions.writing = false;
            self.set_quick_draft_error("snippet was given an id, but could not be found after reload".into());
            let waiting = self.take_waiting_after_draft();
            self.stay_with_the_draft(waiting);
            return true;
        };
        if let Does::Snippet { id, .. } = &mut pending.to.does {
            *id = assigned.handle.clone();
        }
        self.quick_actions.write(Change::Save { from: pending.from, to: pending.to, lists: pending.lists });
        true
    }

    fn memberships_for(&self, draft: &QuickActionDraft) -> Result<Vec<Membership>, String> {
        let mut lists = Vec::new();
        let existing = draft.editing.as_ref().map(|a| Placed::Action(a.handle.clone()));
        for surface in Surface::ALL {
            let before = self.quick_actions.file.surfaces.list(surface).to_vec();
            let member = draft.surfaces.contains(&surface);
            let was_member = existing.as_ref().is_some_and(|p| before.contains(p));
            if member && !was_member && before.len() >= MAX_PLACED {
                return Err(format!("{} already has {MAX_PLACED} quick actions: remove one first", surface.label()));
            }
            if member != was_member {
                lists.push(Membership { surface, before, member });
            }
        }
        Ok(lists)
    }

    /// Ask confirmation before deleting `handle`, naming the action and every
    /// surface and group it leaves (M5v open question 8A, Q13).
    pub fn ask_to_delete_quick_action(&mut self, handle: &str) {
        let Some(action) = self.quick_actions.file.find(handle).cloned() else { return };
        let placed = Placed::Action(action.handle.clone());
        let mut places: Vec<String> = Surface::UI_ORDER
            .into_iter()
            .filter(|&s| self.quick_actions.file.surfaces.list(s).contains(&placed))
            .map(|s| s.label().to_string())
            .collect();
        for other in &self.quick_actions.file.actions {
            if let Does::Group { items, .. } = &other.definition.does
                && items.contains(&placed)
            {
                places.push(format!("group `{}`", other.definition.label));
            }
        }
        let where_text = if places.is_empty() { String::new() } else { format!(" It leaves {}.", places.join(", ")) };
        self.version += 1;
        self.win_mut().prompt = Some(Prompt {
            text: format!("Delete the quick action `{}`?{where_text}", action.definition.label),
            confirm: "Delete".into(),
            dimmed: None,
            action: Asked::DeleteQuickAction(action),
            pane: None,
        });
    }

    /// Confirmed deletion of `action`.
    pub(in super::super) fn delete_quick_action(&mut self, action: Action) {
        if self.quick_actions.is_writing() {
            self.say("a quick action change is still being saved".into());
            return;
        }
        self.quick_actions.write(Change::Delete(action));
    }

    /// Carry out an immediate surface operation (Add, Remove, Move, Reset).
    pub fn quick_action_op(&mut self, op: QuickOp) {
        if self.draft_holds(Next::QuickActionOp(op.clone())) {
            return;
        }
        self.version += 1;
        match op {
            QuickOp::Add { surface, placed } => self.quick_action_add(surface, placed),
            QuickOp::Remove { surface, placed } => self.quick_action_remove(surface, placed),
            QuickOp::Move { surface, from, to } => self.quick_action_move(surface, from, to),
            QuickOp::Reset(surface) => {
                let before = self.quick_actions.file.surfaces.list(surface).to_vec();
                self.quick_actions.write(Change::Reset { surface, before });
            }
        }
    }

    fn quick_action_add(&mut self, surface: Surface, placed: Placed) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        if before.contains(&placed) {
            return;
        }
        if before.len() >= MAX_PLACED {
            self.quick_actions.said = Some(Err(format!("{} already has {MAX_PLACED} quick actions", surface.label())));
            return;
        }
        let mut after = before.clone();
        after.push(placed);
        self.quick_actions.write(Change::Arrange { surface, before, after });
    }

    fn quick_action_remove(&mut self, surface: Surface, placed: Placed) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        let mut after = before.clone();
        after.retain(|p| p != &placed);
        if after != before {
            self.quick_actions.write(Change::Arrange { surface, before, after });
        }
    }

    fn quick_action_move(&mut self, surface: Surface, from: usize, to: usize) {
        let before = self.quick_actions.file.surfaces.list(surface).to_vec();
        if from >= before.len() || to >= before.len() || from == to {
            return;
        }
        let mut after = before.clone();
        let item = after.remove(from);
        after.insert(to, item);
        self.quick_actions.write(Change::Arrange { surface, before, after });
    }

    /// The config thread finished writing `actions.toml`.
    pub fn on_quick_actions_changed(&mut self, result: Result<(), String>) {
        if !self.quick_actions.writing {
            return;
        }
        self.quick_actions.writing = false;
        self.version += 1;
        let waiting = self.take_waiting_after_draft();
        self.quick_actions.said = Some(result.clone());
        if let Err(why) = result {
            self.set_quick_draft_error(why);
            self.stay_with_the_draft(waiting);
            return;
        }
        self.quick_actions.draft = None;
        if let Some(next) = waiting {
            self.go_on(next);
        }
    }

    /// The config thread finished adding a custom SVG/PNG icon into
    /// `icons/actions/`.
    pub fn on_action_icon_added(&mut self, result: Result<String, String>) {
        self.version += 1;
        match result {
            Ok(file) => {
                if let Some(draft) = self.quick_actions.draft.as_mut() {
                    draft.icon = ChosenIcon::File(file);
                    draft.error = None;
                }
            }
            Err(why) => {
                if let Some(draft) = self.quick_actions.draft.as_mut() {
                    draft.error = Some(why);
                } else {
                    self.say(why);
                }
            }
        }
    }

    /// Move keyboard selection across the current surface's placed rows.
    pub fn step_quick_action_row(&mut self, step: isize) {
        let list = self.quick_actions.file.surfaces.list(self.quick_actions.surface);
        if list.is_empty() {
            self.quick_actions.row = None;
            return;
        }
        let at = self.quick_actions.row.as_ref().and_then(|r| list.iter().position(|p| p == r));
        let next = at.map_or(0, |i| i as isize + step).clamp(0, list.len() as isize - 1) as usize;
        self.quick_actions.row = Some(list[next].clone());
        self.version += 1;
    }

    /// Reorder the keyboard-selected placed row up (`-1`) or down (`+1`) via `⌥↑`/`⌥↓`.
    pub fn move_quick_action_row(&mut self, delta: isize) {
        let surface = self.quick_actions.surface;
        let list = self.quick_actions.file.surfaces.list(surface);
        let Some(from) = self.quick_actions.row.as_ref().and_then(|r| list.iter().position(|p| p == r)) else {
            return;
        };
        let to = (from as isize + delta).clamp(0, list.len().saturating_sub(1) as isize) as usize;
        if from != to {
            self.quick_action_op(QuickOp::Move { surface, from, to });
        }
    }

    /// Enter on the selected row opens it in the editor if it is a user action.
    pub fn open_selected_quick_action_row(&mut self) {
        let Some(Placed::Action(id)) = self.quick_actions.row.clone() else { return };
        if let Some(action) = self.quick_actions.file.find(&id).cloned() {
            self.start_quick_action_draft(QuickStart::Edit(action));
        }
    }
}
