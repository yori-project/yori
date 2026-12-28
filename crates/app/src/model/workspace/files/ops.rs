//! Sidebar filesystem mutations (`file-ops`), external OS file drops, and
//! terminal file-path probes.

use super::super::Workspace;
use super::super::effect::Effect;
use super::super::prompt::{Asked, Prompt};
use super::entry_path::{join_tree_path, parent_tree_path, validate_entry_name};
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use crate::model::files::Purpose;
use crate::model::layout::PaneId;
use crate::model::link::{FileLocation, FilePathHit, resolve_candidates};
use crate::model::machines::MachineId;
use std::path::{Path, PathBuf};
use yori_client::PinId;

/// The most files and folders uploaded from one OS drop, whatever was dropped.
pub const MAX_DROP_ENTRIES: usize = 500;
/// The most bytes uploaded from one OS drop.
pub const MAX_DROP_BYTES: u64 = 256 << 20;

/// What a workspace asks the bridge to perform on a machine's filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOpEffect {
    /// Create an empty file exclusively at `path` and open it on success.
    CreateFile { op: u64, machine: MachineId, path: String, parent: String },
    /// Create a folder at `path` and expand it on success.
    CreateFolder { op: u64, machine: MachineId, path: String, parent: String, pin: Option<PinId> },
    /// Rename or move `from` to `to` without overwriting an existing entry.
    RenamePath(RenameAsk),
    /// Delete `path` (recursively when `is_folder`).
    DeletePath(DeleteAsk),
    /// Upload dropped local OS files/folders into `dest_folder` on `machine`.
    UploadDrop { machine: MachineId, dest_folder: String, sources: Vec<PathBuf> },
    /// Probe candidate paths from a terminal click and open the first existing file.
    ProbeTerminalFile {
        machine: MachineId,
        host_pane: PaneId,
        candidates: Vec<String>,
        display: String,
        at: FileLocation,
    },
}

/// An entry of a machine to rename or move, by its paths as the sidebar draws
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameAsk {
    /// Which operation, for its answer ([`FileOpNotice::op`]).
    pub op: u64,
    /// The machine.
    pub machine: MachineId,
    /// What it is called now.
    pub from: String,
    /// What it is to be called.
    pub to: String,
    /// Whether it is a folder.
    pub is_folder: bool,
}

/// An entry of a machine to delete, by its path as the sidebar draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteAsk {
    /// The machine.
    pub machine: MachineId,
    /// The entry.
    pub path: String,
    /// The folder it is in.
    pub parent: String,
    /// Whether it is a folder.
    pub is_folder: bool,
}

impl FileOpEffect {
    /// The machine this effect targets.
    pub fn machine(&self) -> &MachineId {
        match self {
            FileOpEffect::CreateFile { machine, .. }
            | FileOpEffect::CreateFolder { machine, .. }
            | FileOpEffect::RenamePath(RenameAsk { machine, .. })
            | FileOpEffect::DeletePath(DeleteAsk { machine, .. })
            | FileOpEffect::UploadDrop { machine, .. }
            | FileOpEffect::ProbeTerminalFile { machine, .. } => machine,
        }
    }
}

/// What the bridge reports back to the workspace for a [`FileOpEffect`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOpNotice {
    /// `CreateFile` finished.
    CreatedFile { op: u64, machine: MachineId, parent: String, result: Result<String, FileOpError> },
    /// `CreateFolder` finished.
    CreatedFolder {
        op: u64,
        machine: MachineId,
        path: String,
        parent: String,
        pin: Option<PinId>,
        result: Result<(), FileOpError>,
    },
    /// `RenamePath` finished.
    RenamedPath { asked: RenameAsk, result: Result<String, FileOpError> },
    /// `DeletePath` finished.
    DeletedPath { asked: DeleteAsk, result: Result<(), FileOpError> },
    /// `UploadDrop` finished.
    UploadedDrop { machine: MachineId, dest_folder: String, outcome: DropOutcome },
    /// `ProbeTerminalFile` found a file or confirmed none of the candidates existed.
    ProbedTerminalFile { machine: MachineId, host_pane: PaneId, at: FileLocation, result: Result<String, Said> },
    /// Whether `machine`'s daemon supports `"file-ops"`.
    Capability { machine: MachineId, supported: bool },
}

impl FileOpNotice {
    /// The operation it answers, for the field it was typed in.
    pub fn op(&self) -> Option<u64> {
        match self {
            FileOpNotice::CreatedFile { op, .. } | FileOpNotice::CreatedFolder { op, .. } => Some(*op),
            FileOpNotice::RenamedPath { asked, .. } => Some(asked.op),
            _ => None,
        }
    }
}

/// What became of the items of one drop from the OS.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DropOutcome {
    /// How many files and folders were added.
    pub added: usize,
    /// Those left out because something there has their name.
    pub taken: Vec<String>,
    /// How many symlinks were left out: what they lead to isn't sent.
    pub links: usize,
    /// Those that couldn't be added, each with why.
    pub failed: Vec<(String, Said)>,
    /// Why nothing more was added, if the drop was stopped.
    pub stopped: Option<Said>,
}

impl DropOutcome {
    /// A drop that added nothing, and why.
    pub fn stopped(why: Said) -> DropOutcome {
        DropOutcome { stopped: Some(why), ..DropOutcome::default() }
    }

    /// What is said of it: what was added, then what wasn't.
    pub fn words(&self) -> Option<Said> {
        let mut said: Vec<Said> = Vec::new();
        if self.added > 0 {
            said.push(files::uploaded_files(self.added as u64).into());
        }
        if let Some(first) = self.taken.first() {
            let more = self.taken.len() as u64 - 1;
            let name = Theirs::name(first);
            said.push(if more == 0 { files::already_exists(name) } else { files::upload_taken(name, more) }.into());
        }
        if self.links > 0 {
            said.push(files::upload_links(self.links as u64).into());
        }
        if let Some((name, why)) = self.failed.first() {
            let more = self.failed.len() as u64 - 1;
            let name = Theirs::name(name);
            let why = why.clone();
            said.push(
                if more == 0 { files::upload_failed(name, why) } else { files::upload_failed_more(name, more, why) }
                    .into(),
            );
        }
        said.extend(self.stopped.clone());
        Said::line(said)
    }
}

/// Structured failure from a filesystem operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOpError {
    /// Whether the failure was a structured `AlreadyExists` refusal.
    pub already_exists: bool,
    /// Human-readable message for the user.
    pub message: Said,
}

impl Workspace {
    /// Whether `machine`'s daemon is known to advertise `"file-ops"`.
    pub fn supports_file_ops(&self, machine: &MachineId) -> bool {
        self.files.file_ops_machines.contains(machine)
    }

    /// Ask the daemon to create a new empty file `name` inside `parent` on
    /// `machine`: the operation, for its answer.
    pub fn create_file_in(&mut self, machine: &MachineId, parent: &str, name: &str) -> Result<u64, Said> {
        let name = validate_entry_name(name)?;
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        let path = join_tree_path(parent, name);
        let op = self.files.new_file_op();
        self.effects.push(Effect::FileOp(FileOpEffect::CreateFile {
            op,
            machine: machine.clone(),
            path,
            parent: parent.to_string(),
        }));
        Ok(op)
    }

    /// Ask the daemon to create a new folder `name` inside `parent` on
    /// `machine`: the operation, for its answer.
    pub fn create_folder_in(
        &mut self,
        machine: &MachineId,
        parent: &str,
        name: &str,
        pin: Option<PinId>,
    ) -> Result<u64, Said> {
        let name = validate_entry_name(name)?;
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        let path = join_tree_path(parent, name);
        let op = self.files.new_file_op();
        self.effects.push(Effect::FileOp(FileOpEffect::CreateFolder {
            op,
            machine: machine.clone(),
            path,
            parent: parent.to_string(),
            pin,
        }));
        Ok(op)
    }

    /// Open a confirmation prompt before deleting `path` on `machine`.
    pub fn ask_to_delete_entry(&mut self, machine: &MachineId, path: &str, is_folder: bool) {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path);
        let m_name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        let (text, confirm) = if is_folder {
            (files::delete_folder_question(Theirs::name(name), Theirs::name(m_name)), files::delete_folder())
        } else {
            (files::delete_file_question(Theirs::name(name), Theirs::name(m_name)), files::delete())
        };
        self.win_mut().prompt = Some(Prompt {
            text: text.into(),
            confirm: confirm.into(),
            dimmed: None,
            action: Asked::DeleteEntry { machine: machine.clone(), path: path.to_string(), is_folder },
            pane: None,
        });
    }

    /// Execute a confirmed entry deletion.
    pub(in super::super) fn run_delete_entry(&mut self, machine: MachineId, path: String, is_folder: bool) {
        let parent = parent_tree_path(&path);
        self.effects.push(Effect::FileOp(FileOpEffect::DeletePath(DeleteAsk { machine, path, parent, is_folder })));
    }

    /// Queue external OS file/folder drops into `dest_folder` on `machine`.
    pub fn upload_dropped_files(
        &mut self,
        machine: &MachineId,
        dest_folder: &str,
        sources: Vec<PathBuf>,
    ) -> Result<(), Said> {
        if sources.is_empty() {
            return Ok(());
        }
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        if !self.supports_file_ops(machine) {
            let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
            return Err(files::file_ops_update_needed(Theirs::name(name)).into());
        }
        self.effects.push(Effect::FileOp(FileOpEffect::UploadDrop {
            machine: machine.clone(),
            dest_folder: dest_folder.to_string(),
            sources,
        }));
        Ok(())
    }

    /// Ask the bridge to probe candidate paths clicked in `host_pane` and open
    /// the first existing file in Yori's file editor.
    pub fn probe_terminal_file(
        &mut self,
        machine: &MachineId,
        host_pane: PaneId,
        hit: &FilePathHit,
        candidates: Vec<String>,
    ) {
        if let Some(why) = self.refused_on(machine) {
            self.say(why);
            return;
        }
        self.effects.push(Effect::FileOp(FileOpEffect::ProbeTerminalFile {
            machine: machine.clone(),
            host_pane,
            candidates,
            display: hit.raw.clone(),
            at: hit.at,
        }));
    }

    /// Resolve and probe a file path clicked in terminal `pane` and open it in
    /// Yori's file editor (in a split beside the terminal, falling back to a tab).
    pub fn open_terminal_file_path(&mut self, pane: PaneId, hit: &FilePathHit) {
        let Some(p) = self.panes.get(&pane) else { return };
        let machine = p.machine.clone();
        let cwd = p.screen.cwd().or_else(|| p.folder.clone());
        let session_folder = p.session.as_ref().and_then(|sid| {
            self.machines
                .get(&machine)?
                .sessions
                .iter()
                .find(|s| &s.id == sid)?
                .terminals
                .iter()
                .find_map(|t| t.folder.as_ref().map(|f| f.display().to_string()))
        });
        let candidates = resolve_candidates(&hit.path, cwd.as_deref(), session_folder.as_deref());
        self.probe_terminal_file(&machine, pane, hit, candidates);
    }

    /// Refresh a single folder listing in the sidebar on `machine`.
    pub fn refresh_folder(&mut self, machine: &MachineId, folder: &str) {
        let ask = self.files.list(machine, folder, Purpose::Drawn);
        if let Some(ask) = ask {
            self.effects.push(Effect::ListFolder {
                machine: ask.machine,
                path: ask.path,
                asker: crate::model::files::Asker::Sidebar,
            });
        }
    }
}
