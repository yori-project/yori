//! Right-click context menu for owned sidebar rows: machine headers, pins,
//! folders, and files. Tailored per row kind, with `file-ops` items dimmed
//! when the machine's daemon lacks `"file-ops"` or isn't answering.

use super::super::Workspace;
use super::entry_path::parent_tree_path;
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use crate::model::files::{InTree, Top};
use crate::model::machines::MachineId;
use crate::model::settings::FolderMode;
use std::path::PathBuf;
use yori_client::PinId;

/// Which sidebar row a context menu was opened on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarMenuTarget {
    /// An agent, including one in a session shared with this device.
    Agent { machine: MachineId, session: yori_client::SessionId, terminal: yori_client::TerminalId },
    /// An owned machine header row.
    Machine(MachineId),
    /// A pinned folder row.
    Pin { machine: MachineId, pin: PinId, folder: PathBuf },
    /// A folder row inside a tree.
    Folder(InTree),
    /// A file row inside a tree.
    File(InTree),
}

impl SidebarMenuTarget {
    /// The machine this menu target belongs to.
    pub fn machine(&self) -> &MachineId {
        match self {
            SidebarMenuTarget::Agent { machine: m, .. }
            | SidebarMenuTarget::Machine(m)
            | SidebarMenuTarget::Pin { machine: m, .. }
            | SidebarMenuTarget::Folder(InTree { machine: m, .. })
            | SidebarMenuTarget::File(InTree { machine: m, .. }) => m,
        }
    }

    /// Its path as the sidebar draws it (`""` for a machine's `~`).
    pub fn path(&self) -> String {
        match self {
            SidebarMenuTarget::File(at) | SidebarMenuTarget::Folder(at) => at.path.clone(),
            SidebarMenuTarget::Pin { folder, .. } => folder.display().to_string(),
            SidebarMenuTarget::Agent { .. } | SidebarMenuTarget::Machine(_) => String::new(),
        }
    }
}

/// One action a sidebar context menu row can perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarMenuAction {
    ToggleFolders,
    TogglePinFiles,
    ToggleExpand,
    Open,
    NewFile,
    NewFolder,
    Rename,
    Delete,
    ToggleHidden,
    Refresh,
    NewTerminal,
    OpenEditor,
    TogglePin,
    Unpin,
    CopyPath,
}

/// One row of the open sidebar context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarMenuItem {
    /// Action triggered when picked.
    pub action: SidebarMenuAction,
    /// Localised label.
    pub label: Said,
    /// Dimmed reason / tooltip when unavailable.
    pub dimmed: Option<Said>,
    /// Draw a horizontal divider above this item.
    pub divided: bool,
}

/// Open sidebar context menu state in a window.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarMenu {
    fixed_folders: bool,
    /// Row that opened the menu.
    pub target: SidebarMenuTarget,
    /// Logical pointer coordinates where the menu opened.
    pub at: (f32, f32),
    /// Keyboard-selected row index.
    pub selected: Option<usize>,
}

impl Workspace {
    /// Open the sidebar right-click context menu for `target` at `at`.
    /// Only an agent row has a menu on a machine shared with this home.
    pub fn open_sidebar_menu(&mut self, target: SidebarMenuTarget, at: (f32, f32)) {
        if !matches!(target, SidebarMenuTarget::Agent { .. })
            && self.machines.get(target.machine()).is_none_or(|m| m.is_shared())
        {
            return;
        }
        self.win_mut().pane_menu = None;
        self.win_mut().quick_more = None;
        self.win_mut().quick_group = None;
        let fixed_folders =
            matches!(target, SidebarMenuTarget::Machine(_)) && self.places().at(at).is_some_and(|p| p.fixed_folders());
        self.win_mut().sidebar_menu = Some(SidebarMenu { target, at, selected: None, fixed_folders });
    }

    /// Move the keyboard selection in the open sidebar context menu.
    pub fn sidebar_menu_move(&mut self, step: isize) {
        let items = self.sidebar_menu_items();
        let Some(menu) = self.win_mut().sidebar_menu.as_mut() else { return };
        let enabled: Vec<usize> =
            items.iter().enumerate().filter(|(_, i)| i.dimmed.is_none()).map(|(idx, _)| idx).collect();
        if enabled.is_empty() {
            menu.selected = None;
            return;
        }
        let next = match menu.selected.and_then(|s| enabled.iter().position(|&i| i == s)) {
            Some(pos) => enabled[(pos as isize + step).rem_euclid(enabled.len() as isize) as usize],
            None if step >= 0 => enabled[0],
            None => *enabled.last().unwrap(),
        };
        menu.selected = Some(next);
    }

    /// Rows currently shown in this window's open sidebar context menu.
    pub fn sidebar_menu_items(&self) -> Vec<SidebarMenuItem> {
        let Some(menu) = &self.win().sidebar_menu else { return Vec::new() };
        let machine = menu.target.machine();
        let hidden = self.files.trees.get(machine).is_some_and(|t| t.hidden);
        let hidden_label: Said =
            if hidden { files::hide_hidden_menu().into() } else { files::show_hidden_menu().into() };
        let op_dim = self.refuses_file_ops(machine);
        match &menu.target {
            SidebarMenuTarget::Agent { .. } => vec![row(
                SidebarMenuAction::Open,
                crate::language::messages::commands::open_in_panes().into(),
                None,
                false,
            )],
            SidebarMenuTarget::Machine(m) => {
                let mut items = self.machine_menu_items(m, hidden_label, op_dim);
                if menu.fixed_folders {
                    items.retain(|item| item.action != SidebarMenuAction::ToggleFolders);
                }
                items
            }
            SidebarMenuTarget::Pin { machine, pin, .. } => self.pin_menu_items(machine, *pin, hidden_label, op_dim),
            SidebarMenuTarget::Folder(at) => self.folder_menu_items(at, hidden_label, op_dim),
            SidebarMenuTarget::File(_) => self.file_menu_items(hidden_label, op_dim),
        }
    }

    /// Why files can't be created, renamed, moved or added on `machine` now.
    pub fn refuses_file_ops(&self, machine: &MachineId) -> Option<Said> {
        if let Some(why) = self.refused_on(machine) {
            return Some(why);
        }
        if !self.supports_file_ops(machine) {
            let name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
            return Some(files::file_ops_update_needed(Theirs::name(name)).into());
        }
        None
    }

    fn machine_menu_items(&self, m: &MachineId, hidden: Said, op_dim: Option<Said>) -> Vec<SidebarMenuItem> {
        let folders = if self.folders_shown(m) { files::hide_folders() } else { files::show_folders() };
        vec![
            row(SidebarMenuAction::ToggleFolders, folders.into(), None, false),
            row(SidebarMenuAction::ToggleHidden, hidden, None, false),
            row(SidebarMenuAction::NewFile, files::new_file().into(), op_dim.clone(), true),
            row(SidebarMenuAction::NewFolder, files::new_folder().into(), op_dim, false),
            row(SidebarMenuAction::Refresh, files::refresh().into(), None, false),
            row(SidebarMenuAction::NewTerminal, files::new_terminal_home().into(), None, true),
            row(SidebarMenuAction::CopyPath, files::copy_path().into(), None, false),
        ]
    }

    fn pin_menu_items(&self, m: &MachineId, pin: PinId, hidden: Said, op_dim: Option<Said>) -> Vec<SidebarMenuItem> {
        let open = self.files.trees.get(m).is_some_and(|t| t.is_open(pin));
        let toggle = if open { files::hide_files() } else { files::show_files() };
        let delete_dim = op_dim.clone();
        vec![
            row(SidebarMenuAction::TogglePinFiles, toggle.into(), None, false),
            row(SidebarMenuAction::ToggleHidden, hidden, None, false),
            row(SidebarMenuAction::NewFile, files::new_file().into(), op_dim.clone(), true),
            row(SidebarMenuAction::NewFolder, files::new_folder().into(), op_dim, false),
            row(SidebarMenuAction::Refresh, files::refresh().into(), None, false),
            row(SidebarMenuAction::NewTerminal, files::new_terminal_here().into(), None, true),
            row(SidebarMenuAction::OpenEditor, files::open_in_editor().into(), None, false),
            row(SidebarMenuAction::CopyPath, files::copy_path().into(), None, false),
            row(SidebarMenuAction::Unpin, files::unpin_folder().into(), None, true),
            row(SidebarMenuAction::Delete, files::delete_menu().into(), delete_dim, false),
        ]
    }

    fn folder_menu_items(&self, at: &InTree, hidden: Said, op_dim: Option<Said>) -> Vec<SidebarMenuItem> {
        let (primary_action, primary_label) = if self.files.folder_mode == FolderMode::Browse {
            (SidebarMenuAction::Open, files::open())
        } else {
            let top = at.pin.map_or(Top::Home, Top::Pin);
            let expanded = self.files.trees.get(&at.machine).is_some_and(|t| t.is_expanded(top, &at.path));
            let label = if expanded { files::collapse_folder() } else { files::expand_folder() };
            (SidebarMenuAction::ToggleExpand, label)
        };
        let full = self.full_path(&at.machine, &at.path);
        let pin_label =
            if self.pin_of_folder(&at.machine, &full).is_some() { files::unpin_folder() } else { files::pin_folder() };
        vec![
            row(primary_action, primary_label.into(), None, false),
            row(SidebarMenuAction::NewFile, files::new_file().into(), op_dim.clone(), false),
            row(SidebarMenuAction::NewFolder, files::new_folder().into(), op_dim.clone(), false),
            row(SidebarMenuAction::Rename, files::rename_menu().into(), op_dim.clone(), true),
            row(SidebarMenuAction::Delete, files::delete_menu().into(), op_dim, false),
            row(SidebarMenuAction::ToggleHidden, hidden, None, true),
            row(SidebarMenuAction::Refresh, files::refresh().into(), None, false),
            row(SidebarMenuAction::NewTerminal, files::new_terminal_here().into(), None, true),
            row(SidebarMenuAction::TogglePin, pin_label.into(), None, false),
            row(SidebarMenuAction::CopyPath, files::copy_path().into(), None, false),
        ]
    }

    fn file_menu_items(&self, hidden: Said, op_dim: Option<Said>) -> Vec<SidebarMenuItem> {
        vec![
            row(SidebarMenuAction::Open, files::open().into(), None, false),
            row(SidebarMenuAction::NewFile, files::new_file().into(), op_dim.clone(), false),
            row(SidebarMenuAction::NewFolder, files::new_folder().into(), op_dim.clone(), false),
            row(SidebarMenuAction::Rename, files::rename_menu().into(), op_dim.clone(), true),
            row(SidebarMenuAction::Delete, files::delete_menu().into(), op_dim, false),
            row(SidebarMenuAction::ToggleHidden, hidden, None, true),
            row(SidebarMenuAction::Refresh, files::refresh().into(), None, false),
            row(SidebarMenuAction::OpenEditor, files::open_in_editor().into(), None, true),
            row(SidebarMenuAction::CopyPath, files::copy_path().into(), None, false),
        ]
    }

    /// Resolve the parent folder and optional pin for creating a new entry from `target`.
    pub fn creation_target(&self, target: &SidebarMenuTarget) -> (MachineId, Option<PinId>, String) {
        match target {
            SidebarMenuTarget::Agent { machine, .. } => (machine.clone(), None, String::new()),
            SidebarMenuTarget::Machine(m) => (m.clone(), None, self.machine_folder(m)),
            SidebarMenuTarget::Pin { machine, pin, folder } => {
                let path = self.active_pin_folder(machine, *pin).unwrap_or_else(|| folder.display().to_string());
                (machine.clone(), Some(*pin), path)
            }
            SidebarMenuTarget::Folder(at) => (at.machine.clone(), at.pin, at.path.clone()),
            SidebarMenuTarget::File(at) => (at.machine.clone(), at.pin, parent_tree_path(&at.path)),
        }
    }
}

fn row(action: SidebarMenuAction, label: Said, dimmed: Option<Said>, divided: bool) -> SidebarMenuItem {
    SidebarMenuItem { action, label, dimmed, divided }
}
