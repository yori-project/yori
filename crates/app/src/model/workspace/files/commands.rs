//! What the file commands do: the folder tree's, the pins', and the
//! viewer's. `Workspace::run` routes them and says their refusals.

use super::super::super::files as f;
use super::super::{Command, Workspace};
use super::tree_path;
use crate::model::machines::MachineId;
use yori_client::{PinEdit, PinId, PinItem};

/// The `i`th argument of `command`, or what it needs.
fn arg(command: Command, args: &[String], i: usize, what: &str) -> Result<String, String> {
    args.get(i).cloned().ok_or_else(|| format!("`{}` needs {what}", command.id()))
}

impl Workspace {
    /// The folder tree's commands.
    pub(in super::super) fn folder_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        let arg = |i: usize, what: &str| arg(command, args, i, what);
        match command {
            Command::ToggleFolders => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                self.toggle_folders(&id);
                Ok(())
            }
            Command::ToggleFolder => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                self.toggle_folder(&id, &tree_path(args.get(1).map(String::as_str).unwrap_or("")))
            }
            Command::ToggleHidden => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                let tree = self.files.tree(&id);
                tree.hidden = !tree.hidden;
                self.layout_changed = true;
                Ok(())
            }
            Command::RefreshFolders => {
                self.read_folders_again(false);
                Ok(())
            }
            Command::OpenFile => {
                let id = self.owned_machine(&arg(0, "a machine")?, "reads")?;
                self.open_file(&id, &tree_path(&arg(1, "a file's path")?))
            }
            Command::CopyPath => {
                let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
                let full = self.full_path(&id, &tree_path(&arg(1, "a path")?));
                self.copy_out = Some(full.display().to_string());
                Ok(())
            }
            Command::NewTerminalIn => self.new_terminal_in_command(args),
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// `folder.new-terminal <machine> <folder>`: a terminal tab there,
    /// once where that folder is is known.
    fn new_terminal_in_command(&mut self, args: &[String]) -> Result<(), String> {
        let arg = |i: usize, what: &str| arg(Command::NewTerminalIn, args, i, what);
        let id = self.owned_machine(&arg(0, "a machine")?, "browses")?;
        let full = self.full_path(&id, &tree_path(&arg(1, "a folder")?));
        if full.is_relative() {
            return Err("where that folder is isn't known yet: its machine's folders aren't listed".into());
        }
        self.new_terminal_in(&id, &full)
    }

    /// The folders button: `machine`'s folder tree shown or hidden.
    fn toggle_folders(&mut self, id: &MachineId) {
        if !self.files.toggled.remove(id) {
            self.files.toggled.insert(id.clone());
        }
        // Shown under a machine that's collapsed: it expands.
        if self.folders_shown(id) && self.machines.collapsed.remove(id) {
            self.keep_machines();
        }
        if self.folders_shown(id) {
            self.check_pins(id);
        }
        self.sync_tree(id);
        self.layout_changed = true;
    }

    /// A folder of `machine`'s tree (from home) expanded or collapsed.
    fn toggle_folder(&mut self, id: &MachineId, path: &str) -> Result<(), String> {
        if let Some(why) = self.refused_on(id) {
            return Err(why);
        }
        // Home itself is the folders button.
        if path.is_empty() {
            self.toggle_folders(id);
            return Ok(());
        }
        if !self.folders_shown(id) {
            self.files.toggled.insert(id.clone());
            self.layout_changed = true;
        }
        // Expanding one opens home too: the folders are shown.
        self.sync_tree(id);
        let ask = self.files.toggle(id, path);
        self.ask(ask);
        Ok(())
    }

    /// The pins' commands.
    pub(in super::super) fn pin_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        let arg = |i: usize, what: &str| arg(command, args, i, what);
        let id = self.owned_machine(&arg(0, "a machine")?, "pins")?;
        match command {
            Command::Pin => self.pin(&id, &tree_path(&arg(1, "a folder")?)),
            Command::Unpin => {
                let pin = self.pin_named(&id, &arg(1, "a pin's folder")?)?.id;
                self.edit_pins(&id, PinEdit::Unpin(PinItem::Pin(pin)))
            }
            Command::OpenPin => {
                let pin = self.pin_named(&id, &arg(1, "a pin's folder")?)?;
                self.open_pin(&id, pin.id)
            }
            Command::GroupPin => {
                let pin = self.pin_named(&id, &arg(1, "the pin dragged")?)?.id;
                let onto = self.pin_named(&id, &arg(2, "the pin it's dropped on")?)?.id;
                self.drop_pin(&id, pin, PinItem::Pin(onto))
            }
            Command::UngroupPin => {
                let pin = self.pin_named(&id, &arg(1, "a pin's folder")?)?.id;
                self.ungroup(&id, pin)
            }
            Command::RenameGroup => {
                let pin = self.pin_named(&id, &arg(1, "a pin's folder in the group")?)?.id;
                self.rename_group_command(&id, pin, args.get(2..).unwrap_or_default())
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// `pin.rename-group`: the group `pin` is in renamed to the words
    /// `name`.
    fn rename_group_command(&mut self, id: &MachineId, pin: PinId, name: &[String]) -> Result<(), String> {
        let name = name.join(" ");
        if name.is_empty() {
            return Err("`pin.rename-group` needs the group's new name".into());
        }
        let shown = self.shown_pins(id);
        let Some(group) = f::group_of(&shown, pin).map(|g| g.id) else {
            return Err("that pin isn't in a group".into());
        };
        self.rename_group(id, group, &name)
    }

    /// The viewer's commands.
    pub(in super::super) fn viewer_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        let (pane, machine) = self.shown_viewer().map(|(p, v)| (p, v.machine.clone())).ok_or("no file is shown")?;
        match command {
            Command::ViewerFind => {
                let query = args.join(" ");
                if let Some(v) = self.viewers.get_mut(&pane) {
                    v.search(&query);
                }
            }
            Command::ViewerFindNext => {
                if let Some(v) = self.viewers.get_mut(&pane) {
                    v.next_match(if args.first().map(String::as_str) == Some("previous") { -1 } else { 1 });
                }
            }
            Command::ViewerReload => {
                // Its machine was forgotten: nothing is read there.
                if let Some(why) = self.removed(&machine) {
                    return Err(why);
                }
                self.read_viewer(pane);
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
        Ok(())
    }
}
