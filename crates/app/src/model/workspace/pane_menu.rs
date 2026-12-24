//! The pane menu: a right click in a pane opens it at the
//! pointer: "Copy link" first when the click is on a link, "Copy", "Paste",
//! "Create snippet", "Echo", "Stop echo" while the voice speaks, "Split
//! right" and "Split down", then "Keep terminal" (or "Don't keep terminal"
//! for a kept one), each dimmed where its command would do nothing. A pane bar's "+N" after its port
//! chips opens it with the ports not drawn instead, one row each.

use super::Workspace;
use crate::language::messages::{commands, panes};
use crate::language::{Said, Theirs};
use crate::model::commands::Command;
use crate::model::layout::{Axis, PaneId, WindowId};
use crate::model::panebar::ports::{self, PortChip};

/// One thing the pane menu offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneMenuAction {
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
    /// `pane.split-right`.
    SplitRight,
    /// `pane.split-down`.
    SplitDown,
    /// `terminal.keep`, on a terminal not kept.
    Keep,
    /// `terminal.keep`, on a kept one: "Don't keep terminal".
    DontKeep,
    /// Open a port of the pane's machine in the browser, as its chip does.
    OpenPort(PortChip),
}

impl PaneMenuAction {
    /// What its row says: a port as its chip says it.
    pub fn label(&self) -> Said {
        let label = match self {
            PaneMenuAction::Copy => return Command::Copy.title(),
            PaneMenuAction::Paste => return Command::Paste.title(),
            PaneMenuAction::OpenPort(chip) => return Theirs::number(chip.text()).into(),
            PaneMenuAction::CopyLink => panes::copy_link(),
            PaneMenuAction::CreateSnippet => return Command::CreateSnippet.title(),
            PaneMenuAction::Echo => panes::echo(),
            PaneMenuAction::StopEcho => panes::stop_echo(),
            PaneMenuAction::SplitRight => return Command::SplitRight.title(),
            PaneMenuAction::SplitDown => return Command::SplitDown.title(),
            PaneMenuAction::Keep => return Command::KeepTerminal.title(),
            PaneMenuAction::DontKeep => commands::dont_keep_terminal(),
        };
        label.into()
    }

    /// The command it runs; "Stop echo" has none (Escape stops it),
    /// nor "Copy link" (the window copies the menu's link), nor a port
    /// (the pane's own, opened as its chip is).
    pub fn command(&self) -> Option<Command> {
        match self {
            PaneMenuAction::CopyLink | PaneMenuAction::OpenPort(_) => None,
            PaneMenuAction::Copy => Some(Command::Copy),
            PaneMenuAction::Paste => Some(Command::Paste),
            PaneMenuAction::CreateSnippet => Some(Command::CreateSnippet),
            PaneMenuAction::Echo => Some(Command::EchoSelection),
            PaneMenuAction::StopEcho => None,
            PaneMenuAction::SplitRight => Some(Command::SplitRight),
            PaneMenuAction::SplitDown => Some(Command::SplitDown),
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
    /// The pane that was clicked: it has the focus, and each item acts on it.
    pub pane: PaneId,
    /// Where the pointer was, in the window: the menu's corner.
    pub at: (f32, f32),
    /// The row the arrow keys are on, if they have moved.
    pub selected: Option<usize>,
    /// Which rows it has.
    pub rows: PaneMenuRows,
}

/// Which rows a pane menu has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneMenuRows {
    /// The pane's own, from a right click: "Copy link" first on a link to
    /// `link`.
    Pane {
        /// Where the link clicked on leads, if the click was on one.
        link: Option<String>,
    },
    /// The pane's ports not drawn on its bar, from its "+N".
    Ports,
}

impl PaneMenu {
    /// Where the link the menu was opened on leads, if it was.
    pub fn link(&self) -> Option<&str> {
        match &self.rows {
            PaneMenuRows::Pane { link } => link.as_deref(),
            PaneMenuRows::Ports => None,
        }
    }
}

impl Workspace {
    /// Open the pane menu on `pane`, which was right-clicked at `at`, on
    /// a link to `link` if given, and has the focus; the new-tab menu
    /// closes.
    pub fn open_pane_menu(&mut self, pane: PaneId, at: (f32, f32), link: Option<String>) {
        self.win_mut().new_tab_menu = None;
        self.win_mut().person_card = None;
        self.win_mut().pane_menu = Some(PaneMenu { pane, at, selected: None, rows: PaneMenuRows::Pane { link } });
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
                && let Some(selected) = menu.selected.as_mut()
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
            _ => self.pane_menu_rows(),
        }
    }

    /// One row for each of `pane`'s ports in "+N"'s menu.
    fn ports_menu_items(&self, pane: PaneId) -> Vec<PaneMenuItem> {
        let Some(p) = self.panes.get(&pane) else { return Vec::new() };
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
    fn pane_menu_rows(&self) -> Vec<PaneMenuItem> {
        let selection = self.selection_text().is_some();
        // What Echo would read: the selection, or the program's own copy.
        let echoes =
            selection || self.layout.focused().and_then(|p| self.panes.get(&p)).is_some_and(|p| p.echo_copy.is_some());
        let typing = self.layout.focused().is_some_and(|p| self.takes_typing(p));
        let key = |c: Command| self.keymap.label(c).unwrap_or_default();
        let item = |action: PaneMenuAction, dimmed: bool, divided: bool| {
            let key = match action {
                PaneMenuAction::StopEcho => "Esc".into(),
                _ => action.command().map(key).unwrap_or_default(),
            };
            let name = action.label();
            PaneMenuItem { action, key, dimmed, divided, name }
        };
        let link = self.win().pane_menu.as_ref().is_some_and(|m| m.link().is_some());
        let mut items: Vec<PaneMenuItem> =
            link.then(|| item(PaneMenuAction::CopyLink, false, false)).into_iter().collect();
        items.push(item(PaneMenuAction::Copy, !selection, link));
        items.push(item(PaneMenuAction::Paste, !typing, false));
        items.push(item(PaneMenuAction::CreateSnippet, !selection, false));
        if self.echo_available() {
            items.push(item(PaneMenuAction::Echo, !echoes, true));
            if self.echo.echoing().is_some() {
                items.push(item(PaneMenuAction::StopEcho, false, false));
            }
        }
        items.push(item(PaneMenuAction::SplitRight, self.split_check(Axis::Right).is_err(), true));
        items.push(item(PaneMenuAction::SplitDown, self.split_check(Axis::Down).is_err(), false));
        // After "Split down"; dimmed where there's nothing to keep.
        let kept = self.focused_keep().is_some_and(|(_, _, kept)| kept);
        let action = if kept { PaneMenuAction::DontKeep } else { PaneMenuAction::Keep };
        items.push(item(action, self.keep_check().is_err(), true));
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
        let mut at = menu.selected.map_or(if by > 0 { -1 } else { n }, |s| s as isize);
        for _ in 0..n {
            at = (at + by).rem_euclid(n);
            if !items[at as usize].dimmed {
                menu.selected = Some(at as usize);
                return;
            }
        }
    }

    /// Pick the pane menu's row `index` (the selected one, for `None`):
    /// the menu closes and its action is returned for the window to run;
    /// a dimmed row, or none, does nothing and the menu stays.
    pub fn pane_menu_pick(&mut self, index: Option<usize>) -> Option<PaneMenuAction> {
        let menu = self.win().pane_menu.as_ref()?;
        let items = self.pane_menu_items();
        let item = items.get(index.or(menu.selected)?).filter(|i| !i.dimmed)?;
        let action = item.action.clone();
        self.win_mut().pane_menu = None;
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
        let items: Vec<_> = items
            .iter()
            .map(|i| json!({"label": self.languages.show(&i.action.label()).text(), "key": i.key, "dimmed": i.dimmed}))
            .collect();
        json!({"pane": menu.pane.to_string(), "x": menu.at.0, "y": menu.at.1, "items": items, "selected": menu.selected})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::workspace::tests::connected_one;

    #[test]
    fn the_pane_menu_keeps_its_terminal_or_no_longer_keeps_it() {
        // After "Split down", saying what it will do.
        let (mut w, pane) = connected_one();
        let last = |w: &Workspace| w.pane_menu_items().last().map(|i| (i.action.clone(), i.dimmed, i.divided)).unwrap();
        w.open_pane_menu(pane, (10.0, 10.0), None);
        assert_eq!(last(&w), (PaneMenuAction::Keep, false, true));
        assert_eq!(PaneMenuAction::Keep.command(), Some(Command::KeepTerminal));
        let id = w.panes[&pane].terminal.clone().unwrap();
        let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
        for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| t.id == id) {
            t.keep = true;
        }
        w.on_sessions(sessions);
        assert_eq!(last(&w), (PaneMenuAction::DontKeep, false, true));
        assert_eq!(PaneMenuAction::DontKeep.label().in_english(), "Don't keep terminal");
        // Ended: nothing to keep.
        w.on_pane_event(pane, yori_client::Event::Exited(Some(0)));
        assert_eq!(last(&w), (PaneMenuAction::DontKeep, true, true));
    }

    #[test]
    fn the_pane_menu_dims_what_would_do_nothing_and_lists_stop_echo_only_while_it_speaks() {
        let (mut w, pane) = connected_one();
        w.open_pane_menu(pane, (300.0, 200.0), None);
        let rows = |w: &Workspace| -> Vec<(String, bool)> {
            w.pane_menu_items().iter().map(|i| (i.name.in_english(), i.dimmed)).collect()
        };
        let owned = |rows: &[(&str, bool)]| -> Vec<(String, bool)> {
            rows.iter().map(|(name, dimmed)| (name.to_string(), *dimmed)).collect()
        };
        assert_eq!(
            rows(&w),
            owned(&[
                ("Copy", true),
                ("Paste", false),
                ("Create snippet", true),
                ("Echo", true),
                ("Split right", false),
                ("Split down", false),
                ("Keep terminal", false)
            ])
        );
        let items = w.pane_menu_items();
        assert_eq!(items[0].key, "⌘C");
        assert_eq!(items[4].key, "⌘D");
        assert!(items[3].divided && items[4].divided && !items[1].divided && !items[2].divided);

        // A dimmed row isn't picked: the menu stays.
        assert_eq!(w.pane_menu_pick(Some(0)), None);
        assert!(w.win().pane_menu.is_some());
        // The arrows skip the dimmed rows and wrap.
        w.pane_menu_step(1);
        assert_eq!(w.win().pane_menu.as_ref().unwrap().selected, Some(1));
        w.pane_menu_step(1);
        assert_eq!(w.win().pane_menu.as_ref().unwrap().selected, Some(4));
        w.pane_menu_step(-1);
        w.pane_menu_step(-1);
        assert_eq!(w.win().pane_menu.as_ref().unwrap().selected, Some(6), "wrapped to the last, Keep terminal");

        w.panes.get_mut(&pane).unwrap().screen.feed(b"some words");
        w.run(Command::SelectAll, &[]).unwrap();
        assert_eq!(rows(&w)[0], ("Copy".to_string(), false));
        assert_eq!(rows(&w)[2], ("Create snippet".to_string(), false));
        assert_eq!(w.pane_menu_pick(Some(3)), Some(PaneMenuAction::Echo));
        assert!(w.win().pane_menu.is_none());
        w.run(Command::EchoSelection, &[]).unwrap();
        w.open_pane_menu(pane, (300.0, 200.0), None);
        assert_eq!(rows(&w)[4], ("Stop echo".to_string(), false));
        assert_eq!(w.pane_menu_items()[4].key, "Esc");
        assert_eq!(w.pane_menu_pick(Some(4)), Some(PaneMenuAction::StopEcho));
    }

    #[test]
    fn a_right_click_on_a_link_puts_copy_link_first_with_a_divider_under_it() {
        let (mut w, pane) = connected_one();
        w.open_pane_menu(pane, (10.0, 10.0), Some("https://example.com/a".into()));
        let items = w.pane_menu_items();
        let first: Vec<_> = items[..3].iter().map(|i| (i.name.in_english(), i.dimmed, i.divided)).collect();
        assert_eq!(
            first,
            [("Copy link", false, false), ("Copy", true, true), ("Paste", false, false)]
                .map(|(name, dimmed, divided)| (name.to_string(), dimmed, divided))
        );
        assert_eq!(items[0].key, "", "no key copies a link");
        assert_eq!(w.pane_menu_pick(Some(0)), Some(PaneMenuAction::CopyLink));
        assert_eq!(PaneMenuAction::CopyLink.command(), None);
        // Elsewhere, the menu is as it was.
        w.open_pane_menu(pane, (10.0, 10.0), None);
        assert_eq!(w.pane_menu_items()[0].action, PaneMenuAction::Copy);
    }
}
