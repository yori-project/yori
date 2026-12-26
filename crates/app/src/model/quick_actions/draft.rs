//! A quick action being created or edited in Settings → Quick actions: its
//! label, kind, target, pane execution mode, snippet icon & tint, surfaces,
//! and optional machine filter. Nothing is written until saved.

use super::draft_kind::{ActionKind, InPane};
use super::{
    Action, Agent, Builtin, ChosenIcon, Definition, Does, Glyph, MAX_PLACED, Machines, Panel, Placed, Runs, Surface,
    Surfaces, Tint, kept_label,
};
use crate::model::snippets::Input;
use std::collections::BTreeSet;

/// What opens a quick action draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickStart {
    /// A new action, pre-ticked for `surface`.
    New {
        /// The surface currently selected in Settings.
        surface: Surface,
    },
    /// Editing an existing action from `actions.toml`.
    Edit(Action),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    label: String,
    kind: ActionKind,
    target: String,
    items: Vec<Placed>,
    in_pane: InPane,
    icon: ChosenIcon,
    tint: Tint,
    surfaces: BTreeSet<Surface>,
    machines: BTreeSet<String>,
}

/// The draft state of the Quick actions editor form.
#[derive(Debug, Clone)]
pub struct QuickActionDraft {
    /// Monotonic draft counter, guarding async paste / icon-upload results.
    pub number: u64,
    /// Original action being edited; `None` when creating a new one.
    pub editing: Option<Action>,
    /// Label text input.
    pub label: Input,
    /// Action kind.
    pub kind: ActionKind,
    /// Target identifier (snippet handle, agent id/"favourite", panel word,
    /// extension "owner/name", or builtin word).
    pub target: String,
    /// Sub-actions belonging to this group (used only when `kind == Group`).
    pub items: Vec<Placed>,
    /// Pane execution mode (used for Snippet and Agent).
    pub in_pane: InPane,
    /// Chosen icon (used for Snippet and Group).
    pub icon: ChosenIcon,
    /// Chosen tint (used for Snippet and Group).
    pub tint: Tint,
    /// Surfaces on which this action will be placed when saved.
    pub surfaces: BTreeSet<Surface>,
    /// Machine names this action is restricted to; empty means every machine.
    pub machines: BTreeSet<String>,
    /// Validation or write error shown in the form.
    pub error: Option<String>,
    /// Scroll the form's label field into view on next draw.
    pub reveal: bool,
    initial: Snapshot,
}

impl QuickActionDraft {
    /// Create a draft from `start` against the current `placed` surface lists.
    pub fn new(number: u64, start: QuickStart, placed: &Surfaces) -> QuickActionDraft {
        match start {
            QuickStart::New { surface } => Self::fresh(number, surface),
            QuickStart::Edit(action) => Self::from_action(number, action, placed),
        }
    }

    fn fresh(number: u64, surface: Surface) -> QuickActionDraft {
        let mut surfaces = BTreeSet::new();
        surfaces.insert(surface);
        let initial = Snapshot {
            label: String::new(),
            kind: ActionKind::Snippet,
            target: String::new(),
            items: Vec::new(),
            in_pane: InPane::Send,
            icon: ChosenIcon::Glyph(Glyph::Bolt),
            tint: Tint::Lime,
            surfaces: surfaces.clone(),
            machines: BTreeSet::new(),
        };
        QuickActionDraft {
            number,
            editing: None,
            label: Input::new(""),
            kind: ActionKind::Snippet,
            target: String::new(),
            items: Vec::new(),
            in_pane: InPane::Send,
            icon: ChosenIcon::Glyph(Glyph::Bolt),
            tint: Tint::Lime,
            surfaces,
            machines: BTreeSet::new(),
            error: None,
            reveal: true,
            initial,
        }
    }

    fn from_action(number: u64, action: Action, placed: &Surfaces) -> QuickActionDraft {
        let (kind, target, items, in_pane, icon, tint) = unpack_does(&action.definition.does);
        let entry = Placed::Action(action.handle.clone());
        let surfaces: BTreeSet<Surface> =
            Surface::ALL.into_iter().filter(|&s| placed.list(s).contains(&entry)).collect();
        let machines: BTreeSet<String> = match &action.definition.machines {
            Machines::Every => BTreeSet::new(),
            Machines::Only(list) => list.iter().cloned().collect(),
        };
        let mut label = Input::new(&action.definition.label);
        label.editor.move_doc_end(false);
        let initial = Snapshot {
            label: action.definition.label.clone(),
            kind,
            target: target.clone(),
            items: items.clone(),
            in_pane,
            icon: icon.clone(),
            tint,
            surfaces: surfaces.clone(),
            machines: machines.clone(),
        };
        QuickActionDraft {
            number,
            editing: Some(action),
            label,
            kind,
            target,
            items,
            in_pane,
            icon,
            tint,
            surfaces,
            machines,
            error: None,
            reveal: true,
            initial,
        }
    }

    /// Whether any field differs from when the draft opened.
    pub fn is_changed(&self) -> bool {
        self.snapshot() != self.initial
    }

    /// Whether the label input has active IME composition.
    pub fn is_composing(&self) -> bool {
        self.label.editor.marked.is_some()
    }

    /// Switch the kind, clearing the target and resetting pane mode to a valid
    /// default for the new kind.
    pub fn set_kind(&mut self, kind: ActionKind) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        self.target.clear();
        self.in_pane = match kind {
            ActionKind::Snippet => InPane::Send,
            _ => InPane::NewTab,
        };
        self.error = None;
    }

    /// Set the target identifier, removing incompatible surfaces automatically
    /// if the new target needs a pane.
    pub fn set_target(&mut self, target: String) {
        self.target = target;
        self.error = None;
        let incompatible: Vec<Surface> =
            self.surfaces.iter().copied().filter(|&s| self.compatible_surface(s).is_err()).collect();
        for s in incompatible {
            self.surfaces.remove(&s);
        }
    }

    /// Whether the currently selected kind & target may be placed on `surface`.
    pub fn compatible_surface(&self, surface: Surface) -> Result<(), &'static str> {
        if !surface.is_row() {
            return Ok(());
        }
        if let Ok(does) = self.build_does()
            && does.needs_pane()
        {
            return Err("works in a terminal's pane only");
        }
        Ok(())
    }

    /// Toggle `surface` in the draft's surface checkboxes when compatible.
    pub fn toggle_surface(&mut self, surface: Surface) {
        if self.compatible_surface(surface).is_err() {
            return;
        }
        if !self.surfaces.remove(&surface) {
            self.surfaces.insert(surface);
        }
        self.error = None;
    }

    /// Toggle a machine name in the `Only on` filter.
    pub fn toggle_machine(&mut self, name: &str) {
        let existing = self.machines.iter().find(|m| m.eq_ignore_ascii_case(name)).cloned();
        match existing {
            Some(found) => {
                self.machines.remove(&found);
            }
            None => {
                self.machines.insert(name.to_string());
            }
        }
        self.error = None;
    }

    /// Validate and build the final [`Definition`] to save.
    pub fn build_definition(&self) -> Result<Definition, String> {
        let label = kept_label(&self.label.editor.text())?;
        let does = self.build_does()?;
        let machines = if self.machines.is_empty() {
            Machines::Every
        } else {
            Machines::Only(self.machines.iter().cloned().collect())
        };
        Ok(Definition { label, does, machines })
    }

    /// Add `item` to a group draft when not already present and under the cap.
    pub fn add_group_item(&mut self, item: Placed) {
        if self.items.contains(&item) {
            return;
        }
        if self.items.len() >= MAX_PLACED {
            self.error = Some(format!("a group can have {MAX_PLACED} quick actions: remove one first"));
            return;
        }
        self.items.push(item);
        self.error = None;
    }

    /// Remove the group item at `index`.
    pub fn remove_group_item(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
            self.error = None;
        }
    }

    /// Move a group item from `from` to `to`.
    pub fn move_group_item(&mut self, from: usize, to: usize) {
        if from < self.items.len() && to < self.items.len() && from != to {
            let item = self.items.remove(from);
            self.items.insert(to, item);
            self.error = None;
        }
    }

    /// Build a best-effort [`Action`] for the live preview strip even while the
    /// draft is incomplete.
    pub fn preview_action(&self) -> Option<Action> {
        let does = match self.kind {
            ActionKind::Group => Does::Group { items: self.items.clone(), icon: self.icon.clone(), tint: self.tint },
            _ => self.build_does().ok()?,
        };
        let raw = self.label.editor.text();
        let label = if raw.trim().is_empty() { "New quick action".to_string() } else { raw.trim().to_string() };
        let handle = self.editing.as_ref().map_or_else(|| "__preview__".to_string(), |a| a.handle.clone());
        let machines = if self.machines.is_empty() {
            Machines::Every
        } else {
            Machines::Only(self.machines.iter().cloned().collect())
        };
        Some(Action { handle, definition: Definition { label, does, machines } })
    }

    fn build_does(&self) -> Result<Does, String> {
        let t = self.target.trim();
        match self.kind {
            ActionKind::Snippet => self.build_snippet_does(t),
            ActionKind::Agent => self.build_agent_does(t),
            ActionKind::Panel => Panel::parse(t).map(Does::Panel).ok_or_else(|| "choose a panel first".into()),
            ActionKind::Extension => t
                .contains('/')
                .then(|| Does::Extension(t.to_string()))
                .ok_or_else(|| "choose an extension first".into()),
            ActionKind::Builtin => {
                Builtin::parse(t).map(Does::Builtin).ok_or_else(|| "choose a built-in action first".into())
            }
            ActionKind::Group => self.build_group_does(),
        }
    }

    fn build_snippet_does(&self, target: &str) -> Result<Does, String> {
        if target.is_empty() {
            return Err("choose a snippet first".into());
        }
        let runs = match self.in_pane {
            InPane::Send => Runs::Sent,
            other => Runs::In(other.as_opens()),
        };
        Ok(Does::Snippet { id: target.to_string(), runs, icon: self.icon.clone(), tint: self.tint })
    }

    fn build_agent_does(&self, target: &str) -> Result<Does, String> {
        if target.is_empty() {
            return Err("choose an agent first".into());
        }
        let agent = if target == "favourite" { Agent::Favourite } else { Agent::Entry(target.to_string()) };
        Ok(Does::Agent { agent, opens: self.in_pane.as_opens() })
    }

    fn build_group_does(&self) -> Result<Does, String> {
        if self.items.is_empty() {
            return Err("add at least one quick action to the group".into());
        }
        Ok(Does::Group { items: self.items.clone(), icon: self.icon.clone(), tint: self.tint })
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            label: self.label.editor.text(),
            kind: self.kind,
            target: self.target.clone(),
            items: self.items.clone(),
            in_pane: self.in_pane,
            icon: self.icon.clone(),
            tint: self.tint,
            surfaces: self.surfaces.clone(),
            machines: self.machines.clone(),
        }
    }
}

fn unpack_does(does: &Does) -> (ActionKind, String, Vec<Placed>, InPane, ChosenIcon, Tint) {
    match does {
        Does::Snippet { id, runs, icon, tint } => {
            let in_pane = match runs {
                Runs::Sent => InPane::Send,
                Runs::In(opens) => InPane::from_opens(*opens),
            };
            (ActionKind::Snippet, id.clone(), Vec::new(), in_pane, icon.clone(), *tint)
        }
        Does::Agent { agent, opens } => {
            let target = match agent {
                Agent::Favourite => "favourite".into(),
                Agent::Entry(id) => id.clone(),
            };
            (
                ActionKind::Agent,
                target,
                Vec::new(),
                InPane::from_opens(*opens),
                ChosenIcon::Glyph(Glyph::Bolt),
                Tint::Lime,
            )
        }
        Does::Panel(panel) => (
            ActionKind::Panel,
            panel.word().into(),
            Vec::new(),
            InPane::NewTab,
            ChosenIcon::Glyph(Glyph::Bolt),
            Tint::Lime,
        ),
        Does::Extension(repo) => (
            ActionKind::Extension,
            repo.clone(),
            Vec::new(),
            InPane::NewTab,
            ChosenIcon::Glyph(Glyph::Bolt),
            Tint::Lime,
        ),
        Does::Builtin(builtin) => (
            ActionKind::Builtin,
            builtin.word().into(),
            Vec::new(),
            InPane::NewTab,
            ChosenIcon::Glyph(Glyph::Bolt),
            Tint::Lime,
        ),
        Does::Group { items, icon, tint } => {
            (ActionKind::Group, String::new(), items.clone(), InPane::NewTab, icon.clone(), *tint)
        }
    }
}
