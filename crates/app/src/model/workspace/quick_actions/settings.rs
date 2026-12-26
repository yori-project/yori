//! Settings → Quick actions workspace model: surface selection, immediate
//! list edits (add, remove, reorder, reset), draft lifecycle, two-step save
//! for hand-written snippets without an id (M5v open question 7A), delete
//! confirmation, and live preview resolution.

use super::super::prompt::{Asked, Prompt};
use super::super::snippets::Next;
use super::super::{Section, Workspace};
use crate::model::quick_actions::{
    Action, Change, ChosenIcon, Definition, Does, MAX_ACTIONS, MAX_PLACED, Membership, Placed, QuickActionDraft,
    QuickStart, Surface,
};
use crate::model::snippets::{Change as SnippetChange, Snippet, Text as SnippetText};

struct PreparedSave {
    from: Option<Action>,
    to: Definition,
    lists: Vec<Membership>,
}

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
        let prepared = match self.prepare_quick_draft_save(reading) {
            Ok(Some(ready)) => ready,
            Ok(None) => return,
            Err(why) => return self.set_quick_draft_error(why),
        };
        if self.start_snippet_id_step(&prepared.from, &prepared.to, &prepared.lists) {
            return;
        }
        self.quick_actions.write(Change::Save { from: prepared.from, to: prepared.to, lists: prepared.lists });
    }

    fn prepare_quick_draft_save(&self, reading: bool) -> Result<Option<PreparedSave>, String> {
        let Some(draft) = self.quick_actions.draft.as_ref() else { return Ok(None) };
        if reading {
            return Err("a paste is still being read".into());
        }
        if draft.is_composing() {
            return Err("finish what the input method is composing first".into());
        }
        let to = draft.build_definition()?;
        if draft.editing.is_none() && self.quick_actions.file.actions.len() >= MAX_ACTIONS {
            return Err(format!("there can be {MAX_ACTIONS} quick actions: delete one first"));
        }
        self.check_group_conversion(draft.editing.as_ref(), &to)?;
        let lists = self.memberships_for(draft)?;
        Ok(Some(PreparedSave { from: draft.editing.clone(), to, lists }))
    }

    fn set_quick_draft_error(&mut self, why: String) {
        if let Some(draft) = self.quick_actions.draft.as_mut() {
            draft.error = Some(why);
        }
    }

    /// Refuse converting an action that is already a member of a group into a
    /// group itself, naming the parent group clearly (M5).
    fn check_group_conversion(&self, from: Option<&Action>, to: &Definition) -> Result<(), String> {
        let Some(orig) = from.filter(|_| to.does.is_group()) else { return Ok(()) };
        let placed = Placed::Action(orig.handle.clone());
        let parent = self.quick_actions.file.actions.iter().find(|a| {
            a.handle != orig.handle
                && matches!(&a.definition.does, Does::Group { items, .. } if items.contains(&placed))
        });
        if let Some(group) = parent {
            return Err(format!(
                "remove `{}` from group `{}` before making it a group",
                orig.definition.label, group.definition.label
            ));
        }
        Ok(())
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
            Ok(t) => t.running(snippet.targeting.clone()),
            Err(why) => {
                let shown = self.languages.show(&why).text().to_owned();
                self.set_quick_draft_error(shown);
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
            !s.handle.starts_with('~')
                && s.name == pending.snippet.name
                && s.command == pending.snippet.command
                && s.targeting == pending.snippet.targeting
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
            text: crate::language::Said::AsSent(format!(
                "Delete the quick action `{}`?{where_text}",
                action.definition.label
            )),
            confirm: crate::language::messages::snippets::delete().into(),
            dimmed: None,
            action: Asked::DeleteQuickAction(action),
            pane: None,
        });
    }

    /// Confirmed deletion of `action`.
    pub(in super::super) fn delete_quick_action(&mut self, action: Action) {
        if self.quick_actions.is_writing() {
            self.say(crate::language::Said::AsSent("a quick action change is still being saved".into()));
            return;
        }
        self.quick_actions.write(Change::Delete(action));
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
            self.quick_actions.open_new_group_after = None;
            self.quick_actions.pending_ops.clear();
            self.set_quick_draft_error(why);
            self.stay_with_the_draft(waiting);
            return;
        }
        self.quick_actions.draft = None;
        let open_new_group = self.quick_actions.open_new_group_after.take();
        while !self.quick_actions.is_writing()
            && let Some(op) = self.quick_actions.pending_ops.pop_front()
        {
            self.apply_quick_op(op);
        }
        if self.quick_actions.is_writing() {
            if let Some(next) = waiting {
                self.restore_waiting_after_draft(next);
            }
            return;
        }
        if let Some(next) = waiting {
            self.go_on(next);
            return;
        }
        self.open_newly_created_group(open_new_group);
    }

    fn open_newly_created_group(&mut self, before_groups: Option<Vec<String>>) {
        let Some(before_groups) = before_groups else { return };
        let Some(created) = self
            .quick_actions
            .file
            .actions
            .iter()
            .rev()
            .find(|a| a.definition.does.is_group() && !before_groups.contains(&a.handle))
            .cloned()
        else {
            return;
        };
        self.start_quick_action_draft(QuickStart::Edit(created));
        if let Some(draft) = self.quick_actions.draft.as_mut() {
            draft.label.editor.select_all();
        }
    }

    /// The config thread finished adding a custom SVG/PNG icon into
    /// `icons/actions/`. When `draft_number` is given, only applies to that
    /// exact draft (M6).
    pub fn on_action_icon_added(&mut self, result: Result<String, String>, draft_number: Option<u64>) {
        self.version += 1;
        let matches_draft = |d: &QuickActionDraft| draft_number.is_none_or(|n| d.number == n);
        match result {
            Ok(file) => {
                if let Some(draft) = self.quick_actions.draft.as_mut().filter(|d| matches_draft(d)) {
                    draft.icon = ChosenIcon::File(file);
                    draft.error = None;
                }
            }
            Err(why) => {
                if let Some(draft) = self.quick_actions.draft.as_mut().filter(|d| matches_draft(d)) {
                    draft.error = Some(why);
                } else if draft_number.is_none() {
                    self.say(crate::language::Said::AsSent(why));
                }
            }
        }
    }
}
