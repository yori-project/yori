//! Renaming an entry of the sidebar and moving it into another folder: what is
//! refused before it is asked, and what is drawn and open of it afterwards.

use super::super::Workspace;
use super::super::effect::Effect;
use super::entry_path::{join_tree_path, parent_tree_path, validate_entry_name};
use super::ops::{FileOpEffect, RenameAsk};
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use crate::model::files::{InTree, resolve};
use crate::model::machines::MachineId;
use std::path::{Path, PathBuf};

impl Workspace {
    /// Ask the daemon to call `from` `new_name` in the folder it is in: the
    /// operation, for its answer, or none when that is its name already.
    pub fn rename_entry(
        &mut self,
        machine: &MachineId,
        from: &str,
        new_name: &str,
        is_folder: bool,
    ) -> Result<Option<u64>, Said> {
        if new_name == entry_name(from) {
            return Ok(None);
        }
        let name = validate_entry_name(new_name)?;
        let to = join_tree_path(&parent_tree_path(from), name);
        if to == from {
            return Ok(None);
        }
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        Ok(Some(self.ask_rename(machine, from, to, is_folder)))
    }

    /// Move the entry `at` into the folder `to` (a machine, and a path as its
    /// sidebar draws it), unless it is there already.
    pub fn move_entry_into(&mut self, at: &InTree, is_folder: bool, to: (&MachineId, &str)) -> Result<(), Said> {
        if let Some(why) = self.refuses_move(at, is_folder, to) {
            return Err(why);
        }
        if !self.is_in_folder(at, to) {
            let to = join_tree_path(to.1, entry_name(&at.path));
            self.ask_rename(&at.machine, &at.path, to, is_folder);
        }
        Ok(())
    }

    /// Why the entry `at` can't be moved into the folder `to`.
    pub fn refuses_move(&self, at: &InTree, is_folder: bool, to: (&MachineId, &str)) -> Option<Said> {
        if *to.0 != at.machine {
            return Some(files::move_same_machine().into());
        }
        if let Some(why) = self.refuses_file_ops(to.0) {
            return Some(why);
        }
        let into_itself =
            is_folder && self.folder_there(to.0, to.1).starts_with(self.entry_there(&at.machine, &at.path));
        into_itself.then(|| files::move_into_itself(Theirs::name(entry_name(&at.path))).into())
    }

    /// Whether the entry `at` is right in the folder `to` already.
    pub fn is_in_folder(&self, at: &InTree, to: (&MachineId, &str)) -> bool {
        *to.0 == at.machine
            && self.folder_there(&at.machine, &parent_tree_path(&at.path)) == self.folder_there(to.0, to.1)
    }

    /// Where the folder `path` is on `machine`, as far as its symlinks are
    /// known: one folder reached two ways is one path.
    pub(super) fn folder_there(&self, machine: &MachineId, path: &str) -> PathBuf {
        resolve(&self.full_path(machine, path), &self.aliases(machine))
    }

    /// Where the entry `path` itself is on `machine`: a symlink is renamed,
    /// moved and deleted, and never what it leads to.
    pub(super) fn entry_there(&self, machine: &MachineId, path: &str) -> PathBuf {
        let full = self.full_path(machine, path);
        match (full.parent(), full.file_name()) {
            (Some(folder), Some(name)) => resolve(folder, &self.aliases(machine)).join(name),
            _ => full,
        }
    }

    fn ask_rename(&mut self, machine: &MachineId, from: &str, to: String, is_folder: bool) -> u64 {
        let op = self.files.new_file_op();
        let ask = RenameAsk { op, machine: machine.clone(), from: from.to_string(), to, is_folder };
        self.effects.push(Effect::FileOp(FileOpEffect::RenamePath(ask)));
        op
    }

    /// An entry was renamed or moved, to `now` as its machine resolved it:
    /// both folders are listed again, the folders expanded in it stay so, and
    /// its open files go on under their new names.
    pub(super) fn entry_renamed(&mut self, asked: &RenameAsk, now: &Path) {
        let RenameAsk { machine, from, to, is_folder, .. } = asked;
        let (was, was_file) = (self.entry_there(machine, from), self.full_path(machine, from));
        self.retarget_viewers(machine, |file| {
            let rest = file.strip_prefix(&was).or_else(|_| file.strip_prefix(&was_file)).ok()?;
            Some(if rest.as_os_str().is_empty() { now.to_path_buf() } else { now.join(rest) })
        });
        if *is_folder {
            for ask in self.files.renamed(machine, from, to) {
                self.ask(Some(ask));
            }
        }
        let (old_parent, new_parent) = (parent_tree_path(from), parent_tree_path(to));
        self.refresh_folder(machine, &old_parent);
        if new_parent != old_parent {
            self.refresh_folder(machine, &new_parent);
        }
    }

    /// Call each viewer's file on `machine` what `renamed` says it is now.
    fn retarget_viewers(&mut self, machine: &MachineId, renamed: impl Fn(&Path) -> Option<PathBuf>) {
        let home = self.files.trees.get(machine).and_then(|t| t.home.clone()).unwrap_or_default();
        for v in self.viewers.values_mut().filter(|v| &v.machine == machine) {
            let file = v.file.clone().unwrap_or_else(|| home.join(&v.path));
            if let Some(now) = renamed(&file) {
                v.rename(now.display().to_string(), now);
            }
        }
    }
}

fn entry_name(path: &str) -> &str {
    Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path)
}
