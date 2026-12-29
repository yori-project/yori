//! The pane menu: a right click in a pane opens it at the
//! pointer: "Copy link" first when the click is on a link, "Copy", "Paste",
//! "Create snippet", "Echo", "Stop echo" while the voice speaks, "Split
//! right", "Split down", "Fork conversation", then "Keep terminal" (or
//! "Don't keep terminal" for a kept one), each dimmed where its command
//! would do nothing. A pane bar's "+N" after its port
//! chips opens it with the ports not drawn instead, one row each.

use super::Workspace;
use crate::language::messages::{commands, files, panes};
use crate::language::{Said, Theirs};
use crate::model::commands::Command;
use crate::model::layout::{Axis, PaneId, WindowId};
use crate::model::link::FilePathHit;
use crate::model::machines::MachineId;
use crate::model::panebar::ports::{self, PortChip};
use yori_client::TerminalId;

mod selection;
pub use selection::PaneMenuSelection;

#[cfg(test)]
mod selection_tests;

/// One thing the pane menu offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneMenuAction {
    /// Open the right-clicked file path in Yori's file editor.
    OpenFilePath,
    /// Put the link clicked on the clipboard.
    CopyLink,
    /// `edit.copy`.
    Copy,
    /// `edit.paste`.
    Paste,
    /// `snippet.create`.
    CreateSnippet,
    /// `echo.selection`.
    Echo,
    /// Stop the voice: listed only while it speaks.
    StopEcho,
    /// Actions on the terminal block that owns the menu.
    Block(Command),
    /// `pane.split-right`.
    SplitRight,
    /// `pane.split-down`.
    SplitDown,
    /// `terminal.fork-conversation`.
    ForkConversation,
    /// `terminal.keep`, on a terminal not kept.
    Keep,
    /// `terminal.keep`, on a kept one: "Don't keep terminal".
    DontKeep,
    /// Open a port of the pane's machine in the browser, as its chip does.
    OpenPort(PortChip),
    /// Prepare a reviewed brief while keeping the source open.
    Handover,
}

impl PaneMenuAction {
    /// What its row says: a port as its chip says it.
    pub fn label(&self) -> Said {
        let label = match self {
            PaneMenuAction::OpenPort(chip) => return Theirs::number(chip.text()).into(),
            PaneMenuAction::OpenFilePath => files::open_in_yori_editor(),
            PaneMenuAction::CopyLink => panes::copy_link(),
            PaneMenuAction::Echo => panes::echo(),
            PaneMenuAction::StopEcho => panes::stop_echo(),
            PaneMenuAction::DontKeep => commands::dont_keep_terminal(),
            PaneMenuAction::Handover => panes::handover(),
            _ => return self.command().expect("every menu row without a custom label has a command").title(),
        };
        label.into()
    }

    /// The command for its title and key. A fork runs on the captured
    /// source when picked. "Stop echo" has none (Escape stops it),
    /// nor "Copy link" (the window copies the menu's link), nor a port
    /// (the pane's own, opened as its chip is).
    pub fn command(&self) -> Option<Command> {
        match self {
            PaneMenuAction::OpenFilePath
            | PaneMenuAction::CopyLink
            | PaneMenuAction::OpenPort(_)
            | PaneMenuAction::Handover => None,
            PaneMenuAction::Copy => Some(Command::Copy),
            PaneMenuAction::Paste => Some(Command::Paste),
            PaneMenuAction::CreateSnippet => Some(Command::CreateSnippet),
            PaneMenuAction::Echo => Some(Command::EchoSelection),
            PaneMenuAction::StopEcho => None,
            PaneMenuAction::Block(command) => Some(*command),
            PaneMenuAction::SplitRight => Some(Command::SplitRight),
            PaneMenuAction::SplitDown => Some(Command::SplitDown),
            PaneMenuAction::ForkConversation => Some(Command::ForkConversation),
            PaneMenuAction::Keep | PaneMenuAction::DontKeep => Some(Command::KeepTerminal),
        }
    }
}

/// A row of the pane menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneMenuItem {
    /// What it does.
    pub action: PaneMenuAction,
    /// Its key, as the keymap has it; empty for none.
    pub key: String,
    /// Whether it would do nothing now: drawn dimmed, and not picked.
    pub dimmed: bool,
    /// Whether a divider is drawn above it.
    pub divided: bool,
    /// What a person, or a test, calls it: its label, or `Open port 3000
    /// of build` for a port.
    pub name: Said,
}

/// The pane menu, while it's open.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneMenu {
    /// The pane that was clicked, even if focus moves while the menu is open.
    pub pane: PaneId,
    /// Where the pointer was, in the window: the menu's corner.
    pub at: (f32, f32),
    /// The action selected by the arrow keys, or a positional port row.
    pub selected: Option<PaneMenuSelection>,
    /// Which rows it has.
    pub rows: PaneMenuRows,
}

/// Which rows a pane menu has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneMenuRows {
    /// A terminal pane's rows, including a fork even when it is dimmed.
    Terminal {
        /// Where the link clicked on leads, if the click was on one.
        link: Option<String>,
        /// File path under the pointer when right-clicked in a terminal.
        file_path: Option<FilePathHit>,
        /// The exact source when clicked. A later listing cannot supply it.
        fork: Option<(MachineId, TerminalId)>,
    },
    /// A viewer has no terminal to fork.
    Viewer {
        /// Where the link clicked on leads, if the click was on one.
        link: Option<String>,
    },
    /// The pane's ports not drawn on its bar, from its "+N".
    Ports,
}

/// What a pane was right-clicked on, besides its text.
#[derive(Debug, Default)]
pub struct PaneClicked {
    /// Where the link there leads.
    pub link: Option<String>,
    /// The file it names.
    pub file_path: Option<FilePathHit>,
}

impl PaneMenu {
    /// Where the link the menu was opened on leads, if it was.
    pub fn link(&self) -> Option<&str> {
        match &self.rows {
            PaneMenuRows::Terminal { link, .. } | PaneMenuRows::Viewer { link } => link.as_deref(),
            PaneMenuRows::Ports => None,
        }
    }

    /// The file path the terminal pane menu was opened on, if any.
    pub fn file_path(&self) -> Option<&FilePathHit> {
        match &self.rows {
            PaneMenuRows::Terminal { file_path, .. } => file_path.as_ref(),
            _ => None,
        }
    }

    /// What its first rows do: those for what was clicked on.
    fn clicked_actions(&self) -> Vec<PaneMenuAction> {
        let file = self.file_path().map(|_| PaneMenuAction::OpenFilePath);
        let link = self.link().map(|_| PaneMenuAction::CopyLink);
        file.into_iter().chain(link).collect()
    }
}

impl Workspace {
    /// Close this window's menus, as it loses the focus.
    pub fn close_menus(&mut self) {
        let win = self.win_mut();
        win.pane_menu = None;
        win.sidebar_menu = None;
        win.dropdown = None;
    }

    /// Open the pane menu on `pane`, which was right-clicked at `at`, on
    /// a link to `link` if given, and has the focus; the new-tab menu
    /// closes.
    pub fn open_pane_menu(&mut self, pane: PaneId, at: (f32, f32), link: Option<String>) {
        self.open_pane_menu_on(pane, at, PaneClicked { link, file_path: None });
    }

    /// Open the pane menu on `pane`, right-clicked at `at` on `clicked`.
    pub fn open_pane_menu_on(&mut self, pane: PaneId, at: (f32, f32), clicked: PaneClicked) {
        let PaneClicked { link, file_path } = clicked;
        self.win_mut().new_tab_menu = None;
        self.win_mut().person_card = None;
        let rows = if self.panes.contains_key(&pane) {
            PaneMenuRows::Terminal { link, file_path, fork: self.fork_source(pane).ok() }
        } else {
            PaneMenuRows::Viewer { link }
        };
        self.win_mut().pane_menu = Some(PaneMenu { pane, at, selected: None, rows });
    }

    /// Open the menu of `pane`'s ports not drawn on its bar, whose "+N"
    /// was clicked at `at`.
    pub fn open_ports_menu(&mut self, pane: PaneId, at: (f32, f32)) {
        self.win_mut().new_tab_menu = None;
        self.win_mut().person_card = None;
        let has_rows = !self.ports_menu_items(pane).is_empty();
        self.win_mut().pane_menu = has_rows.then_some(PaneMenu { pane, at, selected: None, rows: PaneMenuRows::Ports });
    }

    /// Each window's open ports menu follows its pane's ports: closed once
    /// the pane closes or its ports fit on its bar, and its selection held
    /// within the remaining rows.
    pub(super) fn refresh_ports_menu(&mut self) {
        let windows: Vec<WindowId> = self.windows.keys().copied().collect();
        for window in windows {
            let Some(PaneMenu { pane, rows: PaneMenuRows::Ports, .. }) =
                self.windows.get(&window).and_then(|w| w.pane_menu.as_ref())
            else {
                continue;
            };
            let len = self.ports_menu_items(*pane).len();
            let Some(win) = self.windows.get_mut(&window) else { continue };
            if len == 0 {
                win.pane_menu = None;
            } else if let Some(menu) = win.pane_menu.as_mut()
                && let Some(PaneMenuSelection::Row(selected)) = menu.selected.as_mut()
            {
                *selected = (*selected).min(len - 1);
            }
        }
    }

    /// The pane menu's rows now: "Copy link" only on a link, "Echo"
    /// only where the app has a voice, "Stop echo" only while it speaks.
    pub fn pane_menu_items(&self) -> Vec<PaneMenuItem> {
        match self.win().pane_menu.as_ref() {
            Some(PaneMenu { pane, rows: PaneMenuRows::Ports, .. }) => self.ports_menu_items(*pane),
            Some(menu) => self.pane_menu_rows(menu),
            None => Vec::new(),
        }
    }

    /// One row for each of `pane`'s ports in "+N"'s menu.
    fn ports_menu_items(&self, pane: PaneId) -> Vec<PaneMenuItem> {
        let Some(p) = &self.seen_pane(pane) else { return Vec::new() };
        let machine = self.machines.get(&p.machine).map_or("", |m| m.name.as_str());
        let bar = crate::model::panebar::bar(self, p);
        let row = |chip: &PortChip| PaneMenuItem {
            action: PaneMenuAction::OpenPort(chip.clone()),
            key: String::new(),
            dimmed: false,
            divided: false,
            name: chip.tooltip(machine),
        };
        ports::in_menu(&bar.ports).iter().map(row).collect()
    }

    /// The pane's own rows.
    fn pane_menu_rows(&self, menu: &PaneMenu) -> Vec<PaneMenuItem> {
        let selection = self.selection_text().is_some();
        // What Echo would read: the selection, or the program's own copy.
        let echoes =
            selection || self.keyboard_pane().and_then(|p| self.panes.get(&p)).is_some_and(|p| p.echo_copy.is_some());
        let typing = self.keyboard_pane().is_some_and(|p| self.takes_typing(p));
        let key = |c: Command| self.keymap.label(c).unwrap_or_default();
        let item = |action: PaneMenuAction, dimmed: bool, divided: bool| {
            let key = match action {
                PaneMenuAction::StopEcho => "Esc".into(),
                _ => action.command().map(key).unwrap_or_default(),
            };
            let name = action.label();
            PaneMenuItem { action, key, dimmed, divided, name }
        };
        let mut items: Vec<PaneMenuItem> =
            menu.clicked_actions().into_iter().map(|action| item(action, false, false)).collect();
        items.push(item(PaneMenuAction::Copy, !selection, !items.is_empty()));
        items.push(item(PaneMenuAction::Paste, !typing, false));
        items.push(item(PaneMenuAction::CreateSnippet, !selection, false));
        if self.echo_available() {
            items.push(item(PaneMenuAction::Echo, !echoes, true));
            if self.echo.echoing().is_some() {
                items.push(item(PaneMenuAction::StopEcho, false, false));
            }
        }
        if self.window_of_block(menu.pane).is_some() {
            items.push(item(PaneMenuAction::Block(Command::OpenInPanes), false, true));
            if self.win().block_panes.of(&super::windows::Shows::Picked) != Some(menu.pane) {
                items.push(item(PaneMenuAction::Block(Command::ChooseTerminal), false, false));
            }
            items.push(item(PaneMenuAction::Block(Command::ShowNothing), false, false));
        } else {
            items.push(item(PaneMenuAction::SplitRight, self.split_check(Axis::Right).is_err(), true));
            items.push(item(PaneMenuAction::SplitDown, self.split_check(Axis::Down).is_err(), false));
        }
        if let PaneMenuRows::Terminal { fork, .. } = &menu.rows {
            let dimmed = fork.is_none() || self.fork_source(menu.pane).ok() != *fork;
            items.push(item(PaneMenuAction::ForkConversation, dimmed, false));
        }
        let kept = self.focused_keep().is_some_and(|(_, _, kept)| kept);
        let action = if kept { PaneMenuAction::DontKeep } else { PaneMenuAction::Keep };
        items.push(item(action, self.keep_check().is_err(), true));
        if matches!(menu.rows, PaneMenuRows::Terminal { .. }) {
            let dimmed = self.handover_source(menu.pane).is_err();
            items.push(item(PaneMenuAction::Handover, dimmed, true));
        }
        items
    }

    /// Move the pane menu's selection by one row, past the dimmed ones,
    /// wrapping (the arrow keys).
    pub fn pane_menu_step(&mut self, by: isize) {
        let items = self.pane_menu_items();
        if items.is_empty() {
            return;
        }
        let Some(menu) = self.win_mut().pane_menu.as_mut() else { return };
        let n = items.len() as isize;
        let mut at = menu.selected_index(&items).map_or(if by > 0 { -1 } else { n }, |s| s as isize);
        for _ in 0..n {
            at = (at + by).rem_euclid(n);
            if !items[at as usize].dimmed {
                menu.select(at as usize, &items);
                return;
            }
        }
    }

    /// Pick the pane menu's row `index` (the selected one, for `None`):
    /// a fork runs here with its captured source. Other actions go to the
    /// window. A dimmed row, or none, does nothing and the menu stays.
    pub fn pane_menu_pick(&mut self, index: Option<usize>) -> Option<PaneMenuAction> {
        let menu = self.win().pane_menu.as_ref()?;
        let items = self.pane_menu_items();
        let item = items.get(index.or_else(|| menu.selected_index(&items))?).filter(|i| !i.dimmed)?;
        let action = item.action.clone();
        let menu = self.win_mut().pane_menu.take()?;
        if action == PaneMenuAction::ForkConversation {
            if let PaneMenuRows::Terminal { fork: Some((machine, terminal)), .. } = menu.rows {
                let _ = self.run_checked(|w| w.fork_conversation(machine, terminal));
            }
            return None;
        }
        Some(action)
    }
}

impl Workspace {
    /// The pane menu for `state` (`pane_menu`), while it's open, else null: the
    /// pane it was opened on, where, its rows as they are labelled with their
    /// keys and whether each is dimmed, and the row the arrow keys are on.
    pub fn pane_menu_json(&self) -> serde_json::Value {
        use serde_json::json;
        let Some(menu) = &self.win().pane_menu else { return serde_json::Value::Null };
        let items = self.pane_menu_items();
        let selected = menu.selected_index(&items);
        let items: Vec<_> = items
            .iter()
            .map(|i| json!({"label": self.languages.show(&i.action.label()).text(), "key": i.key, "dimmed": i.dimmed}))
            .collect();
        json!({"pane": menu.pane.to_string(), "x": menu.at.0, "y": menu.at.1, "items": items, "selected": selected})
    }
}

#[cfg(test)]
mod tests;
