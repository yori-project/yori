//! What the sidebar's context menu does, and the fields it opens in the
//! sidebar: a new entry's name, and an entry's new one.

use super::field_text::FieldText;
use super::scene::Target;
use super::{App, Field, FieldFor};
use crate::model::commands::Command;
use crate::model::workspace::files::entry_path::rename_stem_end;
use crate::model::workspace::files::{SidebarMenuAction, SidebarMenuTarget};
use std::path::Path;

impl App {
    /// Handle right-click on a sidebar row to open its context menu.
    pub(super) fn try_open_sidebar_menu(&mut self, target: &Target, at: (f32, f32)) -> bool {
        let menu_target = match target {
            Target::Agent { machine, session, terminal } => Some(SidebarMenuTarget::Agent {
                machine: machine.clone(),
                session: session.clone(),
                terminal: terminal.clone(),
            }),
            Target::Machine(m) => Some(SidebarMenuTarget::Machine(m.clone())),
            Target::Pin { machine, pin } => self
                .workspace
                .pin_folder(machine, *pin)
                .ok()
                .map(|folder| SidebarMenuTarget::Pin { machine: machine.clone(), pin: *pin, folder }),
            Target::Entry { at, folder: true } => Some(SidebarMenuTarget::Folder(at.clone())),
            Target::Entry { at, folder: false } => Some(SidebarMenuTarget::File(at.clone())),
            Target::FolderNav(hit) => {
                let machine = hit.machine().clone();
                let pin = hit.pin();
                let path = match pin {
                    Some(p) => self.workspace.active_pin_folder(&machine, p),
                    None => Some(self.workspace.active_folder(&machine)),
                };
                path.map(|path| SidebarMenuTarget::Folder(crate::model::files::InTree { machine, pin, path }))
            }
            _ => None,
        };
        let Some(menu_target) = menu_target else { return false };
        self.workspace.open_sidebar_menu(menu_target, at);
        self.redraw();
        true
    }

    /// Pick item `index` (or the keyboard-selected one) from the open sidebar context menu.
    pub(super) fn sidebar_menu_pick(&mut self, index: Option<usize>) {
        let items = self.workspace.sidebar_menu_items();
        let Some(menu) = self.workspace.win().sidebar_menu.clone() else { return };
        let Some(i) = index.or(menu.selected) else { return };
        let Some(item) = items.get(i) else { return };
        if item.dimmed.is_some() {
            return;
        }
        self.workspace.win_mut().sidebar_menu = None;
        self.run_sidebar_menu_action(&menu.target, item.action);
        self.flush_copy_out();
        self.redraw();
    }

    fn run_sidebar_menu_action(&mut self, target: &SidebarMenuTarget, action: SidebarMenuAction) {
        let machine = target.machine().clone();
        match action {
            SidebarMenuAction::ToggleFolders => {
                let _ = self.run_command(Command::ToggleFolders, &[machine.to_string()]);
            }
            SidebarMenuAction::ToggleHidden => {
                let _ = self.run_command(Command::ToggleHidden, &[machine.to_string()]);
            }
            SidebarMenuAction::TogglePinFiles => self.toggle_target_pins_files(target),
            SidebarMenuAction::ToggleExpand | SidebarMenuAction::Open => self.click_target(target),
            SidebarMenuAction::NewFile => self.begin_inline_new(target, false),
            SidebarMenuAction::NewFolder => self.begin_inline_new(target, true),
            SidebarMenuAction::Rename => self.begin_inline_rename(target),
            SidebarMenuAction::Delete => self.ask_delete_target(target),
            other => self.run_sidebar_utility_action(target, other),
        }
    }

    fn toggle_target_pins_files(&mut self, target: &SidebarMenuTarget) {
        if let SidebarMenuTarget::Pin { machine, pin, .. } = target
            && let Err(why) = self.workspace.toggle_pin_files(machine, *pin)
        {
            self.workspace.say(why);
        }
    }

    /// As a click on the entry's row.
    fn click_target(&mut self, target: &SidebarMenuTarget) {
        match target {
            SidebarMenuTarget::Agent { machine, session, terminal } => {
                if let Err(why) = self.workspace.open_in_panes(machine, session.as_str(), terminal.as_str()) {
                    self.workspace.say(why);
                }
            }
            SidebarMenuTarget::Folder(at) => self.entry_clicked(at.clone(), true),
            SidebarMenuTarget::File(at) => self.entry_clicked(at.clone(), false),
            SidebarMenuTarget::Pin { .. } | SidebarMenuTarget::Machine(_) => {}
        }
    }

    fn run_sidebar_utility_action(&mut self, target: &SidebarMenuTarget, action: SidebarMenuAction) {
        let machine = target.machine().clone();
        let (_, _, folder_path) = self.workspace.creation_target(target);
        let item_path = target.path();
        match action {
            SidebarMenuAction::Refresh => self.workspace.refresh_folder(&machine, &folder_path),
            SidebarMenuAction::NewTerminal => {
                let _ = self.run_command(Command::NewTerminalIn, &[machine.to_string(), or_home(folder_path)]);
            }
            SidebarMenuAction::OpenEditor => self.open_target_in_editor(target),
            SidebarMenuAction::TogglePin => {
                let full = self.workspace.full_path(&machine, &item_path);
                let (cmd, arg) = match self.workspace.pin_of_folder(&machine, &full) {
                    Some(pin) => (Command::Unpin, pin.folder.display().to_string()),
                    None => (Command::Pin, item_path),
                };
                let _ = self.run_command(cmd, &[machine.to_string(), arg]);
            }
            SidebarMenuAction::Unpin => {
                if let SidebarMenuTarget::Pin { folder, .. } = target {
                    let _ = self.run_command(Command::Unpin, &[machine.to_string(), folder.display().to_string()]);
                }
            }
            SidebarMenuAction::CopyPath => {
                let _ = self.run_command(Command::CopyPath, &[machine.to_string(), or_home(item_path)]);
            }
            _ => {}
        }
    }

    fn open_target_in_editor(&mut self, target: &SidebarMenuTarget) {
        let res = match target {
            SidebarMenuTarget::Pin { machine, pin, .. } => self.workspace.open_pin_in_editor(machine, *pin),
            SidebarMenuTarget::File(at) | SidebarMenuTarget::Folder(at) => {
                let full = self.workspace.full_path(&at.machine, &at.path);
                self.workspace.open_path_in_editor(&at.machine, &full)
            }
            SidebarMenuTarget::Agent { .. } => return,
            SidebarMenuTarget::Machine(m) => {
                let full = self.workspace.full_path(m, "");
                self.workspace.open_path_in_editor(m, &full)
            }
        };
        if let Err(why) = res {
            self.workspace.say(why);
        }
    }

    fn begin_inline_new(&mut self, target: &SidebarMenuTarget, folder: bool) {
        let (machine, pin, parent) = self.workspace.creation_target(target);
        self.workspace.show_in_folder(&machine, pin, &parent);
        self.ui_mut().field = Some(Field {
            what: FieldFor::NewEntry { machine, pin, parent, folder },
            text: FieldText::default(),
            error: None,
            asked: None,
        });
    }

    fn begin_inline_rename(&mut self, target: &SidebarMenuTarget) {
        let (at, folder) = match target {
            SidebarMenuTarget::Folder(at) => (at.clone(), true),
            SidebarMenuTarget::File(at) => (at.clone(), false),
            _ => return,
        };
        let name = Path::new(&at.path).file_name().and_then(|n| n.to_str()).unwrap_or(&at.path).to_string();
        let stem = rename_stem_end(&name, folder);
        self.ui_mut().field = Some(Field {
            what: FieldFor::RenameEntry { at, folder },
            text: FieldText::with_start_selected(name, stem),
            error: None,
            asked: None,
        });
    }

    fn ask_delete_target(&mut self, target: &SidebarMenuTarget) {
        match target {
            SidebarMenuTarget::Pin { machine, folder, .. } => {
                self.workspace.ask_to_delete_entry(machine, &folder.display().to_string(), true)
            }
            SidebarMenuTarget::Folder(at) => self.workspace.ask_to_delete_entry(&at.machine, &at.path, true),
            SidebarMenuTarget::File(at) => self.workspace.ask_to_delete_entry(&at.machine, &at.path, false),
            SidebarMenuTarget::Machine(_) | SidebarMenuTarget::Agent { .. } => {}
        }
    }
}

/// `path` as a command takes it, home's by its name.
fn or_home(path: String) -> String {
    if path.is_empty() { "~".to_string() } else { path }
}
