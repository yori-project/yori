//! A press on a machine's files and pins in the sidebar: its folders'
//! entries, its pins, and its groups of pins.

use crate::model::commands::Command;
use crate::model::machines::MachineId;
use crate::ui::drag::Drag;
use crate::ui::scene::Target;
use crate::ui::{App, Field, FieldFor};

impl App {
    /// A machine's files and their entries.
    pub(super) fn press_files(&mut self, target: Target) {
        match target {
            Target::Folders(m) => {
                let _ = self.run_command(Command::ToggleFolders, &[m.to_string()]);
            }
            Target::HiddenFiles(m) => {
                let _ = self.run_command(Command::ToggleHidden, &[m.to_string()]);
            }
            Target::Entry { machine, path, folder } => {
                let command = if folder { Command::ToggleFolder } else { Command::OpenFile };
                let _ = self.run_command(command, &[machine.to_string(), path]);
            }
            Target::EntryPin { machine, path } => {
                let full = self.workspace.full_path(&machine, &path);
                let (command, arg) = match self.workspace.pin_of_folder(&machine, &full) {
                    Some(pin) => (Command::Unpin, pin.folder.display().to_string()),
                    None => (Command::Pin, path),
                };
                let _ = self.run_command(command, &[machine.to_string(), arg]);
            }
            Target::EntryTerminal { machine, path } => {
                let _ = self.run_command(Command::NewTerminalIn, &[machine.to_string(), path]);
            }
            Target::EntryCopy { machine, path } => {
                let _ = self.run_command(Command::CopyPath, &[machine.to_string(), path]);
            }
            Target::EntryMore { machine, folder } => {
                self.workspace.files.tree(&machine).all_rows.insert(folder);
            }
            _ => unreachable!("only the targets `press` routes to `press_files` reach it"),
        }
    }

    /// A pin's row, pressed at `at`, or one of its quick actions.
    pub(super) fn press_pin(&mut self, target: Target, at: (f32, f32)) {
        match target {
            Target::Pin { machine, pin } => self.ui_mut().drag = Some(Drag::Pin(machine, pin, at, false)),
            Target::PinTerminal { machine, pin } => {
                if let Err(why) = self.workspace.open_pin(&machine, pin) {
                    self.workspace.say(why);
                }
            }
            // The agent and editor quick actions.
            Target::PinAgent { machine, pin } => {
                if let Err(why) = self.workspace.start_pin_agent(&machine, pin) {
                    self.workspace.say(why);
                }
            }
            Target::PinEditor { machine, pin } => {
                if let Err(why) = self.workspace.open_pin_in_editor(&machine, pin) {
                    self.workspace.say(why);
                }
            }
            // The pushpin on a pin's row unpins it, asking nothing.
            Target::PinUnpin { machine, pin } => self.unpin(machine, pin),
            _ => unreachable!("only the targets `press` routes to `press_pin` reach it"),
        }
    }

    /// Unpin `machine`'s pin `pin`, wherever it is.
    fn unpin(&mut self, machine: MachineId, pin: yori_client::PinId) {
        let folder = self
            .workspace
            .shown_pins(&machine)
            .iter()
            .flat_map(|i| match i {
                yori_client::Pinned::Pin(p) => vec![p.clone()],
                yori_client::Pinned::Group(g) => g.pins.clone(),
            })
            .find(|p| p.id == pin)
            .map(|p| p.folder.display().to_string());
        if let Some(folder) = folder {
            let _ = self.run_command(Command::Unpin, &[machine.to_string(), folder]);
        }
    }

    /// A group of pins, pressed at `at` (`double` if it is the second
    /// press of a double-click), or one of its quick actions.
    pub(super) fn press_pin_group(&mut self, target: Target, at: (f32, f32), double: bool) {
        match target {
            // Held: a click folds it when let go, a drag moves it; a
            // double-click renames it.
            Target::Group { machine, group } if !double => {
                self.ui_mut().drag = Some(Drag::PinGroup(machine, group, at, false));
            }
            Target::Group { machine, group } => {
                self.workspace.toggle_group(&machine, group);
                {
                    // A double-click renames it: the first click's
                    // collapse is undone.
                    let name = self.workspace.shown_pins(&machine).iter().find_map(|i| match i {
                        yori_client::Pinned::Group(g) if g.id == group => Some(g.name.clone()),
                        _ => None,
                    });
                    self.ui_mut().field =
                        Some(Field { what: FieldFor::Rename(machine, group), text: name.unwrap_or_default() });
                }
            }
            Target::GroupTerminal { machine, group } => {
                if let Err(why) = self.workspace.open_group(&machine, group) {
                    self.workspace.say(why);
                }
            }
            Target::GroupEditor { machine, group } => {
                if let Err(why) = self.workspace.open_group_in_editor(&machine, group) {
                    self.workspace.say(why);
                }
            }
            _ => unreachable!("only the targets `press` routes to `press_pin_group` reach it"),
        }
    }
}
