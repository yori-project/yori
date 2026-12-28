//! What the file commands do: the folder tree's, the pins', and the
//! viewer's. `Workspace::run` routes them and says their refusals.

use super::super::super::files as f;
use super::super::{Command, Workspace};
use super::tree_path;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::machines::MachineId;
use yori_client::{OpenFile, OpenPlacement, PinEdit, PinId, PinItem};

/// The `i`th argument of `command`, or how the command is used.
fn arg(command: Command, args: &[String], i: usize) -> Result<String, Said> {
    args.get(i).cloned().ok_or_else(|| usage(command))
}

/// How `command` is used.
fn usage(command: Command) -> Said {
    let takes = match command {
        Command::ToggleFolder => "<machine> [folder] [pin]",
        Command::OpenFile => "<machine> <file> [line[-end_line]] [--split|--tab] [--background]",
        Command::CopyPath => "<machine> <path>",
        Command::NewTerminalIn | Command::Pin => "<machine> <folder>",
        Command::GroupPin => "<machine> <pin> <onto>",
        Command::RenameGroup => "<machine> <pin> <name>",
        Command::Unpin | Command::OpenPin | Command::PinFiles | Command::UngroupPin => "<machine> <pin>",
        _ => "<machine>",
    };
    refusals::usage(Theirs::code(format!("{} {takes}", command.id()))).into()
}

impl Workspace {
    /// The folder tree's commands.
    pub(in super::super) fn folder_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        if command == Command::RefreshFolders {
            self.read_folders_again(false);
            return Ok(());
        }
        let id = self.owned_machine(&arg(command, args, 0)?)?;
        match command {
            Command::ToggleFolders => self.toggle_folders(&id),
            Command::ToggleFolder => return self.toggle_folder_command(&id, args),
            Command::ToggleHidden => {
                let tree = self.files.tree(&id);
                tree.hidden = !tree.hidden;
                self.layout_changed = true;
            }
            Command::OpenFile | Command::CopyPath | Command::NewTerminalIn => {
                return self.path_command(command, &id, args);
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
        Ok(())
    }

    fn path_command(&mut self, command: Command, id: &MachineId, args: &[String]) -> Result<(), Said> {
        let path = tree_path(&arg(command, args, 1)?);
        match command {
            Command::OpenFile => {
                let file = file_options(path, &args[2..]).ok_or_else(|| usage(command))?;
                self.user_file(id, file)
            }
            Command::CopyPath => {
                self.copy_out = Some(self.full_path(id, &path).display().to_string());
                Ok(())
            }
            Command::NewTerminalIn => {
                let full = self.full_path(id, &path);
                if full.is_relative() {
                    return Err(refusals::folder_unknown().into());
                }
                self.new_terminal_in(id, &full)
            }
            other => unreachable!("`{}` needs no path", other.id()),
        }
    }

    /// `folder.toggle <machine> [path] [pin]`: a folder of the machine's
    /// folder tree, or, given a pin (by its folder or name), of that
    /// pin's tree.
    fn toggle_folder_command(&mut self, id: &MachineId, args: &[String]) -> Result<(), Said> {
        let path = tree_path(args.get(1).map(String::as_str).unwrap_or(""));
        match args.get(2) {
            Some(pin) => {
                let pin = self.pin_named(id, pin)?.id;
                self.toggle_pin_folder(id, pin, &path)
            }
            None => self.toggle_folder(id, &path),
        }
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
    pub(super) fn toggle_folder(&mut self, id: &MachineId, path: &str) -> Result<(), Said> {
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
        let ask = self.files.toggle(id, f::Top::Home, path);
        self.ask(ask);
        Ok(())
    }

    /// The pins' commands.
    pub(in super::super) fn pin_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        let arg = |i: usize| arg(command, args, i);
        let id = self.owned_machine(&arg(0)?)?;
        match command {
            Command::Pin => self.pin(&id, &tree_path(&arg(1)?)),
            Command::GroupPin => {
                let pin = self.pin_named(&id, &arg(1)?)?.id;
                let onto = self.pin_named(&id, &arg(2)?)?.id;
                self.drop_pin(&id, pin, PinItem::Pin(onto))
            }
            Command::RenameGroup => {
                let pin = self.pin_named(&id, &arg(1)?)?.id;
                self.rename_group_command(&id, pin, args.get(2..).unwrap_or_default())
            }
            Command::Unpin | Command::OpenPin | Command::PinFiles | Command::UngroupPin => {
                let pin = self.pin_named(&id, &arg(1)?)?.id;
                self.one_pin_command(command, &id, pin)
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// A pin's command that acts on that pin alone.
    fn one_pin_command(&mut self, command: Command, id: &MachineId, pin: PinId) -> Result<(), Said> {
        match command {
            Command::Unpin => self.edit_pins(id, PinEdit::Unpin(PinItem::Pin(pin))),
            Command::OpenPin => self.open_pin(id, pin),
            Command::PinFiles => self.toggle_pin_files(id, pin),
            Command::UngroupPin => self.ungroup(id, pin),
            other => unreachable!("`{}` isn't a command of one pin", other.id()),
        }
    }

    /// `pin.rename-group`: the group `pin` is in renamed to the words
    /// `name`.
    fn rename_group_command(&mut self, id: &MachineId, pin: PinId, name: &[String]) -> Result<(), Said> {
        let name = name.join(" ");
        if name.is_empty() {
            return Err(usage(Command::RenameGroup));
        }
        let shown = self.shown_pins(id);
        let Some(group) = f::group_of(&shown, pin).map(|g| g.id) else {
            return Err(refusals::not_in_group().into());
        };
        self.rename_group(id, group, &name)
    }

    /// The viewer's commands.
    pub(in super::super) fn viewer_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        let (pane, machine) =
            self.shown_viewer().map(|(p, v)| (p, v.machine.clone())).ok_or(refusals::no_file_shown())?;
        match command {
            Command::ViewerFind => self.viewer_find_command(pane, args),
            Command::ViewerFindNext => self.viewer_find_next_command(pane, args),
            Command::ViewerReload => self.viewer_reload_command(pane, &machine)?,
            Command::ViewerSave | Command::ViewerOverwrite => {
                self.save_viewer(pane, command == Command::ViewerOverwrite)?;
            }
            Command::ViewerTogglePreview => self.viewer_toggle_preview_command(pane),
            other => unreachable!("`{}` is another group's", other.id()),
        }
        Ok(())
    }

    fn viewer_find_command(&mut self, pane: crate::model::layout::PaneId, args: &[String]) {
        if let Some(v) = self.viewers.get_mut(&pane) {
            v.show_text_to_find();
            v.search(&args.join(" "));
        }
    }

    fn viewer_find_next_command(&mut self, pane: crate::model::layout::PaneId, args: &[String]) {
        let step = if args.first().map(String::as_str) == Some("previous") { -1 } else { 1 };
        if let Some(v) = self.viewers.get_mut(&pane) {
            v.next_match(step);
        }
    }

    fn viewer_toggle_preview_command(&mut self, pane: crate::model::layout::PaneId) {
        if let Some(v) = self.viewers.get_mut(&pane) {
            v.toggle_preview();
        }
    }

    fn viewer_reload_command(&mut self, pane: crate::model::layout::PaneId, machine: &MachineId) -> Result<(), Said> {
        if let Some(why) = self.removed(machine) {
            return Err(why);
        }
        let state = self.viewers.get(&pane).map(|v| (v.is_dirty(), v.conflict.is_some()));
        match state {
            Some((true, false)) => self.ask_to_reload_viewer(pane),
            Some((_, true)) => self.force_reload_viewer(pane),
            _ => self.read_viewer(pane),
        }
        Ok(())
    }
}

fn file_options(path: String, args: &[String]) -> Option<OpenFile> {
    let mut file = OpenFile { path, ..OpenFile::default() };
    for arg in args {
        apply_file_option(&mut file, arg)?;
    }
    if file.placement == OpenPlacement::Unspecified {
        file.placement = OpenPlacement::Tab;
    }
    Some(file)
}

fn apply_file_option(file: &mut OpenFile, arg: &str) -> Option<()> {
    match arg {
        "--split" if file.placement == OpenPlacement::Unspecified => file.placement = OpenPlacement::Split,
        "--tab" if file.placement == OpenPlacement::Unspecified => file.placement = OpenPlacement::Tab,
        "--background" if file.focus.is_none() => file.focus = Some(false),
        range if file.line.is_none() => {
            let (line, end) = line_range(range)?;
            file.line = Some(line);
            file.end_line = Some(end);
        }
        _ => return None,
    }
    Some(())
}

fn line_range(range: &str) -> Option<(u32, u32)> {
    let (first, last) = range.split_once('-').unwrap_or((range, range));
    let line = first.parse().ok()?;
    let end = last.parse().ok()?;
    (line > 0 && end >= line).then_some((line, end))
}
