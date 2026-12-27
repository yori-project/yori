//! File requests from commands, Jump anywhere and the daemon share one placement decision.
use super::super::agent_tools::{Focus, Origin};
use super::{MachineId, PaneId, Said, Theirs, Workspace, refusals};
use crate::model::viewer::{Cursor, MAX_VIEWERS, ReadMode, Viewer};
use yori_client::{OpenFile, OpenPlacement};

impl Workspace {
    /// Open or revisit a file from the user's current session.
    pub fn open_file(&mut self, machine: &MachineId, path: &str) -> Result<(), Said> {
        self.user_file(machine, OpenFile { path: path.into(), placement: OpenPlacement::Tab, ..Default::default() })
    }

    pub(super) fn user_file(&mut self, machine: &MachineId, file: OpenFile) -> Result<(), Said> {
        let focused = self.layout.focused();
        let place = focused
            .and_then(|p| self.place_of_pane(p).cloned().or_else(|| self.viewers.get(&p)?.place.clone()))
            .filter(|p| &p.machine == machine);
        let host = focused.filter(|p| self.panes.get(p).is_some_and(|t| &t.machine == machine));
        let background =
            file.focus == Some(false) || (file.placement == OpenPlacement::Split && self.zoomed_pane().is_some());
        let focus = if background { Focus::Background } else { Focus::User };
        self.present_file(machine, file, Origin { place, host, focus })
    }

    pub(in super::super) fn present_file(
        &mut self,
        machine: &MachineId,
        file: OpenFile,
        origin: Origin,
    ) -> Result<(), Said> {
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        if file.path.is_empty() {
            return Err(refusals::is_a_folder().into());
        }
        let existing = self.viewer_for(machine, &file.path);
        let (pane, cursor) = match existing {
            Some(pane) => (pane, self.cursor_for(pane, origin.focus)),
            None => (self.create_viewer(machine, &file, &origin)?, Cursor::Move),
        };
        let viewer = self.viewers.get_mut(&pane).expect("viewer just found or created");
        viewer.request_location(&file, cursor);
        if viewer.reading {
            viewer.read_again.get_or_insert(ReadMode::Refresh);
        } else if existing.is_none() || viewer.rereads() {
            self.read_viewer(pane);
        } else {
            viewer.apply_location();
        }
        self.present_pane(pane, origin.focus);
        self.refresh_visible(Some(pane));
        Ok(())
    }

    fn cursor_for(&self, pane: PaneId, focus: Focus) -> Cursor {
        if focus != Focus::User && self.pane_active(pane) {
            Cursor::Keep
        } else if self.may_focus(pane, focus) {
            Cursor::Move
        } else {
            Cursor::IfUnfocused
        }
    }

    fn viewer_for(&self, machine: &MachineId, path: &str) -> Option<PaneId> {
        self.viewers
            .iter()
            .find(|(_, v)| {
                let matches = |candidate| self.same_file(&v.machine, candidate, (machine, path));
                matches(&v.path) || v.file.as_ref().and_then(|p| p.to_str()).is_some_and(matches)
            })
            .map(|(pane, _)| *pane)
    }

    fn create_viewer(&mut self, machine: &MachineId, file: &OpenFile, origin: &Origin) -> Result<PaneId, Said> {
        let pane = self.layout.new_pane_id();
        let split = origin
            .host
            .filter(|_| file.placement != OpenPlacement::Tab)
            .filter(|host| self.place_of_pane(*host) == origin.place.as_ref())
            .and_then(|host| self.split_host(host, pane).map(|key| (host, key)));
        if split.is_none() {
            self.room_for_a_tab()?;
        }
        let replacing = split
            .as_ref()
            .and_then(|(_, key)| self.presentation.splits.get(key))
            .is_some_and(|s| !self.protected_split(s.viewer_pane));
        if !replacing && self.viewers.len() >= MAX_VIEWERS {
            self.evict_hidden()?;
        }
        self.viewers.insert(pane, Viewer::new(machine.clone(), file.path.clone(), origin.place.clone()));
        if let Some((host, key)) = split {
            self.attach_viewer(key, host, pane);
        } else {
            let tab = self.tab_for_origin(origin);
            self.viewer_tabs.push((tab, pane));
        }
        self.rebuild();
        Ok(pane)
    }

    fn evict_hidden(&mut self) -> Result<(), Said> {
        let shown = self.shown_panes();
        let oldest = self
            .viewers
            .iter()
            .filter(|(p, v)| !v.has_pending_edits() && !shown.contains(p))
            .min_by_key(|(_, v)| v.shown_at)
            .map(|(p, _)| *p);
        let pane = oldest.ok_or_else(|| refusals::too_many_tabs(Theirs::number(MAX_VIEWERS)))?;
        self.close_viewer(pane);
        Ok(())
    }
}
