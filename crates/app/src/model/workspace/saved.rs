//! What `window-state.json` keeps of the workspace: this device's own window, strip
//! and files, never a session's tabs.

use super::super::layout::WindowId;
use super::super::persist::{Saved, SavedWindow, VERSION};
use super::Workspace;
use yori_proto::keeping::{OrUnknown, OtherKeys};

impl Workspace {
    /// What `window-state.json` keeps of this window: this device's own,
    /// never a session's tabs, which come back from each machine's
    /// structure.
    pub fn saved(&self) -> Saved {
        let (groups, hidden, selected, focus) = self.saved_strip();
        // Part 1's tabs not moved yet stay until they are.
        let (tabs, active) = self.before.clone().unwrap_or_default();
        // Format 2's window is the front one.
        let front = self.layout.recent().first().and_then(|w| self.view_of(*w)).unwrap_or_else(|| self.win());
        let mut saved = Saved {
            version: if tabs.is_empty() { VERSION } else { super::super::persist::PART_1 },
            required: Vec::new(),
            window: SavedWindow {
                width: front.window.0,
                height: front.window.1,
                x: front.window_position.map(|p| p.0),
                y: front.window_position.map(|p| p.1),
                sidebar_width: front.sidebar_width,
                sidebar_visible: front.sidebar_visible,
                star: self.machines.star.as_ref().map(|m| m.as_str().to_string()),
                machine_order: self.machines.order.iter().map(|m| m.as_str().to_string()).collect(),
                collapsed: self.machines.collapsed.iter().map(|m| m.as_str().to_string()).collect(),
                known_machines: self.machines.known.iter().map(|m| m.as_str().to_string()).collect(),
                agent_starts: self
                    .agent_starts
                    .iter()
                    .map(|(m, counts)| (m.as_str().to_string(), counts.clone()))
                    .collect(),
                diff_layout: (self.diff_layout != super::super::changes::DiffLayout::Unified)
                    .then_some(OrUnknown::Known(self.diff_layout)),
                agents_order: (self.agents_view.order != super::super::agents_view::Order::Urgency)
                    .then_some(OrUnknown::Known(self.agents_view.order)),
                agents_mine_only: self.agents_view.mine_only,
                quick_start_pending: self.quick_start_pending,
                preferred_agent_asked: self.preferred_agent_asked,
                warned_layouts: self.layouts.warned.clone(),
                low_contrast: self.layouts.low_contrast.clone(),
                setup_shown: self.machine_settings.setup.shown.clone(),
                sandbox_visibility: self
                    .sandbox
                    .visibility_explicit
                    .then_some(OrUnknown::Known(self.sandbox.visibility)),
                sandbox_id: self
                    .sandbox
                    .verified_id
                    .as_ref()
                    .map(|id| id.as_str().to_string())
                    .or_else(|| self.sandbox.id_authoritative.then(String::new)),
                other: OtherKeys::default(),
            },
            groups,
            hidden,
            selected,
            focus,
            tabs,
            active,
            files: self.saved_files(),
            layouts: self.saved_layouts(),
            windows: self.saved_windows(),
            browsers: self.saved_browsers(),
            closing: self.saved_closes(),
            other: OtherKeys::default(),
        };
        // A window without tabs is there at the next launch only if it is
        // meant to be: one whose tabs aren't kept (settings), or that only a
        // panel holds open, isn't saved.
        saved.drop_windows_without_tabs(|id| WindowId::parse(id).is_some_and(|w| self.stays_without_tabs(w)));
        saved
    }

    /// What `window-state.json` keeps of files: this device's own.
    fn saved_files(&self) -> super::super::persist::SavedFiles {
        use super::super::persist::{SavedFiles, SavedGroup, SavedViewer};
        // Not a forgotten machine's: they aren't restored.
        let viewers = self
            .viewer_tabs
            .iter()
            .filter_map(|(t, p)| Some((*t, self.viewers.get(p)?)))
            .filter(|(_, v)| !self.forgotten.contains_key(&v.machine))
            .map(|(t, v)| SavedViewer {
                machine: v.machine.as_str().to_string(),
                path: v.path.clone(),
                session: v.place.as_ref().map(|p| p.session.as_str().to_string()),
                // The window it was in.
                window: self.layout.window_of(t).map(|w| w.to_string()),
                other: OtherKeys::default(),
            })
            .collect();
        let folder_homes = self
            .files
            .default_homes
            .iter()
            .filter(|(m, p)| !p.is_empty() && !self.forgotten.contains_key(*m))
            .map(|(m, p)| (m.as_str().to_string(), p.clone()))
            .collect();
        SavedFiles {
            folders: self.files.toggled.iter().map(|m| m.as_str().to_string()).collect(),
            hidden: self.files.trees.iter().filter(|(_, t)| t.hidden).map(|(m, _)| m.as_str().to_string()).collect(),
            collapsed: self
                .files
                .collapsed
                .iter()
                .map(|(m, g)| SavedGroup {
                    machine: m.as_str().to_string(),
                    group: g.to_string(),
                    other: OtherKeys::default(),
                })
                .collect(),
            viewers,
            folder_homes,
            other: OtherKeys::default(),
        }
    }
}

#[cfg(test)]
mod tests;
