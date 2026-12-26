//! Settings → Quick actions unplaced-item listing ("Not on this surface") and
//! live-preview button resolution with the active draft overlaid.

use super::super::Workspace;
use super::super::dropdown::{Choices, Listed};
use super::button::{QuickButton, panel_title};
use super::spot::{PressedAt, Spot};
use crate::language::{Said, Theirs, messages::snippets as snippet_msgs};
use crate::model::quick_actions::{Action, ActionKind, Builtin, GroupAddTab, Panel, Placed, REPOSITORIES, Surface};

const BUILTINS: [Placed; 8] = [
    Placed::FavouriteAgent,
    Placed::Builtin(Builtin::NewTerminal),
    Placed::Builtin(Builtin::OpenEditor),
    Placed::Builtin(Builtin::CopyPath),
    Placed::Builtin(Builtin::PinToggle),
    Placed::Builtin(Builtin::SplitDown),
    Placed::Builtin(Builtin::KeepTerminal),
    Placed::Builtin(Builtin::Find),
];

impl Workspace {
    /// Items compatible with `surface` that are not currently placed on it
    /// ("Not on this surface" section, M5v open question 8A).
    pub fn unplaced_for(&self, surface: Surface) -> Vec<Placed> {
        let placed = self.quick_actions.file.surfaces.list(surface);
        let mut out = Vec::new();
        for action in &self.quick_actions.file.actions {
            let entry = Placed::Action(action.handle.clone());
            if !placed.contains(&entry) && !(surface.is_row() && action.definition.does.needs_pane()) {
                out.push(entry);
            }
        }
        for b in BUILTINS {
            let needs_pane = matches!(b, Placed::Builtin(Builtin::SplitDown | Builtin::KeepTerminal | Builtin::Find));
            if !placed.contains(&b) && !(surface.is_row() && needs_pane) {
                out.push(b);
            }
        }
        out
    }

    /// Actions and built-ins eligible to be added to a quick action group
    /// (every non-group user action except `editing_handle`, plus every built-in).
    pub fn group_candidates(&self, editing_handle: Option<&str>) -> Vec<Placed> {
        let mut out = Vec::new();
        for action in &self.quick_actions.file.actions {
            if action.definition.does.is_group() {
                continue;
            }
            if editing_handle.is_some_and(|h| h == action.handle) {
                continue;
            }
            out.push(Placed::Action(action.handle.clone()));
        }
        out.extend(BUILTINS);
        out
    }

    /// Candidates offered under `tab` in the Group editor's inline "Add
    /// directly to this group" picker.
    pub fn group_tab_candidates(&self, tab: GroupAddTab, editing_handle: Option<&str>) -> Vec<(Placed, String)> {
        match tab {
            GroupAddTab::Agents => {
                let mut out = vec![(Placed::FavouriteAgent, "Favourite agent".into())];
                out.extend(
                    self.catalog
                        .entries()
                        .iter()
                        .filter(|e| e.kind == crate::model::catalog::Kind::Agent)
                        .map(|e| (Placed::Agent(e.id.clone()), e.name.clone())),
                );
                out
            }
            GroupAddTab::Snippets => self
                .snippets
                .list
                .iter()
                .filter(|s| !s.handle.starts_with('~'))
                .map(|s| (Placed::Snippet(s.handle.clone()), s.name.clone()))
                .collect(),
            GroupAddTab::Panels => Panel::ALL.iter().map(|&p| (Placed::Panel(p), panel_title(p).into())).collect(),
            GroupAddTab::Extensions => self
                .extensions
                .iter()
                .filter_map(|e| {
                    let repo = e.repository.strip_prefix(REPOSITORIES)?;
                    Some((Placed::Extension(repo.to_string()), e.name.clone()))
                })
                .collect(),
            GroupAddTab::Actions => self
                .group_candidates(editing_handle)
                .into_iter()
                .map(|p| {
                    let label = self
                        .preview_button_for(
                            &p,
                            &self.quick_actions.file.actions,
                            &self.spot(&PressedAt::NewTabMenu(self.preview_machine())).expect("machine spot"),
                        )
                        .map_or_else(|| p.word(), |b| b.name);
                    (p, label)
                })
                .collect(),
        }
    }

    /// Target `(id, label)` choices for single-action kind `kind`.
    pub fn quick_action_target_options(&self, kind: ActionKind) -> Vec<(String, String)> {
        match kind {
            ActionKind::Snippet => self.snippets.list.iter().map(|s| (s.handle.clone(), s.name.clone())).collect(),
            ActionKind::Agent => {
                let mut out = vec![("favourite".into(), "Favourite agent".into())];
                out.extend(
                    self.catalog
                        .entries()
                        .iter()
                        .filter(|e| e.kind == crate::model::catalog::Kind::Agent)
                        .map(|e| (e.id.clone(), e.name.clone())),
                );
                out
            }
            ActionKind::Panel => Panel::ALL.iter().map(|&p| (p.word().into(), panel_title(p).into())).collect(),
            ActionKind::Extension => self
                .extensions
                .iter()
                .filter_map(|e| {
                    let repo = e.repository.strip_prefix(REPOSITORIES)?;
                    Some((repo.to_string(), e.name.clone()))
                })
                .collect(),
            ActionKind::Builtin => Builtin::ALL.iter().map(|&b| (b.word().into(), builtin_label(b).into())).collect(),
            ActionKind::Group => Vec::new(),
        }
    }

    /// Currently chosen target value for the open quick action draft.
    pub(in super::super) fn quick_action_target_choice(&self) -> &str {
        self.quick_actions.draft.as_ref().map_or("", |d| d.target.as_str())
    }

    /// Dropdown choices for the open quick action draft's target field.
    pub(in super::super) fn quick_action_target_choices<'a>(&'a self, set: &'a str) -> Choices<'a> {
        let kind = self.quick_actions.draft.as_ref().map_or(ActionKind::Snippet, |d| d.kind);
        let made: Vec<(String, Said)> = self
            .quick_action_target_options(kind)
            .into_iter()
            .map(|(id, label)| (id, Theirs::name(label).into()))
            .collect();
        Choices::new(("", snippet_msgs::target()), Listed::Made(made), set)
    }

    /// Apply a target picked from the Quick actions Target dropdown.
    pub fn choose_quick_action_target(&mut self, value: &str) {
        if value.is_empty() {
            return;
        }
        let value = value.to_string();
        self.change_quick_action_draft(|d| d.set_target(value));
    }

    /// Resolve the preview icon [`ActionLook`] for any `item` (placed or
    /// unplaced) without recomputing a whole surface list.
    pub fn preview_look_of(&self, item: &Placed) -> Option<super::button::ActionLook> {
        let spot = self.spot(&PressedAt::NewTabMenu(self.preview_machine()))?;
        self.preview_button_for(item, &self.quick_actions.file.actions, &spot).map(|b| b.look)
    }

    /// Resolve preview buttons for `surface` with the active draft overlaid
    /// (live preview strip in Settings → Quick actions).
    pub fn preview_quick_buttons(&self, surface: Surface) -> Vec<QuickButton> {
        let machine = self.preview_machine();
        let spot = self.spot(&PressedAt::NewTabMenu(machine)).expect("machine spot");
        let mut actions = self.quick_actions.file.actions.clone();
        let mut list = self.quick_actions.file.surfaces.list(surface).to_vec();
        if let Some(draft) = &self.quick_actions.draft
            && let Some(preview) = draft.preview_action()
        {
            overlay_draft_preview(&mut actions, &mut list, preview, draft.surfaces.contains(&surface));
        }
        list.iter().filter_map(|placed| self.preview_button_for(placed, &actions, &spot)).collect()
    }

    fn preview_button_for(&self, placed: &Placed, actions: &[Action], spot: &Spot) -> Option<QuickButton> {
        match placed {
            Placed::Action(id) => {
                let action = actions.iter().find(|a| a.handle == *id)?;
                let look = self.look_of(&action.definition.does, spot);
                Some(QuickButton {
                    placed: placed.clone(),
                    name: action.definition.label.clone(),
                    tip: crate::language::Said::AsSent(action.definition.label.clone()),
                    look,
                    dimmed: None,
                    lit: false,
                    does: action.definition.does.clone(),
                    command: None,
                })
            }
            _ => self.button_at(placed, spot),
        }
    }
}

fn overlay_draft_preview(actions: &mut Vec<Action>, list: &mut Vec<Placed>, preview: Action, wants: bool) {
    let entry = Placed::Action(preview.handle.clone());
    if let Some(slot) = actions.iter_mut().find(|a| a.handle == preview.handle) {
        *slot = preview;
    } else {
        actions.push(preview);
    }
    if wants && !list.contains(&entry) {
        list.push(entry);
    } else if !wants {
        list.retain(|p| p != &entry);
    }
}

fn builtin_label(b: Builtin) -> &'static str {
    match b {
        Builtin::NewTerminal => "New terminal",
        Builtin::OpenEditor => "Open in editor",
        Builtin::CopyPath => "Copy path",
        Builtin::PinToggle => "Pin / unpin",
        Builtin::SplitDown => "Split down",
        Builtin::KeepTerminal => "Keep terminal",
        Builtin::Find => "Find in pane",
    }
}
