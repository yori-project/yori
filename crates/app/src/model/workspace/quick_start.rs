//! Quick start guide and first-click preferred agent picker actions on the
//! workspace: opening, stepping, live step status, and launching the chosen
//! preferred agent.

use super::Workspace;
use crate::language::messages::{refusals, sidebar, words};
use crate::language::{Message, Said, Theirs};
use crate::model::agent_picker::AgentPicker;
use crate::model::catalog::Entry;
use crate::model::layout_card::Asked;
use crate::model::machines::MachineId;
use crate::model::quick_start::{QuickStart, Step};
use yori_client::Pinned;

impl Workspace {
    /// Open (or restart) the quick start guide in the current window: ensures
    /// the full sidebar is visible and This machine is expanded so the
    /// anchored targets are on screen. Does not re-arm auto-open on launch.
    pub fn open_quick_start(&mut self) {
        self.win_mut().sidebar_visible = true;
        let local = self.machines.local_id().clone();
        self.machines.collapsed.remove(&local);
        let mut guide = QuickStart::new();
        guide.selected_agent = self.default_quick_start_agent();
        self.win_mut().quick_start = Some(guide);
    }

    /// Dismiss the quick start guide in the current window and clear
    /// `quick_start_pending` so future launches do not reopen it.
    pub fn close_quick_start(&mut self) {
        self.win_mut().quick_start = None;
        if self.quick_start_pending {
            self.quick_start_pending = false;
            self.layout_changed = true;
        }
    }

    /// Advance the quick start guide to the next step; ensures the full
    /// sidebar is visible and This machine is unfolded for steps 2–5.
    pub fn quick_start_next(&mut self) {
        let Some(step) = self.win().quick_start.as_ref().and_then(|q| q.step.next()) else {
            return;
        };
        if step != Step::Connect {
            self.win_mut().sidebar_visible = true;
            let local = self.machines.local_id().clone();
            self.machines.collapsed.remove(&local);
        }
        let default_agent = (step == Step::QuickAgent).then(|| self.default_quick_start_agent()).flatten();
        if let Some(q) = self.win_mut().quick_start.as_mut() {
            q.step = step;
            if q.selected_agent.is_none() {
                q.selected_agent = default_agent;
            }
        }
    }

    /// Move the quick start guide back one step.
    pub fn quick_start_prev(&mut self) {
        if let Some(q) = self.win_mut().quick_start.as_mut() {
            q.prev();
        }
    }

    /// Select catalog agent `id` on Step 5 of the quick start guide.
    pub fn quick_start_select_agent(&mut self, id: String) {
        if let Some(q) = self.win_mut().quick_start.as_mut() {
            q.selected_agent = Some(id);
        }
    }

    /// Show This machine's folder tree from the quick start guide (no-op if
    /// already shown).
    pub fn quick_start_show_folders(&mut self) {
        self.win_mut().sidebar_visible = true;
        let local = self.machines.local_id().clone();
        self.machines.collapsed.remove(&local);
        if !self.folders_shown(&local) {
            let _ = self.run(crate::model::commands::Command::ToggleFolders, &[local.to_string()]);
        }
    }

    /// Catalog agents installed on `machine`, in catalog order.
    pub fn installed_agents_on(&self, machine: &MachineId) -> Vec<&Entry> {
        let Some(installed) = self.installs.of(machine) else {
            return Vec::new();
        };
        self.catalog.agents().filter(|e| installed.has(e)).collect()
    }

    /// The catalog agent currently selected in the quick start guide (chosen
    /// explicitly, else the favourite agent if installed, else the first
    /// installed agent on This machine).
    pub fn quick_start_selected_agent(&self) -> Option<&Entry> {
        let local = self.machines.local_id();
        let installed = self.installed_agents_on(local);
        let picked =
            self.win().quick_start.as_ref().and_then(|q| q.selected_agent.as_deref()).or(self.agent.as_deref());
        picked.and_then(|id| installed.iter().copied().find(|e| e.id == id)).or_else(|| installed.first().copied())
    }

    /// Default selected agent id when entering Step 5.
    fn default_quick_start_agent(&self) -> Option<String> {
        let local = self.machines.local_id();
        let installed = self.installed_agents_on(local);
        self.agent
            .as_deref()
            .and_then(|id| installed.iter().find(|e| e.id == id))
            .or_else(|| installed.first())
            .map(|e| e.id.clone())
    }

    /// Start the agent chosen in the quick start guide: records it as the
    /// favourite agent in memory, marks `preferred_agent_asked`, starts it in
    /// This machine's first pin (or a new session in home if unpinned), closes
    /// the guide, and returns the agent id for the window to persist to
    /// `settings.toml`.
    pub fn finish_quick_start_agent(&mut self) -> Result<String, Said> {
        let local = self.machines.local_id().clone();
        let Some(entry) = self.quick_start_selected_agent().cloned() else {
            return Err(refusals::no_agent_installed(words::this_machine()).into());
        };
        let run = self.agent_run(&entry, &local)?;
        let first_pin = self.first_local_pin();
        match first_pin {
            Some(folder) => self.new_tab_running_in(&local, &folder, run)?,
            None => {
                self.new_session_on(local.clone(), run)?;
            }
        }
        self.started_agent(&local, &entry.id);
        self.agent = Some(entry.id.clone());
        self.preferred_agent_asked = true;
        self.layout_changed = true;
        self.close_quick_start();
        Ok(entry.id)
    }

    /// Live completion status for each step of the quick start guide.
    pub fn quick_start_step_done(&self, step: Step) -> bool {
        let local = self.machines.local_id();
        match step {
            Step::Connect => self.machines.owned().count() > 1,
            Step::Folders => self.folders_shown(local),
            Step::Pins => !self.shown_pins(local).is_empty(),
            Step::Groups => self.shown_pins(local).iter().any(|p| matches!(p, Pinned::Group(_))),
            Step::QuickActions => self.quick_actions_shown(),
            Step::QuickAgent => self.agent.is_some(),
        }
    }

    /// The first pin's folder on This machine, if any.
    fn first_local_pin(&self) -> Option<std::path::PathBuf> {
        let local = self.machines.local_id();
        self.shown_pins(local).into_iter().find_map(|item| match item {
            Pinned::Pin(p) => Some(p.folder),
            Pinned::Group(g) => g.pins.into_iter().next().map(|p| p.folder),
        })
    }

    /// Whether clicking a pin's quick agent button on `machine` should ask
    /// the user to pick their preferred agent first: true when no favourite
    /// agent is set, the user hasn't been asked yet, and two or more catalog
    /// agents are installed on `machine`.
    pub fn needs_preferred_agent(&self, machine: &MachineId) -> bool {
        self.agent.is_none() && !self.preferred_agent_asked && self.installed_agents_on(machine).len() > 1
    }

    /// Tooltip for a pin's quick agent button, saying it will ask for a
    /// preferred agent on first use when [`Workspace::needs_preferred_agent`]
    /// is true.
    pub fn pin_agent_button_tip(&self, machine: &MachineId, entry: &Entry, pin: &str, on: &str) -> Message {
        if self.needs_preferred_agent(machine) {
            return sidebar::choose_agent_for(Theirs::name(pin), Theirs::name(on));
        }
        self.pin_agent_tip(entry, pin, on)
    }

    /// Open the preferred agent picker for `folder` on `machine`.
    pub fn open_agent_picker(&mut self, machine: &MachineId, folder: std::path::PathBuf) -> Result<(), Said> {
        self.place_for(Asked::agent())?;
        let pin_name = crate::model::files::pin_name(&folder);
        let machine_name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        self.win_mut().person_card = None;
        self.win_mut().agent_picker = Some(AgentPicker::new(machine.clone(), folder, pin_name, machine_name));
        Ok(())
    }

    /// Close the preferred agent picker without starting anything.
    pub fn close_agent_picker(&mut self) {
        self.win_mut().agent_picker = None;
    }

    /// Move the preferred agent picker's highlighted row by `delta`.
    pub fn step_agent_picker(&mut self, delta: isize) {
        let Some(machine) = self.win().agent_picker.as_ref().map(|p| p.machine.clone()) else {
            return;
        };
        let count = self.installed_agents_on(&machine).len();
        if let Some(picker) = self.win_mut().agent_picker.as_mut() {
            picker.step(delta, count);
        }
    }

    /// Pick the `index`-th installed agent (or the highlighted row when
    /// `None`) in the open preferred agent picker: records it as the
    /// favourite agent, marks `preferred_agent_asked`, closes the picker,
    /// starts it in that folder, and returns the agent id to persist to
    /// `settings.toml`.
    pub fn pick_preferred_agent(&mut self, index: Option<usize>) -> Result<String, Said> {
        let Some(picker) = self.win_mut().agent_picker.take() else {
            return Err(refusals::agent_picker_closed().into());
        };
        let pick = index.unwrap_or(picker.selected);
        let entry = self
            .installed_agents_on(&picker.machine)
            .get(pick)
            .copied()
            .cloned()
            .ok_or_else(refusals::agent_not_offered)?;
        self.agent = Some(entry.id.clone());
        self.preferred_agent_asked = true;
        self.layout_changed = true;
        self.start_favourite_agent_in(&picker.machine, &picker.folder)?;
        Ok(entry.id)
    }

    /// Dismiss the preferred agent picker by opting into automatic most-used
    /// selection, and start the most-used agent in that folder.
    pub fn pick_most_used_agent(&mut self) -> Result<(), Said> {
        let Some(picker) = self.win_mut().agent_picker.take() else {
            return Err(refusals::agent_picker_closed().into());
        };
        self.preferred_agent_asked = true;
        self.layout_changed = true;
        self.start_favourite_agent_in(&picker.machine, &picker.folder)
    }

    /// Start the favourite or most-used agent on `machine` in `folder`.
    pub(super) fn start_favourite_agent_in(
        &mut self,
        machine: &MachineId,
        folder: &std::path::Path,
    ) -> Result<(), Said> {
        let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        let Some(entry) = self.pin_agent(machine).cloned() else {
            return Err(refusals::no_agent_installed(Theirs::name(name)).into());
        };
        let run = self.agent_run(&entry, machine)?;
        self.new_tab_running_in(machine, folder, run)?;
        self.started_agent(machine, &entry.id);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
