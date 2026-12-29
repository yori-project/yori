//! The agent catalog in the window: which terminals
//! are agents (the agents section), what each machine has installed, and the
//! new-tab menu that starts one.

use super::{Effect, Workspace};
use crate::language::messages::{refusals, sidebar};
use crate::language::{Message, Said, Theirs};
use crate::model::catalog::conversation::{self, Form};
use crate::model::catalog::{self, Entry, Kind};
use crate::model::machines::{Kind as MachineKind, MachineId};
use crate::model::run::Run;
use std::time::Instant;
use yori_client::{Terminal, TerminalId, TerminalState};

/// The new-tab menu, while it's open: a terminal, the agents installed on its
/// machine, and any quick actions placed on `new_tab_menu`. Selection is kept
/// by identity across config reloads so a changed action never runs by habit.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTabMenu {
    /// The machine whose agents and quick actions it lists: the focused pane's,
    /// else the starred one (where a new tab would open).
    pub machine: MachineId,
    /// The selected row, kept by identity (`Terminal` when first opened).
    pub selected: Option<super::quick_actions::NewTabSelection>,
    /// An open group flyout submenu beside the `+` menu.
    pub flyout: Option<super::quick_actions::GroupFlyout>,
}

/// One item of the new-tab menu.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuItem {
    /// A terminal: the login shell, as ⌘T.
    Terminal,
    /// A catalog agent installed there.
    Agent(Box<Entry>),
}

impl MenuItem {
    /// As its button is labelled (`state`'s `buttons`).
    pub fn label(&self) -> Said {
        match self {
            MenuItem::Terminal => sidebar::new_terminal_tab(),
            MenuItem::Agent(e) => sidebar::agent(Theirs::name(&e.name)),
        }
        .into()
    }
}

impl Workspace {
    /// The catalog entry a listed terminal on `machine` is, while it's an
    /// agent: its foreground program while it runs, else the agent last
    /// seen there (an agent that ended, or one whose machine isn't
    /// answering).
    pub fn agent_of(&self, machine: &MachineId, t: &Terminal) -> Option<&Entry> {
        let now = match (&t.state, &t.program) {
            (TerminalState::Running, Some(p)) => Some(self.catalog.find(p)),
            _ => None,
        };
        let entry = match now {
            Some(found) => found,
            None => self.agents_seen.get(&(machine.clone(), t.id.clone())).and_then(|id| self.catalog.get(id)),
        };
        entry.filter(|e| e.kind == Kind::Agent)
    }

    /// The catalog entry whose mark a terminal's sidebar row shows: its agent
    /// (remembered when exited), else a running catalog tool or editor with a
    /// drawable mark.
    pub fn program_of(&self, machine: &MachineId, t: &Terminal) -> Option<&Entry> {
        if let Some(agent) = self.agent_of(machine, t) {
            return Some(agent);
        }
        match (&t.state, &t.program) {
            (TerminalState::Running, Some(p)) => self.catalog.find(p).filter(|e| e.has_terminal_mark()),
            _ => None,
        }
    }

    /// Remember which of `machine`'s terminals run a catalog agent now, so
    /// one that ends stays listed as that agent, exited; forget terminals
    /// no longer listed, and any now running another program.
    pub(super) fn remember_agents(&mut self, machine: &MachineId) {
        let Some(m) = self.machines.get(machine) else { return };
        let listed: Vec<(yori_client::TerminalId, Option<Option<String>>)> = m
            .sessions
            .iter()
            .flat_map(|s| &s.terminals)
            .map(|t| {
                let now = match (&t.state, &t.program) {
                    (TerminalState::Running, Some(p)) => {
                        Some(self.catalog.find(p).filter(|e| e.kind == Kind::Agent).map(|e| e.id.clone()))
                    }
                    _ => None,
                };
                (t.id.clone(), now)
            })
            .collect();
        self.agents_seen.retain(|(m, t), _| m != machine || listed.iter().any(|(id, _)| id == t));
        // Programs that report their status: remembered while
        // they run, so one that ends stays listed, exited.
        let reporting: Vec<(TerminalId, Option<String>)> = m
            .sessions
            .iter()
            .flat_map(|s| &s.terminals)
            .filter(|t| t.state == TerminalState::Running)
            .map(|t| (t.id.clone(), t.agent.as_ref().map(|a| a.app.clone().unwrap_or_default())))
            .collect();
        let all: Vec<TerminalId> = m.sessions.iter().flat_map(|s| &s.terminals).map(|t| t.id.clone()).collect();
        self.reporters_seen.retain(|(mm, t), _| mm != machine || all.contains(t));
        for (terminal, app) in reporting {
            let key = (machine.clone(), terminal);
            match app {
                Some(app) => {
                    self.reporters_seen.insert(key, app);
                }
                None => {
                    self.reporters_seen.remove(&key);
                }
            }
        }
        for (terminal, now) in listed {
            let key = (machine.clone(), terminal);
            match now {
                Some(Some(id)) => {
                    self.agents_seen.insert(key, id);
                }
                Some(None) => {
                    self.agents_seen.remove(&key);
                }
                None => {}
            }
        }
    }

    /// The name the program that reported in terminal `t` on `machine`
    /// went by, if one did while it ran.
    pub fn reporter_seen(&self, machine: &MachineId, t: &TerminalId) -> Option<&str> {
        self.reporters_seen.get(&(machine.clone(), t.clone())).map(String::as_str)
    }

    /// `machine` was reached: what's installed there is looked at, once,
    /// if this home is an Owner of it (the daemon runs an exec for no one
    /// else).
    pub(super) fn catalog_reached(&mut self, machine: &MachineId) {
        let owned =
            self.machines.get(machine).is_some_and(|m| matches!(m.kind, MachineKind::Local | MachineKind::Owner));
        if owned {
            self.installs.reached(machine);
            self.take_look_asks();
        }
    }

    /// The window gained focus: machines looked at an hour or more ago are
    /// looked at again.
    pub(super) fn catalog_on_focus(&mut self) {
        // The person's own marks, read again: one swapped is drawn now; what's
        // wrong with one, said in the footer.
        let (_, problems) = self.own_icons.apply(&mut self.catalog);
        if let Some(why) = problems.into_iter().next() {
            self.say(why);
        }
        self.installs.on_focus(Instant::now());
        self.take_look_asks();
    }

    /// A look at `machine` came back. Whether anything shown changed.
    pub fn on_looked(&mut self, machine: &MachineId, result: Result<catalog::Installed, String>) -> bool {
        self.installs.on_found(machine, result, Instant::now())
    }

    fn take_look_asks(&mut self) {
        for machine in self.installs.take_asks() {
            let exec = catalog::look_exec(&self.catalog);
            self.effects.push(Effect::Look { machine, exec });
        }
    }

    /// The mark a tab shows (requirement 8): its focused pane's program's,
    /// the one that pane's bar shows, but at full strength, not dulled as the
    /// bar's is; `None` for a plain shell or a program the catalog doesn't
    /// know.
    pub fn tab_mark(&self, tab: crate::model::layout::TabId) -> Option<(String, catalog::Mark)> {
        let pane = self.panes.get(&self.layout.tab(tab)?.stored_focus())?;
        match crate::model::panebar::icon(self, pane) {
            crate::model::panebar::Icon::Mark { id, name, .. } => self.catalog.get(&id).map(|e| (name, e.mark.clone())),
            crate::model::panebar::Icon::Terminal => None,
        }
    }

    /// The machine a new tab opens on: the focused pane's, else the
    /// starred one (⌘N's).
    fn new_tab_machine(&self) -> Option<MachineId> {
        let focused = self.layout.stored_focus().filter(|p| self.settings_tab != Some(*p));
        match focused.and_then(|p| self.panes.get(&p)) {
            Some(p) => Some(p.machine.clone()),
            None => self.machines.starred_now().ok().map(|m| m.id.clone()),
        }
    }

    /// The new-tab menu's items: a terminal, then the agents installed on
    /// `machine` in catalog order.
    pub fn new_tab_items(&self, machine: &MachineId) -> Vec<MenuItem> {
        let mut out = vec![MenuItem::Terminal];
        if let Some(installed) = self.installs.of(machine) {
            out.extend(
                self.catalog.agents().filter(|e| installed.has(e)).map(|e| MenuItem::Agent(Box::new(e.clone()))),
            );
        }
        out
    }

    /// Open the new-tab menu, or close it.
    pub(super) fn toggle_new_tab_menu(&mut self) -> Result<(), Said> {
        if self.win_mut().new_tab_menu.take().is_some() {
            return Ok(());
        }
        self.place_for(crate::model::layout_card::Asked::terminal())?;
        let Some(machine) = self.new_tab_machine() else { return Err(refusals::no_machine_for_tab().into()) };
        // A machine reached but never looked at (a look that failed): try now.
        if self.installs.of(&machine).is_none() && !self.installs.looking(&machine) {
            self.catalog_reached(&machine);
        }
        self.win_mut().person_card = None;
        self.win_mut().quick_more = None;
        self.win_mut().quick_group = None;
        self.win_mut().pane_menu = None;
        self.win_mut().new_tab_menu =
            Some(NewTabMenu { machine, selected: Some(super::quick_actions::NewTabSelection::Terminal), flyout: None });
        Ok(())
    }

    /// Move the menu's selection by `by`, wrapping over all rows (including
    /// quick actions and the footer).
    pub fn new_tab_menu_step(&mut self, by: isize) {
        let Some(menu) = self.win().new_tab_menu.clone() else { return };
        let rows = self.new_tab_rows(&menu.machine);
        if rows.is_empty() {
            return;
        }
        let next = match Self::new_tab_selected_index(&menu, &rows) {
            Some(i) => (i as isize + by).rem_euclid(rows.len() as isize) as usize,
            None if by >= 0 => 0,
            None => rows.len() - 1,
        };
        if let Some(open) = self.win_mut().new_tab_menu.as_mut() {
            open.selected = Some(rows[next].as_selection());
        }
    }

    /// Pick the menu's row `index` (its selection when `None`).
    pub fn new_tab_menu_pick(&mut self, index: Option<usize>) -> Result<(), Said> {
        self.new_tab_menu_pick_row(index).map_err(Said::AsSent)
    }

    /// Start agent `id` in a new tab of the focused pane's session, in its
    /// folder (a new session on the starred machine when no pane is
    /// focused), through that machine's login shell. Refused, saying why,
    /// when the catalog has no such agent or it isn't installed there.
    pub(super) fn start_agent(&mut self, id: &str) -> Result<(), Said> {
        self.place_for(crate::model::layout_card::Asked::agent())?;
        let Some(entry) = self.catalog.get(id).filter(|e| e.kind == Kind::Agent).cloned() else {
            return Err(refusals::no_such_agent(Theirs::code(id)).into());
        };
        let Some(machine) = self.new_tab_machine() else { return Err(refusals::no_machine_for_tab().into()) };
        let run = self.agent_run(&entry, &machine)?;
        self.new_tab_in_session(run)?;
        self.started_agent(&machine, &entry.id);
        Ok(())
    }

    /// What starting `entry` on `machine` runs, through its login shell:
    /// a new conversation, under a new id, when the entry can take one; else
    /// its `start`, as ever. Refused, saying why, while it isn't known to
    /// be installed there.
    pub(super) fn agent_run(&self, entry: &Entry, machine: &MachineId) -> Result<Run, Said> {
        let name = Theirs::name(self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default());
        let Some(installed) = self.installs.of(machine) else {
            return Err(refusals::agents_unknown(name).into());
        };
        let not_installed = || Said::from(refusals::agent_not_installed(Theirs::name(&entry.name), name));
        if entry.conversation.is_none() {
            return catalog::start_argv(entry, installed, None).map(Run::Command).ok_or_else(not_installed);
        }
        let id = conversation::new_id()?;
        conversation::conversation_run(entry, installed, Form::New, id).ok_or_else(not_installed)
    }

    /// A pin's second quick action: its favourite or most-used agent.
    pub fn start_pin_agent(&mut self, machine: &MachineId, pin: yori_client::PinId) -> Result<(), Said> {
        let folder = self.pin_folder(machine, pin)?;
        let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        let Some(entry) = self.pin_agent(machine).cloned() else {
            return Err(refusals::no_agent_installed(Theirs::name(name)).into());
        };
        let run = self.agent_run(&entry, machine)?;
        self.new_tab_running_in(machine, &folder, run)?;
        self.started_agent(machine, &entry.id);
        Ok(())
    }

    /// A pin's third quick action: its folder in the editor (on
    /// another machine over SSH, or the card asking for its address).
    pub fn open_pin_in_editor(&mut self, machine: &MachineId, pin: yori_client::PinId) -> Result<(), Said> {
        let folder = self.pin_folder(machine, pin)?;
        self.open_in_editor(machine, vec![folder])
    }

    /// Open `path` on `machine` in the configured external editor.
    pub fn open_path_in_editor(&mut self, machine: &MachineId, path: &std::path::Path) -> Result<(), Said> {
        self.open_in_editor(machine, vec![path.to_path_buf()])
    }

    /// A group's editor action: each of its pins (at most 8) in the editor.
    pub fn open_group_in_editor(&mut self, machine: &MachineId, group: yori_client::GroupId) -> Result<(), Said> {
        let pins: Vec<yori_client::PinId> = self
            .shown_pins(machine)
            .iter()
            .find_map(|i| match i {
                yori_client::Pinned::Group(g) if g.id == group => Some(g.pins.iter().map(|p| p.id).take(8).collect()),
                _ => None,
            })
            .ok_or_else(refusals::group_undone)?;
        let folders = pins.into_iter().map(|pin| self.pin_folder(machine, pin)).collect::<Result<Vec<_>, _>>()?;
        self.open_in_editor(machine, folders)
    }

    /// Count a start of agent `id` on `machine` from this device, for the
    /// pins' most-used agent, kept in `window-state.json`.
    pub(super) fn started_agent(&mut self, machine: &MachineId, id: &str) {
        let n = self.agent_starts.entry(machine.clone()).or_default().entry(id.to_string()).or_default();
        *n = n.saturating_add(1);
        self.layout_changed = true;
    }

    /// The agent a pin on `machine` offers: of those installed there,
    /// the one started most often there from this device (the first in
    /// catalog order among equals); before any was started, the first
    /// installed in catalog order. `None` when none is installed (or it
    /// isn't known yet): the button isn't drawn.
    pub fn most_used_agent(&self, machine: &MachineId) -> Option<&Entry> {
        let installed = self.installs.of(machine)?;
        let counts = self.agent_starts.get(machine);
        let count = |e: &Entry| counts.and_then(|c| c.get(&e.id)).copied().unwrap_or(0);
        let mut best: Option<&Entry> = None;
        for e in self.catalog.agents().filter(|e| installed.has(e)) {
            if best.is_none_or(|b| count(e) > count(b)) {
                best = Some(e);
            }
        }
        best
    }

    /// The agent a pin on `machine` offers: the favourite
    /// agent where it is installed, else the most used there.
    pub fn pin_agent(&self, machine: &MachineId) -> Option<&Entry> {
        let installed = self.installs.of(machine)?;
        self.agent
            .as_deref()
            .and_then(|id| self.catalog.get(id))
            .filter(|e| e.kind == Kind::Agent && installed.has(e))
            .or_else(|| self.most_used_agent(machine))
    }

    /// Tooltip for a pin's agent button, noting when it fell back from a
    /// favourite agent not installed on `on`.
    pub fn pin_agent_tip(&self, entry: &Entry, pin: &str, on: &str) -> Message {
        let (agent, folder, on) = (Theirs::name(&entry.name), Theirs::name(pin), Theirs::name(on));
        let fav = self.agent.as_deref().and_then(|id| self.catalog.get(id)).filter(|e| e.kind == Kind::Agent);
        match fav {
            Some(f) if f.id != entry.id => sidebar::start_agent_instead(agent, folder, on, Theirs::name(&f.name)),
            _ => sidebar::start_agent(agent, folder, on),
        }
    }

    /// The `agent` setting's value for `agent.favourite <arg>`: a catalog
    /// agent's id, or `""` (the most used) for `most-used`.
    pub fn favourite_agent_value(&self, arg: &str) -> Result<String, Said> {
        if arg == "most-used" {
            return Ok(String::new());
        }
        match self.catalog.get(arg) {
            Some(e) if e.kind == Kind::Agent => Ok(e.id.clone()),
            _ => Err(refusals::no_such_agent(Theirs::code(arg)).into()),
        }
    }

    /// The `editor` setting's catalog editor, or with none set the
    /// catalog's first.
    pub(super) fn editor_entry(&self) -> Option<&Entry> {
        match &self.editor {
            Some(id) => self.catalog.get(id).filter(|e| e.kind == Kind::Editor),
            None => self.catalog.editors().next(),
        }
    }
}

#[cfg(test)]
mod editor_tests;
#[cfg(test)]
pub(super) mod tests;
