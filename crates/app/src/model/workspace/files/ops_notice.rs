//! Handling `FileOpNotice` results in `Workspace`: refreshing sidebar folders,
//! opening newly created files, retargeting open viewers on rename, closing
//! clean viewers (and marking dirty viewers conflicted) on delete, and opening
//! terminal-clicked files in a focused split.

use super::super::super::layout::PaneId;
use super::super::super::machines::MachineId;
use super::super::Workspace;
use super::super::agent_tools::{Focus, Origin, RequestedBy};
use super::ops::{DeleteAsk, FileOpError, FileOpNotice, RenameAsk};
use crate::language::Said;
use crate::language::messages::files;
use crate::model::files::InTree;
use crate::model::link::FileLocation;
use yori_client::{OpenFile, OpenPlacement};

impl Workspace {
    /// Handle a [`FileOpNotice`] from the bridge. Returns an inline error if a
    /// creation or rename failed so the UI can keep its inline field open.
    pub fn on_file_op(&mut self, notice: FileOpNotice) -> Option<FileOpError> {
        match notice {
            FileOpNotice::Capability { machine, supported } => {
                if supported {
                    self.files.file_ops_machines.insert(machine);
                } else {
                    self.files.file_ops_machines.remove(&machine);
                }
                None
            }
            FileOpNotice::CreatedFile { machine, parent, result, .. } => {
                self.on_created_file(&machine, &parent, result)
            }
            FileOpNotice::CreatedFolder { machine, path, parent, pin, result, .. } => {
                self.on_created_folder(InTree { machine, pin, path }, &parent, result)
            }
            FileOpNotice::RenamedPath { asked, result } => self.on_renamed_path(&asked, result),
            FileOpNotice::DeletedPath { asked, result } => {
                self.on_deleted_path(&asked, result);
                None
            }
            FileOpNotice::UploadedDrop { machine, dest_folder, outcome } => {
                self.refresh_folder(&machine, &dest_folder);
                if let Some(words) = outcome.words() {
                    self.say(words);
                }
                None
            }
            FileOpNotice::ProbedTerminalFile { machine, host_pane, at, result } => {
                self.on_probed_terminal_file(&machine, host_pane, at, result);
                None
            }
        }
    }

    fn on_created_file(
        &mut self,
        machine: &MachineId,
        parent: &str,
        result: Result<String, FileOpError>,
    ) -> Option<FileOpError> {
        match result {
            Ok(path) => {
                self.refresh_folder(machine, parent);
                let _ = self.open_file(machine, &path);
                None
            }
            Err(err) => {
                self.say(err.message.clone());
                Some(err)
            }
        }
    }

    fn on_created_folder(
        &mut self,
        made: InTree,
        parent: &str,
        result: Result<(), FileOpError>,
    ) -> Option<FileOpError> {
        match result {
            Ok(()) => {
                self.refresh_folder(&made.machine, parent);
                self.show_in_folder(&made.machine, made.pin, &made.path);
                None
            }
            Err(err) => {
                self.say(err.message.clone());
                Some(err)
            }
        }
    }

    fn on_renamed_path(&mut self, asked: &RenameAsk, result: Result<String, FileOpError>) -> Option<FileOpError> {
        match result {
            Ok(now) => {
                self.entry_renamed(asked, &self.full_path(&asked.machine, &now));
                None
            }
            Err(err) => {
                self.say(err.message.clone());
                Some(err)
            }
        }
    }

    fn on_deleted_path(&mut self, asked: &DeleteAsk, result: Result<(), FileOpError>) {
        let DeleteAsk { machine, path, parent, is_folder } = asked;
        match result {
            Ok(()) => {
                self.handle_viewers_on_delete(machine, path);
                if *is_folder {
                    self.files.deleted(machine, path);
                    self.unpin_deleted_folder(machine, path);
                }
                self.refresh_folder(machine, parent);
            }
            Err(err) => self.say(err.message),
        }
    }

    /// Unpin any pinned folder on `machine` whose directory was just deleted
    /// (or lives inside the deleted directory).
    fn unpin_deleted_folder(&mut self, machine: &MachineId, path: &str) {
        let deleted = self.full_path(machine, path);
        let pinned = self.shown_pins(machine);
        let matching: Vec<yori_client::PinId> = crate::model::files::all_pins(&pinned)
            .into_iter()
            .filter(|(pin, _)| {
                let pin_full = self.full_path(machine, &pin.folder.display().to_string());
                pin_full == deleted || pin_full.starts_with(&deleted)
            })
            .map(|(pin, _)| pin.id)
            .collect();
        for pin_id in matching {
            if let Err(why) = self.edit_pins(machine, yori_client::PinEdit::Unpin(yori_client::PinItem::Pin(pin_id))) {
                self.say(why);
            }
        }
    }

    fn on_probed_terminal_file(
        &mut self,
        machine: &MachineId,
        host_pane: PaneId,
        at: FileLocation,
        result: Result<String, Said>,
    ) {
        match result {
            Ok(path) => {
                let place = self.place_of_pane(host_pane).cloned();
                let FileLocation { line, end_line, column } = at;
                let file =
                    OpenFile { path, line, end_line, column, placement: OpenPlacement::Split, focus: Some(true) };
                let origin =
                    Origin { requested_by: RequestedBy::Person, place, host: Some(host_pane), focus: Focus::User };
                if let Err(why) = self.present_file(machine, file, origin) {
                    self.say(why);
                }
            }
            Err(why) => self.say(why),
        }
    }

    /// The entry at `path` is gone: a viewer of it, or of a file in it, closes,
    /// unless it has edits to lose.
    fn handle_viewers_on_delete(&mut self, machine: &MachineId, path: &str) {
        let (gone, gone_file) = (self.entry_there(machine, path), self.full_path(machine, path));
        let mut to_close = Vec::new();
        for pane in self.viewers.keys().copied().collect::<Vec<_>>() {
            let v = &self.viewers[&pane];
            if &v.machine != machine {
                continue;
            }
            let file = v.file.clone().unwrap_or_else(|| self.full_path(machine, &v.path));
            if !file.starts_with(&gone) && !file.starts_with(&gone_file) {
                continue;
            }
            match self.viewers.get_mut(&pane) {
                Some(v) if v.has_pending_edits() => v.conflict = Some(files::changed_on_disk().into()),
                _ => to_close.push(pane),
            }
        }
        for pane in to_close {
            self.close_viewer(pane);
        }
    }
}
