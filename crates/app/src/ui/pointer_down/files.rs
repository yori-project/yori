//! A press on a machine's files and pins in the sidebar: its folders'
//! entries, its pins, and its groups of pins.

use crate::model::commands::Command;
use crate::model::files::{FolderNavHit, InTree};
use crate::model::layout::Rect;
use crate::model::machines::MachineId;
use crate::model::quick_actions::Placed;
use crate::model::settings::FolderMode;
use crate::model::workspace::quick_actions::{MoreAnchor, PressedAt, QuickOutcome, QuickTarget};
use crate::ui::drag::Drag;
use crate::ui::field_text::FieldText;
use crate::ui::scene::Target;
use crate::ui::{App, Field, FieldFor};
use std::time::Instant;

impl App {
    /// A quick action button pressed: ignore the second press of a double-click
    /// (M5v promise 8), run the action, and carry out any window follow-up.
    pub(super) fn press_quick_action(
        &mut self,
        placed: Placed,
        at: PressedAt,
        expected_target: QuickTarget,
        double: bool,
    ) {
        if double {
            return;
        }
        let res = self.workspace.run_quick_action_for(&placed, &at, Some(&expected_target));
        self.finish_quick_outcome(res);
    }

    /// Apply the window-side follow-up of a quick action run (clipboard flush,
    /// sent-input timestamp, or pane-bar extension toggle-hide).
    pub(in crate::ui) fn finish_quick_outcome(&mut self, res: Result<QuickOutcome, String>) {
        match res {
            Ok(QuickOutcome::Done) => {}
            Ok(QuickOutcome::SentToPane(pane)) => self.sent_input(pane, Instant::now()),
            Ok(QuickOutcome::HideExtension) => self.panel_action(crate::panel::Hit::Hide),
            Err(why) => self.workspace.say(crate::language::Said::AsSent(why)),
        }
        self.flush_copy_out();
    }

    /// A quick action group button or hover-open group dropdown item pressed.
    pub(super) fn press_quick_group_target(&mut self, target: Target, double: bool) {
        match target {
            Target::QuickGroup(id, pressed_at, anchor) if !double => {
                self.workspace.toggle_group_menu(id, pressed_at, anchor);
            }
            Target::GroupMenu(crate::ui::quick_actions_group::GroupHit::Item(i, fp)) => {
                let res = self.workspace.group_menu_pick_checked(Some((i, fp)));
                self.finish_quick_outcome(res);
            }
            _ => {}
        }
    }

    /// A sidebar row's `···` or narrow pane bar's `⚡` overflow button pressed:
    /// toggle its popover.
    pub(super) fn press_more_actions(&mut self, from: MoreAnchor, anchor: Rect) {
        self.workspace.toggle_more_menu(from, anchor);
    }

    /// A machine's files and their entries.
    pub(super) fn press_files(&mut self, target: Target, from: (f32, f32)) {
        match target {
            Target::Folders(m) => {
                let _ = self.run_command(Command::ToggleFolders, &[m.to_string()]);
            }
            Target::FolderNav(hit) => self.press_folder_nav(hit),
            Target::HiddenFiles(m) => {
                let _ = self.run_command(Command::ToggleHidden, &[m.to_string()]);
            }
            Target::Entry { at, folder } => {
                self.ui_mut().drag = Some(Drag::Entry { at, folder, from, moved: false });
            }
            Target::EntryPin(at) => {
                let full = self.workspace.full_path(&at.machine, &at.path);
                let (command, arg) = match self.workspace.pin_of_folder(&at.machine, &full) {
                    Some(pin) => (Command::Unpin, pin.folder.display().to_string()),
                    None => (Command::Pin, at.path),
                };
                let _ = self.run_command(command, &[at.machine.to_string(), arg]);
            }
            Target::EntryTerminal(at) => {
                let _ = self.run_command(Command::NewTerminalIn, &[at.machine.to_string(), at.path]);
            }
            Target::EntryCopy(at) => {
                let _ = self.run_command(Command::CopyPath, &[at.machine.to_string(), at.path]);
            }
            Target::EntryMore(at) => {
                let tree = self.workspace.files.tree(&at.machine);
                let key = tree.key(&at.path);
                tree.all_rows.insert(key);
            }
            _ => unreachable!("only the targets `press` routes to `press_files` reach it"),
        }
    }

    /// A Browse-mode breadcrumb segment or `"Go to ~"` action pressed.
    fn press_folder_nav(&mut self, hit: FolderNavHit) {
        let res = match hit {
            FolderNavHit::Segment { machine, pin, path } => self.workspace.browse_open(&machine, pin, &path),
            FolderNavHit::GoHome { machine, pin } => self.workspace.browse_go_os_home(&machine, pin),
        };
        if let Err(why) = res {
            self.workspace.say(why);
        }
        self.redraw();
    }

    /// A folder's row clicked: navigated into in Browse mode, or expanded/collapsed in Tree mode.
    pub(in crate::ui) fn press_folder_entry(&mut self, at: InTree) {
        if self.workspace.files.folder_mode == FolderMode::Browse {
            if let Err(why) = self.workspace.browse_open(&at.machine, at.pin, &at.path) {
                self.workspace.say(why);
            }
            self.redraw();
            return;
        }
        let Some(pin) = at.pin else {
            let _ = self.run_command(Command::ToggleFolder, &[at.machine.to_string(), at.path]);
            return;
        };
        // In a pin's tree: the pin by its id, which `folder.toggle`'s words
        // (a folder or a name) may not tell apart.
        if let Err(why) = self.workspace.toggle_pin_folder(&at.machine, pin, &at.path) {
            self.workspace.say(why);
        }
        self.redraw();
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
                let res = if self.workspace.needs_preferred_agent(&machine) {
                    self.workspace.pin_folder(&machine, pin).and_then(|f| self.workspace.open_agent_picker(&machine, f))
                } else {
                    self.workspace.start_pin_agent(&machine, pin)
                };
                if let Err(why) = res {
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
                    self.ui_mut().field = Some(Field {
                        what: FieldFor::Rename(machine, group),
                        text: FieldText::new(name.unwrap_or_default()),
                        error: None,
                        asked: None,
                    });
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
