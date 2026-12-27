//! A quick action as a place shows it: its name, what its tooltip says, its
//! look, and why it can't run there if it can't.

use super::super::Workspace;
use super::super::ssh::EditorState;
use super::dimmed::Dimmed;
use super::spot::{PressedAt, RowSpot, Spot};
use crate::language::messages::{files, machines, words};
use crate::language::{Said, Theirs};
use crate::model::catalog::{Kind, Mark};
use crate::model::icon::Icon;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{
    Agent, Builtin, ChosenIcon, Does, Glyph, Opens, Panel, Placed, REPOSITORIES, Runs, Surface, Tint,
};
use crate::model::snippets::shown_command;

/// The most of a snippet's command a tooltip shows, in characters.
const SHOWN: usize = 60;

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
}

/// How a quick action looks.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionLook {
    /// One of the app's glyphs for snippets, tinted.
    Glyph(Glyph, Tint),
    /// The person's own icon.
    File(Icon),
    /// A program's mark.
    Mark(Mark),
    /// The app's icon for one of its own buttons.
    Builtin(Builtin),
    /// The pushpin, filled: the folder is pinned.
    Pinned,
    /// The app's icon for one of its views.
    Panel(Panel),
    /// An extension's: the first letter of its name.
    Letter(char),
}

impl QuickButton {
    /// Whether `other` is the same action and would do the same: a choice
    /// made of one still stands for the other.
    pub fn same_as(&self, other: &QuickButton) -> bool {
        let says = |b: &QuickButton| (b.placed.clone(), b.name.clone(), b.does.clone(), b.command.clone());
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
        Some(QuickButton { placed: placed.clone(), name, tip, look, dimmed, lit, does, command })
    }

    /// Whether a pane bar toggle target is currently active in this window.
    fn is_lit(&self, does: &Does, spot: &Spot) -> bool {
        if !spot.pane_bar {
            return false;
        }
        match does {
            Does::Extension(repo) => {
                let panel = &self.win().panel;
                panel.side_visible() && panel.runs(&format!("{REPOSITORIES}{repo}"))
            }
            Does::Panel(Panel::Chat) => self.session_at(spot).is_ok_and(|key| self.win().chat.get(&key).is_some()),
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
            Placed::Action(id) => {
                let action = &self.quick_actions.file.find(id)?.definition;
                if !action.machines.include(&spot.on) {
                    return None;
                }
                Some((Some(action.label.clone()), action.does.clone()))
            }
            Placed::Builtin(builtin) => Some((None, Does::Builtin(*builtin))),
            Placed::FavouriteAgent => Some((None, Does::Agent { agent: Agent::Favourite, opens: Opens::NewTab })),
            Placed::Agent(id) => {
                let name = self.catalog.get(id).map_or_else(|| id.clone(), |e| e.name.clone());
                Some((Some(name), Does::Agent { agent: Agent::Entry(id.clone()), opens: Opens::NewTab }))
            }
            Placed::Panel(panel) => Some((Some(panel_title(*panel).into()), Does::Panel(*panel))),
            Placed::Snippet(id) => {
                let snippet = self.snippets.find(id);
                let name = snippet.map_or_else(|| id.clone(), |s| s.name.clone());
                let runs =
                    if snippet.is_some_and(|s| s.targeting.new_tab()) { Runs::In(Opens::NewTab) } else { Runs::Sent };
                let does =
                    Does::Snippet { id: id.clone(), runs, icon: ChosenIcon::Glyph(Glyph::Bolt), tint: Tint::Lime };
                Some((Some(name), does))
            }
            Placed::Extension(repo) => {
                let name = self
                    .extensions
                    .iter()
                    .find(|e| e.repository.strip_prefix(REPOSITORIES) == Some(repo.as_str()))
                    .map_or_else(|| repo.rsplit('/').next().unwrap_or(repo).to_string(), |e| e.name.clone());
                Some((Some(name), Does::Extension(repo.clone())))
            }
        }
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
            Does::Agent { agent, .. } => match self.agent_at(agent, &spot.machine) {
                Ok(entry) => format!("Start {}", entry.name),
                Err(_) => "Start the favourite agent".to_string(),
            },
            Does::Snippet { .. } | Does::Panel(_) | Does::Extension(_) | Does::Group { .. } => {
                unreachable!("the person's own action has a label")
            }
        }
    }

    /// What the app's own button says it does at `spot`.
    fn own_tip(&self, does: &Does, spot: &Spot, dimmed: bool) -> Said {
        let Some(row) = &spot.row else { return Said::AsSent(self.own_name(does, spot)) };
        let (name, on) = (&row.name, &spot.on);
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
    fn pinned_at(&self, spot: &Spot) -> bool {
        self.pinnable_at(spot).is_ok_and(|folder| self.pin_of_folder(&spot.machine, &folder).is_some())
    }

    fn pin_words(&self, spot: &Spot) -> &'static str {
        if self.pinned_at(spot) { "Unpin" } else { "Pin" }
    }

    pub(super) fn look_of(&self, does: &Does, spot: &Spot) -> ActionLook {
        match does {
            Does::Snippet { icon: ChosenIcon::Glyph(glyph), tint, .. }
            | Does::Group { icon: ChosenIcon::Glyph(glyph), tint, .. } => ActionLook::Glyph(*glyph, *tint),
            Does::Snippet { icon: ChosenIcon::File(file), tint, .. }
            | Does::Group { icon: ChosenIcon::File(file), tint, .. } => {
                let icons = &self.quick_actions.icons;
                let own = icons.iter().find(|i| &i.file == file).map(|i| ActionLook::File(i.icon.clone()));
                own.unwrap_or(ActionLook::Glyph(Glyph::Bolt, *tint))
            }
            Does::Agent { agent, .. } => ActionLook::Mark(self.agent_mark(agent, &spot.machine)),
            Does::Panel(panel) => ActionLook::Panel(*panel),
            Does::Extension(repository) => ActionLook::Letter(initial(repository)),
            Does::Builtin(Builtin::OpenEditor) => {
                let mark = self.pin_editor(&spot.machine).filter(|(e, _)| e.mark.icon.is_some());
                mark.map_or(ActionLook::Builtin(Builtin::OpenEditor), |(e, _)| ActionLook::Mark(e.mark.clone()))
            }
            Does::Builtin(Builtin::PinToggle) if self.pinned_at(spot) => ActionLook::Pinned,
            Does::Builtin(builtin) => ActionLook::Builtin(*builtin),
        }
    }

    /// The mark of `agent`, installed on `machine` or not.
    fn agent_mark(&self, agent: &Agent, machine: &MachineId) -> Mark {
        let named = match agent {
            Agent::Entry(id) => Some(id.as_str()),
            Agent::Favourite => self.agent.as_deref(),
        };
        let entry = self.agent_at(agent, machine).ok();
        let entry = entry.or_else(|| self.catalog.get(named?).filter(|e| e.kind == Kind::Agent));
        entry.map_or_else(Mark::generic, |e| e.mark.clone())
    }
}

/// The person's `label` at `spot`.
fn labelled(label: &str, spot: &Spot) -> String {
    match &spot.row {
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

/// The first letter of the name in `owner/name`.
fn initial(repository: &str) -> char {
    let name = repository.rsplit('/').next().unwrap_or(repository);
    name.chars().next().unwrap_or('?').to_ascii_uppercase()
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
    }
}
