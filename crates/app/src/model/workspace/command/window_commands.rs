//! The app's windows: one opened, closed, stepped to or gone to, and a tab
//! moved to one.

use super::super::super::commands::Command;
use super::super::super::layout::{TabId, WindowId};
use super::super::Workspace;

impl Workspace {
    /// What `command`, a window's, does.
    pub(super) fn window_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::NewWindow => self.new_window().map(drop),
            Command::CloseWindow => self.close_window_command(args),
            Command::NextWindow => self.step_window(1).map(drop),
            Command::PreviousWindow => self.step_window(-1).map(drop),
            Command::FocusWindow => self.focus_window_command(args),
            Command::TabToNewWindow => self.tab_to_new_window_command(args),
            Command::TabToWindow => self.tab_to_window_command(args),
            _ => unreachable!("only a window's commands reach `window_command`"),
        }
    }

    /// `window.close [window]`: the one named, else this one.
    fn close_window_command(&mut self, args: &[String]) -> Result<(), String> {
        let window = match args.first() {
            Some(w) => Some(WindowId::parse(w).ok_or("there's no such window")?),
            None => None,
        };
        self.close_window(window)
    }

    /// `window.focus <window>`.
    fn focus_window_command(&mut self, args: &[String]) -> Result<(), String> {
        match args.first().and_then(|w| WindowId::parse(w)) {
            Some(w) => self.focus_window(w),
            None => Err("go to which window? `window.focus` needs one (`w2`)".into()),
        }
    }

    /// `tab.to-new-window [tab]`: the one named, else the one shown.
    fn tab_to_new_window_command(&mut self, args: &[String]) -> Result<(), String> {
        let tab = match args.first() {
            Some(t) => Some(TabId::parse(t).ok_or("there's no such tab")?),
            None => None,
        };
        self.tab_to_new_window(tab).map(drop)
    }

    /// `tab.to-window <window> [tab]`: the one named, else the one shown.
    fn tab_to_window_command(&mut self, args: &[String]) -> Result<(), String> {
        let window = args.first().and_then(|w| WindowId::parse(w)).ok_or("move it to which window? (`w2`)")?;
        let tab = match args.get(1) {
            Some(t) => TabId::parse(t).ok_or("there's no such tab")?,
            None => self.layout.active().map(|t| t.id).ok_or("there's no tab to move")?,
        };
        self.move_tab_to(tab, window)
    }
}
