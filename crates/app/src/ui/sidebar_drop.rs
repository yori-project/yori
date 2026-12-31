//! Dragging onto the sidebar: an entry of it moved to another folder, and
//! files from the OS added to one; or files from the OS dropped anywhere else
//! in the window, opened in viewers.

use super::App;
use super::drag::Drag;
use super::scene::{Scene, Target};
use super::sidebar_pointer::over_lists;
use crate::language::messages::files;
use crate::model::commands::Command;
use crate::model::files::{FolderNavHit, InTree};
use crate::model::machines::MachineId;
use crate::model::workspace::Workspace;
use crate::model::workspace::files::entry_path::parent_tree_path;
use std::path::PathBuf;
use winit::event::WindowEvent;
use yori_client::PinId;

/// The folder something dropped on the sidebar goes into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) struct DropFolder {
    /// Its machine.
    pub machine: MachineId,
    /// Its path as the sidebar draws it (`""` for `~`).
    pub folder: String,
    /// Its row.
    pub highlight: DropHighlight,
}

/// Which sidebar row draws the accent drop outline during a file/OS drag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui) enum DropHighlight {
    Machine(MachineId),
    Pin(MachineId, PinId),
    Entry(InTree),
    FolderNav { machine: MachineId, pin: Option<PinId>, path: String },
}

/// Files dropped from the OS together: it says each on its own, one after
/// another.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::ui) struct OsDrop {
    onto: Onto,
    paths: Vec<PathBuf>,
}

/// Where files from the OS were dropped.
#[derive(Debug, PartialEq, Eq)]
enum Onto {
    /// On a folder of the sidebar, to be added to it.
    Folder(DropFolder),
    /// On the sidebar, on no folder.
    Sidebar,
    /// Anywhere else, to be opened.
    Window,
}

impl App {
    /// An entry of the sidebar follows the pointer: the folder it would go
    /// into, if it can, is marked.
    pub(super) fn entry_dragged(&mut self, x: f32, y: f32) {
        let Some(Drag::Entry { at, folder, from, moved }) = &self.ui().drag else { return };
        let (at, folder, from) = (at.clone(), *folder, *from);
        if !*moved && (x - from.0).hypot(y - from.1) <= 4.0 {
            return;
        }
        let onto = self.sidebar_drop_at(x, y).filter(|d| {
            let to = (&d.machine, d.folder.as_str());
            self.workspace.refuses_move(&at, folder, to).is_none() && !self.workspace.is_in_folder(&at, to)
        });
        self.ui_mut().drag = Some(Drag::Entry { at, folder, from, moved: true });
        self.ui_mut().entry_drop = onto;
        self.redraw();
    }

    /// An entry of the sidebar was let go: a click on it, or a move into the
    /// folder under the pointer.
    pub(super) fn entry_released(&mut self, at: InTree, folder: bool, moved: bool) {
        if moved {
            self.entry_dropped(at, folder);
        } else {
            self.entry_clicked(at, folder);
        }
    }

    /// An entry of the sidebar was clicked: a folder opens or closes, a file is
    /// opened.
    pub(super) fn entry_clicked(&mut self, at: InTree, folder: bool) {
        if folder {
            self.press_folder_entry(at);
        } else {
            let _ = self.run_command(Command::OpenFile, &[at.machine.to_string(), at.path]);
        }
    }

    fn entry_dropped(&mut self, at: InTree, folder: bool) {
        let (x, y) = self.ui().pointer;
        self.ui_mut().entry_drop = None;
        if let Some(onto) = self.sidebar_drop_at(x, y)
            && let Err(why) = self.workspace.move_entry_into(&at, folder, (&onto.machine, &onto.folder))
        {
            self.workspace.say(why);
        }
        self.redraw();
    }

    /// The folder of the sidebar row at `(x, y)`: [`folder_at`].
    fn sidebar_drop_at(&self, x: f32, y: f32) -> Option<DropFolder> {
        folder_at(&self.workspace, &self.ui().scene, (x, y))
    }

    /// Files from the OS are over the window, or moved in it: the folder they
    /// would be added to, if they can, is marked.
    pub(super) fn os_files_over(&mut self) {
        if self.layout_captures() {
            self.os_files_left();
            return;
        }
        let (x, y) = self.ui().pointer;
        let onto = self.sidebar_drop_at(x, y).filter(|d| self.workspace.refuses_file_ops(&d.machine).is_none());
        self.ui_mut().os_over = true;
        if onto != self.ui().os_drop {
            self.ui_mut().os_drop = onto;
            self.redraw();
        }
    }

    /// They left it.
    pub(super) fn os_files_left(&mut self) {
        self.ui_mut().os_over = false;
        if self.ui_mut().os_drop.take().is_some() {
            self.redraw();
        }
    }

    /// One of the files let go over the window. All of them are taken at once
    /// between events ([`App::take_os_drops`]).
    pub(super) fn os_file_dropped(&mut self, path: PathBuf) {
        self.os_files_left();
        if self.layout_captures() {
            return;
        }
        if let Some(drop) = &mut self.ui_mut().os_dropped {
            drop.paths.push(path);
            return;
        }
        let (x, y) = self.ui().pointer;
        let in_sidebar = over_lists(&self.ui().scene.places, (x, y));
        let onto = match self.sidebar_drop_at(x, y) {
            Some(folder) => Onto::Folder(folder),
            None if in_sidebar => Onto::Sidebar,
            None => Onto::Window,
        };
        self.ui_mut().os_dropped = Some(OsDrop { onto, paths: vec![path] });
    }

    /// Files from the OS held over the window, taken away again or let go.
    pub(super) fn os_file_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::HoveredFile(_) => self.os_files_over(),
            WindowEvent::HoveredFileCancelled => self.os_files_left(),
            WindowEvent::DroppedFile(path) => self.os_file_dropped(path),
            _ => {}
        }
    }

    /// The pointer moved: whether it is files from the OS that are held there.
    pub(super) fn os_files_moved(&mut self) -> bool {
        let held = self.ui().os_over;
        if held {
            self.os_files_over();
        }
        held
    }

    /// Carry out what was dropped from the OS on each window.
    pub(super) fn take_os_drops(&mut self) {
        let here = self.ui_current;
        let dropped: Vec<_> =
            self.wins.iter_mut().filter_map(|(window, ui)| Some((*window, ui.os_dropped.take()?))).collect();
        if dropped.is_empty() {
            return;
        }
        for (window, drop) in dropped {
            self.enter_window(window);
            if self.layout_captures() {
                continue;
            }
            self.take_os_drop(drop);
            self.redraw();
        }
        self.enter_window(here);
    }

    fn take_os_drop(&mut self, OsDrop { onto, paths }: OsDrop) {
        match onto {
            Onto::Folder(to) => {
                if let Err(why) = self.workspace.upload_dropped_files(&to.machine, &to.folder, paths) {
                    self.workspace.say(why);
                }
            }
            Onto::Sidebar => self.workspace.say(files::drop_on_folder()),
            Onto::Window => self.open_os_files(paths),
        }
    }

    /// Open `paths` of this machine in viewers; a folder isn't opened.
    fn open_os_files(&mut self, paths: Vec<PathBuf>) {
        let local = self.workspace.machines.local_id().clone();
        let (folders, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| path.is_dir());
        if !folders.is_empty() {
            self.workspace.say(files::drop_folders_sidebar());
        }
        for path in files {
            if let Err(why) = self.workspace.open_file(&local, &path.display().to_string()) {
                self.workspace.say(why);
            }
        }
    }
}

/// The folder of the sidebar row drawn at `(x, y)`: a file's is the one it is
/// in.
pub(in crate::ui) fn folder_at(w: &Workspace, scene: &Scene, (x, y): (f32, f32)) -> Option<DropFolder> {
    match &scene.hit(x, y)?.target {
        Target::Machine(machine) | Target::Shared { machine, .. } => Some(DropFolder {
            machine: machine.clone(),
            folder: w.machine_folder(machine),
            highlight: DropHighlight::Machine(machine.clone()),
        }),
        Target::Pin { machine, pin } => {
            let folder = w.pin_folder(machine, *pin).ok()?.display().to_string();
            let highlight = DropHighlight::Pin(machine.clone(), *pin);
            Some(DropFolder { machine: machine.clone(), folder, highlight })
        }
        Target::FolderNav(hit) => nav_drop(hit),
        Target::Entry { at, folder: true } => Some(in_tree(w, at.clone())),
        Target::Entry { at, folder: false } => {
            let folder = InTree { path: parent_tree_path(&at.path), ..at.clone() };
            Some(in_tree(w, folder))
        }
        _ => None,
    }
}

/// The folder `at`, whose row is its machine's or its pin's where its tree
/// starts.
fn in_tree(w: &Workspace, at: InTree) -> DropFolder {
    let highlight = match at.pin {
        None if at.path.is_empty() => DropHighlight::Machine(at.machine.clone()),
        Some(pin) if is_pins_folder(w, &at, pin) => DropHighlight::Pin(at.machine.clone(), pin),
        _ => DropHighlight::Entry(at.clone()),
    };
    DropFolder { machine: at.machine, folder: at.path, highlight }
}

fn is_pins_folder(w: &Workspace, at: &InTree, pin: PinId) -> bool {
    w.pin_folder(&at.machine, pin).is_ok_and(|f| f == w.full_path(&at.machine, &at.path))
}

fn nav_drop(hit: &FolderNavHit) -> Option<DropFolder> {
    let machine = hit.machine().clone();
    let pin = hit.pin();
    let folder = match hit {
        FolderNavHit::Segment { path, .. } => path.clone(),
        FolderNavHit::GoHome { .. } => String::new(),
    };
    let highlight = DropHighlight::FolderNav { machine: machine.clone(), pin, path: folder.clone() };
    Some(DropFolder { machine, folder, highlight })
}
