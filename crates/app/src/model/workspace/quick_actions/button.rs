//! A quick action as a place shows it: its name, what its tooltip says, its
//! look, and why it can't run there if it can't.

use super::super::Workspace;
use super::super::ssh::EditorState;
use super::dimmed::Dimmed;
pub use super::look::ActionLook;
use super::spot::{PressedAt, RowSpot, Spot};
use crate::language::messages::{files, machines, sidebar, words};
use crate::language::{Said, Theirs};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{
    Agent, Builtin, ChosenIcon, Does, Glyph, Opens, Panel, Placed, REPOSITORIES, Runs, Surface, Tint,
};
use crate::model::snippets::shown_command;

/// The most of a snippet's command a tooltip shows, in characters.
const SHOWN: usize = 60;

/// Rendered execution target of a [`QuickButton`], captured on draw so stale
/// clicks cannot launch on a different machine or switch between pane-send and
/// new-session execution after sandbox routing changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QuickTarget {
    /// Opens or launches on this resolved machine.
    Machine(MachineId),
    /// Sends directly into this existing terminal pane.
    Pane(PaneId),
    /// Machine- or pane-targeted action whose target was unresolved when drawn.
    Unresolved,
    /// Action without a machine/pane routing choice.
    Fixed,
}

impl QuickTarget {
    /// Stable identity token for Jump-anywhere selection invalidation.
    pub fn jump_key(&self) -> String {
        match self {
            QuickTarget::Machine(m) => format!("m:{m}"),
            QuickTarget::Pane(p) => format!("p:{}", p.0),
            QuickTarget::Unresolved => "unresolved".into(),
            QuickTarget::Fixed => "fixed".into(),
        }
    }
}

/// A quick action resolved for one place.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickButton {
    /// Which, as its list names it: what a press asks for.
    pub placed: Placed,
    /// Its name, in a menu.
    pub name: String,
    /// What it does here, for its tooltip and its accessible name; dimmed,
    /// why it can't.
    pub tip: Said,
    /// How it looks.
    pub look: ActionLook,
    /// Why it can't run here.
    pub dimmed: Option<Dimmed>,
    /// Whether this toggle target is currently open/active on this pane bar
    /// (extension shown in this window, chat panel open, or folders shown).
    pub lit: bool,
    /// What pressing it does.
    pub does: Does,
    /// The command it would run.
    pub(super) command: Option<String>,
    /// Rendered target or execution plan, used to reject stale clicks after
    /// sandbox routing or pane state changes.
    pub target: QuickTarget,
}

impl QuickButton {
    /// Whether `other` is the same action and would do the same: a choice
    /// made of one still stands for the other.
    pub fn same_as(&self, other: &QuickButton) -> bool {
        let says =
            |b: &QuickButton| (b.placed.clone(), b.name.clone(), b.does.clone(), b.command.clone(), b.target.clone());
        says(self) == says(other)
    }

    /// Stable hash of what pressing this button runs, used to verify menu
    /// clicks against reloads between draw and click (M1).
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.placed.hash(&mut h);
        self.name.hash(&mut h);
        self.does.hash(&mut h);
        self.command.hash(&mut h);
        self.target.hash(&mut h);
        h.finish()
    }

    /// What kind of thing it is, as the new-tab menu hints: `here` on this
    /// machine, where an extension runs.
    pub fn kind_hint(&self, here: bool) -> &'static str {
        match (&self.placed, &self.does) {
            (Placed::Builtin(_), _) | (_, Does::Builtin(_)) => "built-in",
            (_, Does::Snippet { .. }) => "snippet",
            (_, Does::Agent { .. }) => "agent",
            (_, Does::Panel(_)) => "panel",
            (_, Does::Extension(_)) if here => "ext",
            (_, Does::Extension(_)) => "local ext",
            (_, Does::Group { .. }) => "group",
        }
    }
}

impl Workspace {
    /// What `surface`'s list shows at `at`, in its order. One its own
    /// `machines` hides there, and one that is gone, isn't in it.
    pub fn quick_buttons(&self, surface: Surface, at: &PressedAt) -> Vec<QuickButton> {
        let Some(spot) = self.spot(at) else { return Vec::new() };
        let list = self.quick_actions.file.surfaces.list(surface);
        list.iter().filter_map(|placed| self.button_at(placed, &spot)).collect()
    }

    /// `placed` at `spot`; none where it isn't shown.
    pub(super) fn button_at(&self, placed: &Placed, spot: &Spot) -> Option<QuickButton> {
        let (label, does) = self.resolve_placed(placed, spot)?;
        let dimmed = self.dimmed(&does, spot);
        let command = self.command_of(&does);
        let name = label.clone().unwrap_or_else(|| self.own_name(&does, spot));
        let ready = match &label {
            Some(label) if label.is_empty() && does.is_group() => Said::AsSent("Group".into()),
            Some(label) => Said::AsSent(labelled(label, spot)),
            None => self.own_tip(&does, spot, dimmed.is_some()),
        };
        let tip = match (&dimmed, &command) {
            (Some(dimmed), _) => words::because(ready, Said::AsSent(dimmed.why.clone())).into(),
            (None, Some(command)) => {
                let shell = if matches!(does, Does::Snippet { runs: Runs::Sent, .. }) && spot.pane.is_some() {
                    ""
                } else {
                    self.shell_note(&spot.machine)
                };
                words::because(ready, Said::AsSent(format!("{}{shell}", shortened(command)))).into()
            }
            (None, None) => ready,
        };
        let look = self.look_of(&does, spot);
        let lit = self.is_lit(&does, spot);
        let target = self.target_of(&does, spot);
        Some(QuickButton { placed: placed.clone(), name, tip, look, dimmed, lit, does, command, target })
    }

    fn target_of(&self, does: &Does, spot: &Spot) -> QuickTarget {
        match does {
            Does::Agent { .. } | Does::Builtin(Builtin::NewTerminal) => {
                self.agent_target_machine(spot).map_or(QuickTarget::Unresolved, QuickTarget::Machine)
            }
            Does::Snippet { id, runs, .. } => {
                let Some(snippet) = self.snippets.find(id) else { return QuickTarget::Unresolved };
                match self.plan_quick_snippet(snippet, *runs, spot) {
                    Ok(super::snippet_plan::QuickSnippetPlan::OpenOn { machine, .. }) => QuickTarget::Machine(machine),
                    Ok(super::snippet_plan::QuickSnippetPlan::SendTo(pane)) => QuickTarget::Pane(pane),
                    Err(_) => QuickTarget::Unresolved,
                }
            }
            _ if does.needs_pane() => spot.pane.map_or(QuickTarget::Unresolved, QuickTarget::Pane),
            _ => QuickTarget::Fixed,
        }
    }

    /// Whether a pane bar or machine row toggle target is currently active.
    fn is_lit(&self, does: &Does, spot: &Spot) -> bool {
        let on_machine = spot.row.as_ref().is_some_and(|r| r.surface == Surface::Machine);
        if !spot.pane_bar && !on_machine {
            return false;
        }
        match does {
            Does::Extension(repo) if spot.pane_bar => {
                let panel = &self.win().panel;
                panel.side_visible() && panel.runs(&format!("{REPOSITORIES}{repo}"))
            }
            Does::Panel(Panel::Chat) if spot.pane_bar => {
                self.session_at(spot).is_ok_and(|key| self.win().chat.get(&key).is_some())
            }
            Does::Panel(Panel::Folders) => self.folders_shown(&spot.machine),
            Does::Group { items, .. } => items.iter().any(|p| self.placed_is_lit(p, spot)),
            _ => false,
        }
    }

    fn placed_is_lit(&self, placed: &Placed, spot: &Spot) -> bool {
        match placed {
            Placed::Action(id) => self
                .quick_actions
                .file
                .find(id)
                .is_some_and(|a| !a.definition.does.is_group() && self.is_lit(&a.definition.does, spot)),
            Placed::Panel(panel) => self.is_lit(&Does::Panel(*panel), spot),
            Placed::Extension(repo) => self.is_lit(&Does::Extension(repo.clone()), spot),
            _ => false,
        }
    }

    fn resolve_placed(&self, placed: &Placed, spot: &Spot) -> Option<(Option<String>, Does)> {
        match placed {
            Placed::Action(id) => self.resolve_own_action(id, spot),
            Placed::Builtin(builtin) => Some((None, Does::Builtin(*builtin))),
            Placed::FavouriteAgent => Some((None, Does::Agent { agent: Agent::Favourite, opens: Opens::NewTab })),
            Placed::Agent(id) => {
                let name = self.catalog.get(id).map_or_else(|| id.clone(), |e| e.name.clone());
                Some((Some(name), Does::Agent { agent: Agent::Entry(id.clone()), opens: Opens::NewTab }))
            }
            Placed::Panel(panel) => self.resolve_panel(*panel, spot),
            Placed::Snippet(id) => Some(self.resolve_snippet(id)),
            Placed::Extension(repo) => Some((Some(self.extension_name(repo)), Does::Extension(repo.clone()))),
        }
    }

    fn resolve_own_action(&self, id: &str, spot: &Spot) -> Option<(Option<String>, Does)> {
        let action = &self.quick_actions.file.find(id)?.definition;
        self.action_included_at(action, spot).then(|| (Some(action.label.clone()), action.does.clone()))
    }

    fn resolve_panel(&self, panel: Panel, spot: &Spot) -> Option<(Option<String>, Does)> {
        let on_machine = spot.row.as_ref().is_some_and(|r| r.surface == Surface::Machine);
        if panel == Panel::Folders && on_machine {
            return (!self.machines.get(&spot.machine).is_some_and(|m| m.is_shared()))
                .then_some((None, Does::Panel(Panel::Folders)));
        }
        if panel == Panel::RemoteDesktop && (on_machine || spot.pane_bar) {
            return self
                .shows_remote_desktop_button(&spot.machine, on_machine)
                .then_some((None, Does::Panel(Panel::RemoteDesktop)));
        }
        Some((Some(panel_title(panel).into()), Does::Panel(panel)))
    }

    fn shows_remote_desktop_button(&self, machine: &MachineId, require_online: bool) -> bool {
        if *machine == *self.machines.local_id() {
            return false;
        }
        let Some(m) = self.machines.get(machine) else { return false };
        !m.is_shared() && (!require_online || matches!(m.reach, crate::model::machines::Reach::Online { .. }))
    }

    fn resolve_snippet(&self, id: &str) -> (Option<String>, Does) {
        let snippet = self.snippets.find(id);
        let name = snippet.map_or_else(|| id.to_string(), |s| s.name.clone());
        let runs = if snippet.is_some_and(|s| s.targeting.new_tab()) { Runs::In(Opens::NewTab) } else { Runs::Sent };
        (Some(name), Does::Snippet { id: id.into(), runs, icon: ChosenIcon::Glyph(Glyph::Bolt), tint: Tint::Lime })
    }

    fn command_of(&self, does: &Does) -> Option<String> {
        let Does::Snippet { id, .. } = does else { return None };
        self.snippets.find(id).map(|s| s.command.clone())
    }

    /// Said of a command on a machine whose login shell this app can't learn.
    fn shell_note(&self, machine: &MachineId) -> &'static str {
        if self.machines.get(machine).is_some_and(|m| m.is_shared()) { " (in /bin/sh)" } else { "" }
    }

    /// The app's own name for what `does` does at `spot`.
    fn own_name(&self, does: &Does, spot: &Spot) -> String {
        match does {
            Does::Builtin(Builtin::OpenEditor) => format!("Open in {}", self.editor_words(&spot.machine)),
            Does::Builtin(Builtin::PinToggle) => self.pin_words(spot).to_string(),
            Does::Builtin(builtin) => builtin_name(*builtin).to_string(),
            Does::Agent { agent, .. } => match self.agent_target_machine(spot).and_then(|m| self.agent_at(agent, &m)) {
                Ok(entry) => format!("Start {}", entry.name),
                Err(_) => "Start the favourite agent".to_string(),
            },
            Does::Panel(panel) => panel_title(*panel).to_string(),
            Does::Snippet { .. } | Does::Extension(_) | Does::Group { .. } => {
                unreachable!("the person's own action has a label")
            }
        }
    }

    /// What the app's own button says it does at `spot`.
    fn own_tip(&self, does: &Does, spot: &Spot, dimmed: bool) -> Said {
        let Some(row) = &spot.row else { return self.non_row_tip(does, spot) };
        let (name, on) = (&row.name, &spot.on);
        if row.surface == Surface::Machine {
            return self.machine_row_tip(does, spot, on);
        }
        match does {
            Does::Builtin(Builtin::NewTerminal) => {
                files::new_terminal_in(Theirs::name(row.folder_words()), Theirs::name(on)).into()
            }
            Does::Builtin(Builtin::CopyPath) => files::copy_path_of(Theirs::name(name), Theirs::name(on)).into(),
            Does::Builtin(Builtin::PinToggle) => {
                let (folder, machine) = (Theirs::name(row.folder_words()), Theirs::name(on));
                if self.pinned_at(spot) { files::unpin_on(folder, machine) } else { files::pin_on(folder, machine) }
                    .into()
            }
            Does::Builtin(Builtin::OpenEditor) => self.editor_tip(row, spot, dimmed),
            Does::Agent { agent, .. } => match self.agent_at(agent, &spot.machine) {
                Ok(entry) => self.pin_agent_button_tip(&spot.machine, entry, &row.folder_words(), on).into(),
                Err(_) => Said::AsSent(format!("Start the favourite agent in {} on {on}", row.folder_words())),
            },
            _ => Said::AsSent(format!("{} on {name} on {on}", self.own_name(does, spot))),
        }
    }

    fn non_row_tip(&self, does: &Does, spot: &Spot) -> Said {
        match does {
            Does::Panel(Panel::RemoteDesktop) => crate::language::messages::browser::split_desktop().into(),
            _ => Said::AsSent(self.own_name(does, spot)),
        }
    }

    fn machine_row_tip(&self, does: &Does, spot: &Spot, on: &str) -> Said {
        match does {
            Does::Builtin(Builtin::NewTerminal) => {
                let label =
                    self.machine_view(&spot.machine).map(|m| m.label()).unwrap_or_else(|| Theirs::name(on).into());
                machines::new_terminal_on(label).into()
            }
            Does::Panel(Panel::Folders) => if self.folders_shown(&spot.machine) {
                sidebar::hide_folders(Theirs::name(on))
            } else {
                sidebar::show_folders(Theirs::name(on))
            }
            .into(),
            Does::Panel(Panel::RemoteDesktop) => {
                crate::language::messages::browser::open_desktop(Theirs::name(on)).into()
            }
            _ => Said::AsSent(format!("{} on {on}", self.own_name(does, spot))),
        }
    }

    fn editor_tip(&self, row: &RowSpot, spot: &Spot, dimmed: bool) -> Said {
        let editor = self.editor_words(&spot.machine);
        let itself = row.surface != Surface::File || spot.machine == *self.machines.local_id();
        let what = if itself { row.name.clone() } else { row.folder_words() };
        let open = machines::open_in(Theirs::name(what), Theirs::name(&editor));
        match self.pin_editor(&spot.machine) {
            Some((_, state @ EditorState::NeedsAddress)) if !dimmed => match state.why_not(&editor, &spot.on) {
                Some(why) => words::because(open, why).into(),
                None => open.into(),
            },
            _ => open.into(),
        }
    }

    fn editor_words(&self, machine: &MachineId) -> String {
        self.pin_editor(machine).map_or_else(|| "the editor".to_string(), |(e, _)| e.name.clone())
    }

    /// Whether the folder `spot` pins is pinned.
    pub(super) fn pinned_at(&self, spot: &Spot) -> bool {
        self.pinnable_at(spot).is_ok_and(|folder| self.pin_of_folder(&spot.machine, &folder).is_some())
    }

    fn pin_words(&self, spot: &Spot) -> &'static str {
        if self.pinned_at(spot) { "Unpin" } else { "Pin" }
    }
}

/// The person's `label` at `spot`.
fn labelled(label: &str, spot: &Spot) -> String {
    match &spot.row {
        Some(row) if row.surface == Surface::Machine => format!("{label} on {}", spot.on),
        Some(row) => format!("{label} in {} on {}", row.folder_words(), spot.on),
        None => label.to_string(),
    }
}

fn builtin_name(builtin: Builtin) -> &'static str {
    match builtin {
        Builtin::NewTerminal => "New terminal",
        Builtin::OpenEditor => "Open in the editor",
        Builtin::CopyPath => "Copy path",
        Builtin::PinToggle => "Pin",
        Builtin::SplitDown => "Split down",
        Builtin::KeepTerminal => "Keep terminal",
        Builtin::Find => "Find in terminal",
    }
}

/// `command` on one line, cut to [`SHOWN`] characters, with nothing in it
/// hidden.
fn shortened(command: &str) -> String {
    let (lines, more) = shown_command(command, 1);
    let line = lines.first().map(String::as_str).unwrap_or_default();
    let cut: String = line.chars().take(SHOWN).collect();
    if more > 0 || cut.len() < line.len() { format!("{cut}…") } else { cut }
}

/// Human-readable title for a panel target.
pub fn panel_title(panel: Panel) -> &'static str {
    match panel {
        Panel::Changes => "Changes",
        Panel::Worktrees => "Worktrees",
        Panel::History => "History",
        Panel::Chat => "Chat",
        Panel::Agents => "Agents",
        Panel::Settings => "Settings",
        Panel::Folders => "Folders",
        Panel::RemoteDesktop => "Remote Desktop",
    }
}
