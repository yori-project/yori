//! What Settings → Quick actions shows beside a surface's list: what can be
//! added, or the form of the entry selected or of a new action; and the
//! entry the keys are on.

use crate::model::quick_actions::{
    Definition, Lifted, Machines, NEW_GROUP, Placed, QuickActionDraft, Refusal, RowAt, Subject, Surface, Way,
};
use crate::model::snippets::Input;
use crate::model::workspace::quick_actions::{KeysIn, QuickOp};
use crate::model::workspace::snippets::Next;
use crate::model::workspace::{Section, Workspace};

/// What the panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPanel {
    /// What can be added to the surface, with nothing asked for: where the
    /// panel covers the list, the list.
    Library,
    /// What can be added, asked for: to this group, or to the surface.
    AddTo(Option<String>),
    /// The form of a new action, for this group or the surface.
    New(Option<String>),
    /// The form of an entry of the surface.
    Row(RowAt),
    /// The form of one of the person's own that isn't on the surface.
    Own(String),
}

impl Workspace {
    /// Whether Settings shows its Quick actions section and has the focus.
    pub fn quick_actions_shown(&self) -> bool {
        self.settings_shown() && self.settings_section == Section::QuickActions
    }

    /// Whether one of the section's fields has the keys: the form's name, or
    /// the search of what can be added.
    pub fn quick_action_field_shown(&self) -> bool {
        self.quick_actions_shown() && self.quick_actions.field().is_some()
    }

    /// Switch Settings → Quick actions to `surface`.
    pub fn select_quick_action_surface(&mut self, surface: Surface) {
        if self.quick_actions.surface == surface || self.draft_holds(Next::QuickActionSurface(surface)) {
            return;
        }
        self.quick_actions.surface = surface;
        self.quick_actions.unsay();
        self.show_library(None, false);
    }

    /// Show `panel` beside the list, once the new action being made may be
    /// left.
    pub fn show_quick_panel(&mut self, panel: QuickPanel) {
        self.quick_actions.menu = None;
        self.version += 1;
        if self.quick_actions.draft.as_ref().is_some_and(QuickActionDraft::is_unsaved)
            && self.draft_holds(Next::QuickPanel(panel.clone()))
        {
            return;
        }
        match panel {
            QuickPanel::Library => self.show_library(None, false),
            QuickPanel::AddTo(parent) => {
                if let Some(group) = &parent {
                    self.quick_actions.shut.remove(group);
                }
                self.show_library(parent, true);
                self.quick_actions.keys = KeysIn::Search;
            }
            QuickPanel::New(parent) => self.start_new_quick_action(parent),
            QuickPanel::Row(row) => self.select_quick_row(row),
            QuickPanel::Own(handle) => self.open_own_quick_action(&handle),
        }
    }

    /// The form closes, and nothing is selected.
    pub(in crate::model::workspace) fn leave_quick_form(&mut self) {
        self.show_library(None, false);
    }

    fn show_library(&mut self, parent: Option<String>, asked: bool) {
        let read = &mut self.quick_actions;
        read.history.stop_typing();
        read.draft = None;
        read.selected = None;
        read.adding_to = parent;
        read.search = Input::new("");
        read.panel_open = asked;
        read.panel_scroll = 0.0;
        read.keys = KeysIn::List;
        self.version += 1;
    }

    fn start_new_quick_action(&mut self, parent: Option<String>) {
        let Some((target, name)) = self.quick_action_targets().into_iter().next() else { return };
        let Some(does) = target.does() else { return };
        self.show_library(parent.clone(), true);
        let number = self.next_draft();
        let read = &mut self.quick_actions;
        read.draft = Some(QuickActionDraft::new(number, read.surface, parent, does, name));
        read.keys = KeysIn::Name;
    }

    /// Select `row`: its form is shown, and the keys are on it.
    pub(in crate::model::workspace::quick_actions) fn select_quick_row(&mut self, row: RowAt) {
        let surface = self.quick_actions.surface;
        if !self.quick_actions.file.has_row(surface, &row) {
            return;
        }
        if self.quick_actions.selected.as_ref() != Some(&row) || self.quick_actions.draft.is_none() {
            self.show_library(None, true);
            self.quick_actions.draft = self.draft_of(&row);
        }
        if let Some(group) = &row.parent {
            self.quick_actions.shut.remove(group);
        }
        self.quick_actions.history.stop_typing();
        self.quick_actions.selected = Some(row);
        self.quick_actions.panel_open = true;
        self.quick_actions.keys = KeysIn::List;
        self.version += 1;
    }

    fn open_own_quick_action(&mut self, handle: &str) {
        let Some(action) = self.quick_actions.file.find(handle).cloned() else { return };
        self.show_library(None, true);
        let (number, definition) = (self.next_draft(), action.definition.clone());
        let name = self.own_name_of(&definition);
        self.quick_actions.draft = Some(QuickActionDraft::of(number, Subject::Own(action), &definition, name));
    }

    /// The form's draft of what is at `row`.
    fn draft_of(&mut self, row: &RowAt) -> Option<QuickActionDraft> {
        let number = self.next_draft();
        if let Some(action) = self.quick_actions.file.own(&row.placed).cloned() {
            let (definition, name) = (action.definition.clone(), self.own_name_of(&action.definition));
            return Some(QuickActionDraft::of(number, Subject::Own(action), &definition, name));
        }
        let name = self.quick_item(&self.quick_actions.file, &row.placed).name;
        let definition = Definition { label: name.clone(), does: row.placed.does()?, machines: Machines::Every };
        let subject = Subject::Direct { row: row.clone(), definition: definition.clone() };
        Some(QuickActionDraft::of(number, subject, &definition, name))
    }

    /// What an action is called while it has no name of its own.
    fn own_name_of(&self, definition: &Definition) -> String {
        let target = Placed::target_of(&definition.does);
        target.map_or_else(|| NEW_GROUP.to_string(), |t| self.quick_item(&self.quick_actions.file, &t).name)
    }

    fn next_draft(&mut self) -> u64 {
        self.quick_actions.drafts += 1;
        self.quick_actions.drafts
    }

    /// Change the form's draft; what it is of is written at once, but for a
    /// new action, which waits to be created.
    pub fn change_quick_action_draft<T>(&mut self, change: impl FnOnce(&mut QuickActionDraft) -> T) -> Option<T> {
        self.quick_actions.history.stop_typing();
        self.edit_draft(change, false)
    }

    /// Change the draft's name: typing on is one step to undo.
    pub fn type_quick_action_name<T>(&mut self, change: impl FnOnce(&mut Input) -> T) -> Option<T> {
        self.edit_draft(
            |d| {
                let done = change(&mut d.label);
                d.label.follow_caret();
                done
            },
            true,
        )
    }

    fn edit_draft<T>(&mut self, change: impl FnOnce(&mut QuickActionDraft) -> T, typing: bool) -> Option<T> {
        let draft = self.quick_actions.draft.as_mut()?;
        let before = draft.definition();
        let done = change(draft);
        draft.error = draft.name().err();
        self.version += 1;
        let definition = draft.definition();
        if !draft.is_new() && before != definition {
            let (draft, subject) = (draft.number, draft.subject.clone());
            self.quick_action_op(QuickOp::Save { draft, subject, definition, typing });
        }
        Some(done)
    }

    /// Create the new action the form is of; `reading`: a clipboard is being
    /// read, perhaps for its name.
    pub fn create_quick_action(&mut self, reading: bool) {
        self.version += 1;
        if self.quick_actions.is_writing() {
            return;
        }
        let Some(draft) = self.quick_actions.draft.as_mut().filter(|d| d.is_new()) else { return };
        if reading {
            draft.error = Some("a paste is still being read".into());
            return;
        }
        if draft.is_composing() {
            draft.error = Some("finish what the input method is composing first".into());
            return;
        }
        if let Err(why) = draft.name() {
            draft.error = Some(why);
            return;
        }
        let (number, subject, definition) = (draft.number, draft.subject.clone(), draft.definition());
        self.quick_action_op(QuickOp::Save { draft: number, subject, definition, typing: false });
    }

    /// Leave what the panel shows (Escape, its close button): a new action's
    /// form for what it was opened from, anything else for the list.
    pub fn close_quick_panel(&mut self) {
        let from = self.quick_actions.draft.as_ref().and_then(|d| match &d.subject {
            Subject::New { parent, .. } => parent.clone(),
            _ => None,
        });
        self.show_quick_panel(from.map_or(QuickPanel::Library, |group| QuickPanel::AddTo(Some(group))));
    }

    /// Add `placed` where the panel adds now, if it can go there.
    pub fn add_from_quick_library(&mut self, placed: Placed) {
        let read = &self.quick_actions;
        let (surface, parent) = (read.surface, read.adding_to.clone());
        if read.file.why_not(surface, &Lifted::Added(placed.clone()), parent.as_deref()).is_none() {
            self.quick_action_op(QuickOp::Add { surface, parent, placed });
        }
    }

    /// Say why what was dragged can't go where it was let go.
    pub fn refuse_quick_drop(&mut self, why: &Refusal) {
        self.refuse_quick_op(why.words(), None);
    }

    /// Close or open the group known by `handle` in the list.
    pub fn fold_quick_group(&mut self, handle: &str) {
        self.version += 1;
        if self.quick_actions.shut.remove(handle) {
            return;
        }
        self.quick_actions.shut.insert(handle.into());
        if self.quick_actions.selected.as_ref().is_some_and(|r| r.parent.as_deref() == Some(handle)) {
            self.select_quick_row(RowAt::top(Placed::Action(handle.into())));
        }
    }

    /// The entries of the surface shown, as the list has them: each group's
    /// after it while it is open.
    pub fn quick_rows(&self) -> Vec<RowAt> {
        let read = &self.quick_actions;
        let mut rows = Vec::new();
        for placed in read.file.items(read.surface, None) {
            rows.push(RowAt::top(placed.clone()));
            if let Placed::Action(handle) = placed
                && !read.shut.contains(handle)
            {
                rows.extend(read.file.items_of(placed).iter().map(|p| RowAt::child(handle, p.clone())));
            }
        }
        rows
    }

    /// Select the entry before or after the one the keys are on.
    pub fn walk_quick_rows(&mut self, way: Way) {
        let rows = self.quick_rows();
        let at = self.quick_actions.selected.as_ref().and_then(|s| rows.iter().position(|r| r == s));
        let to = match (at, way) {
            (None, Way::Down) => Some(0),
            (None, Way::Up) => rows.len().checked_sub(1),
            (Some(i), Way::Down) => Some(i + 1),
            (Some(i), Way::Up) => i.checked_sub(1),
        };
        if let Some(row) = to.and_then(|i| rows.get(i)) {
            self.show_quick_panel(QuickPanel::Row(row.clone()));
        }
    }

    /// Bring the selection, the form and the groups closed up to date with
    /// the file, which something else may have changed.
    pub(in crate::model::workspace::quick_actions) fn settle_quick_actions(&mut self) {
        let read = &mut self.quick_actions;
        read.shut.retain(|g| read.file.find(g).is_some());
        if read.adding_to.as_ref().is_some_and(|g| read.file.find(g).is_none()) {
            read.adding_to = None;
        }
        if read.menu.as_ref().is_some_and(|m| !m.of.is_there(&read.file, read.surface)) {
            read.menu = None;
        }
        let selection_gone = read.selected.as_ref().is_some_and(|row| !read.file.has_row(read.surface, row));
        let action_gone =
            read.draft.as_ref().and_then(|d| d.editing()).is_some_and(|a| read.file.find(&a.handle).is_none());
        if selection_gone || action_gone {
            return self.show_library(None, false);
        }
        self.settle_quick_draft();
    }

    /// The form follows its action where the file says something else.
    fn settle_quick_draft(&mut self) {
        let Some(draft) = &self.quick_actions.draft else { return };
        let Some(action) = draft.editing().and_then(|a| self.quick_actions.file.find(&a.handle)).cloned() else {
            return;
        };
        let mut says = draft.definition();
        if let (true, does) = (says.does.is_group(), &action.definition.does) {
            says.does = does.clone();
            let look = draft.look().map(|(icon, tint)| (icon.clone(), tint));
            if let Some((icon, tint)) = look {
                says.does.set_icon(icon);
                says.does.set_tint(tint);
            }
        }
        let own_name = self.own_name_of(&action.definition);
        let Some(draft) = self.quick_actions.draft.as_mut() else { return };
        if says != action.definition {
            let definition = action.definition.clone();
            *draft = QuickActionDraft::of(draft.number, Subject::Own(action), &definition, own_name);
        } else {
            draft.does = action.definition.does.clone();
            draft.subject = Subject::Own(action);
        }
    }
}
