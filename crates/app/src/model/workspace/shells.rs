//! Helper shells side panel state and interactions on [`Workspace`]:
//! pane bar button counts, opening 1 shell straight into read-only logs or
//! multiple shells into a picker list, refreshing output while open, and
//! promoting a viewed shell into a full interactive pane on click.

use super::super::layout::PaneId;
use super::super::machines::{MachineId, Place};
use super::super::pane::Pane;
use super::super::shells::{
    Button, Hit, SHELL_HISTORY_LINES, ShellAction, ShellItem, ShellKey, ShellLog, ShellPanel, View,
    has_reachable_parent, helpers_in,
};
use super::end_question::onlooker::Onlooker;
use super::ending::{EndFor, ShellTarget};
use super::{Effect, Workspace};
use crate::language::messages::{ending, refusals};
use crate::language::{Said, Theirs};
use crate::model::layout_card::Asked;
use crate::model::machines::SessionView;
use std::time::Instant;
use yori_client::orchestrate::ScreenText;
use yori_client::{Terminal, TerminalId};

impl Workspace {
    /// The shells button for `pane`'s bar, if this pane's terminal has any
    /// helper terminals (`Terminal::parent`).
    pub fn shells_button(&self, pane: &Pane) -> Option<Button> {
        let key = shell_key_of(pane)?;
        let items = self.shells_items_for(&key);
        if items.is_empty() {
            return None;
        }
        let running = items.iter().filter(|i| i.running).count();
        Some(Button { running, total: items.len(), pressed: self.shells_pressed(&key) })
    }

    /// Helpers of `key.parent` in `key.session` on `key.machine`, running first.
    pub fn shells_items_for(&self, key: &ShellKey) -> Vec<ShellItem> {
        let Some(machine) = self.machines.get(&key.machine) else { return Vec::new() };
        let Some(session) = machine.sessions.iter().find(|s| s.id == key.session) else { return Vec::new() };
        let role = self.role(&Place::new(key.machine.clone(), key.session.clone()));
        let reachable = !self.dulled(&key.machine);
        helpers_in(session, &key.parent, role, reachable)
    }

    /// Whether the sidebar leaves out terminal `t` of session `s`: a helper
    /// no pane shows, reached from its parent's bar instead. Never one whose
    /// parent can't be opened, which nothing else would lead to.
    pub fn helper_hidden(&self, machine: &MachineId, s: &SessionView, t: &Terminal) -> bool {
        has_reachable_parent(s, t)
            && !self.panes.values().any(|p| &p.machine == machine && p.terminal.as_ref() == Some(&t.id))
    }

    /// The shells panel currently shown in this window, if one is open for the
    /// focused pane and still has at least one helper.
    pub fn shells_shown(&self) -> Option<ShellPanel> {
        self.shells_shown_in(self.layout.current())
    }

    /// As [`Workspace::shells_shown`], in window `window`.
    pub(super) fn shells_shown_in(&self, window: crate::model::layout::WindowId) -> Option<ShellPanel> {
        let panel = self.view_of(window)?.shells.as_ref()?;
        let focused = self.panes.get(&self.layout.active_in(window)?.stored_focus())?;
        if shell_key_of(focused).as_ref() != Some(&panel.key) {
            return None;
        }
        let items = self.shells_items_for(&panel.key);
        if items.is_empty() {
            return None;
        }
        let mut shown = panel.clone();
        if let View::Log(ref id) = shown.view
            && !items.iter().any(|item| &item.terminal == id)
        {
            shown.view = View::List;
            shown.scroll = 0.0;
        }
        Some(shown)
    }

    /// Cached read-only log for `(machine, terminal)`, if any.
    pub fn shell_log(&self, machine: &MachineId, terminal: &TerminalId) -> Option<&ShellLog> {
        self.shells_cache.get(machine, terminal)
    }

    /// Clicking `pane`'s shells button: toggles closed when already open for
    /// this pane, otherwise focuses the pane, closes any open chat panel, and
    /// opens the single shell's read-only log (1 helper) or the list (2+).
    pub fn shells_button_click(&mut self, pane: PaneId) {
        let Some(key) = self.panes.get(&pane).and_then(shell_key_of) else { return };
        if self.shells_pressed(&key) {
            self.win_mut().shells = None;
            self.version += 1;
            self.relayout();
            return;
        }
        let items = self.shells_items_for(&key);
        if items.is_empty() || self.place_for(Asked::shells()).is_err() {
            return;
        }
        self.focus(pane);
        self.close_chat_in_window();
        let view = if items.len() == 1 {
            let terminal = items[0].terminal.clone();
            self.queue_shell_read(key.machine.clone(), terminal.clone(), Instant::now());
            View::Log(terminal)
        } else {
            View::List
        };
        self.win_mut().shells = Some(ShellPanel { key, view, scroll: 0.0 });
        self.version += 1;
        self.relayout();
    }

    /// Handles a click inside the open shells side panel.
    pub fn shells_click(&mut self, hit: Hit) -> Result<(), Said> {
        let Some(panel) = self.shells_shown() else { return Ok(()) };
        match hit {
            Hit::Button(pane) => self.shells_button_click(pane),
            Hit::Body | Hit::Heading => {}
            Hit::Close => self.close_shells(),
            Hit::Back => self.shells_back(),
            Hit::Pick(index) => self.pick_shell(&panel, index),
            Hit::Open => self.open_shell(panel)?,
            cleanup => self.shells_cleanup_click(&panel, cleanup),
        }
        Ok(())
    }

    fn shells_cleanup_click(&mut self, panel: &ShellPanel, hit: Hit) {
        match hit {
            Hit::EndRow(index) => self.end_shell_at(panel, index),
            Hit::RemoveRow(index) => self.remove_shell_at(panel, index),
            Hit::EndViewed => self.end_viewed_shell(panel),
            Hit::RemoveViewed => self.remove_viewed_shell(panel),
            Hit::ClearExited => self.clear_exited_shells(panel),
            _ => {}
        }
    }

    fn close_shells(&mut self) {
        self.win_mut().shells = None;
        self.version += 1;
        self.relayout();
    }

    fn shells_back(&mut self) {
        if let Some(p) = self.win_mut().shells.as_mut() {
            p.view = View::List;
            p.scroll = 0.0;
        }
        self.version += 1;
    }

    fn pick_shell(&mut self, panel: &ShellPanel, index: usize) {
        let items = self.shells_items_for(&panel.key);
        let Some(item) = items.get(index) else { return };
        let terminal = item.terminal.clone();
        if let Some(p) = self.win_mut().shells.as_mut() {
            p.view = View::Log(terminal.clone());
            p.scroll = 0.0;
        }
        self.queue_shell_read(panel.key.machine.clone(), terminal, Instant::now());
        self.version += 1;
    }

    fn open_shell(&mut self, panel: ShellPanel) -> Result<(), Said> {
        let View::Log(terminal) = panel.view else { return Ok(()) };
        let saved = self.win_mut().shells.take();
        self.relayout();
        if let Err(why) = self.open_terminal(panel.key.machine.as_str(), panel.key.session.as_str(), terminal.as_str())
        {
            self.win_mut().shells = saved;
            self.relayout();
            return Err(why);
        }
        self.version += 1;
        Ok(())
    }

    fn end_shell_at(&mut self, panel: &ShellPanel, index: usize) {
        let items = self.shells_items_for(&panel.key);
        if let Some(item) = items.into_iter().nth(index) {
            self.request_end_shell(&panel.key, item);
        }
    }

    fn end_viewed_shell(&mut self, panel: &ShellPanel) {
        let View::Log(terminal) = &panel.view else { return };
        let items = self.shells_items_for(&panel.key);
        if let Some(item) = items.into_iter().find(|i| &i.terminal == terminal) {
            self.request_end_shell(&panel.key, item);
        }
    }

    fn request_end_shell(&mut self, key: &ShellKey, item: ShellItem) {
        if item.action != Some(ShellAction::End) {
            return;
        }
        if self.strip.endings.list.iter().any(|e| e.machine == key.machine && e.terminal == item.terminal) {
            return;
        }
        let target = ShellTarget {
            machine: key.machine.clone(),
            session: self.session_name_of(&key.machine, &key.session),
            terminal: item.terminal,
            what: item.name,
        };
        let onlookers = self.on_it(&target.machine, &target.terminal);
        if onlookers.is_empty() {
            self.end_from_shells(target, Vec::new());
        } else {
            self.ask_to_end_shell(target, onlookers);
        }
    }

    /// Sends a checked end for a helper shell requested from the shells panel.
    pub(super) fn end_from_shells(&mut self, target: ShellTarget, named: Vec<Onlooker>) {
        let ShellTarget { machine, session, terminal, what } = target;
        self.start_ending(machine, terminal, EndFor::Shell { session, what }, named);
    }

    fn remove_shell_at(&mut self, panel: &ShellPanel, index: usize) {
        let items = self.shells_items_for(&panel.key);
        let remaining = items.len();
        let Some(item) = items.into_iter().nth(index) else { return };
        if item.action != Some(ShellAction::Remove) {
            return;
        }
        self.remove_shell_terminal(&panel.key.machine, item.terminal);
        if remaining <= 1 {
            self.close_shells();
        }
    }

    fn remove_viewed_shell(&mut self, panel: &ShellPanel) {
        let View::Log(terminal) = &panel.view else { return };
        let items = self.shells_items_for(&panel.key);
        let remaining = items.len();
        let Some(item) = items.into_iter().find(|i| &i.terminal == terminal) else { return };
        if item.action != Some(ShellAction::Remove) {
            return;
        }
        self.remove_shell_terminal(&panel.key.machine, item.terminal);
        if remaining <= 1 {
            self.close_shells();
        } else {
            self.shells_back();
        }
    }

    fn clear_exited_shells(&mut self, panel: &ShellPanel) {
        let items = self.shells_items_for(&panel.key);
        let total = items.len();
        let removable: Vec<TerminalId> =
            items.into_iter().filter(|i| i.action == Some(ShellAction::Remove)).map(|i| i.terminal).collect();
        if removable.is_empty() {
            return;
        }
        let all = removable.len() == total;
        for terminal in removable {
            self.remove_shell_terminal(&panel.key.machine, terminal);
        }
        if all {
            self.close_shells();
        }
    }

    fn remove_shell_terminal(&mut self, machine: &MachineId, terminal: TerminalId) {
        self.shells_cache.remove(machine, &terminal);
        self.effects.push(Effect::Remove { machine: machine.clone(), terminal });
        self.version += 1;
    }

    fn session_name_of(&self, machine: &MachineId, session: &yori_client::SessionId) -> Said {
        self.sessions_of(machine)
            .iter()
            .find(|s| &s.id == session)
            .map_or_else(|| ending::this_session().into(), |s| Theirs::name(&s.name).into())
    }

    /// Scrolls the open shells side panel by `delta`, clamped to `[0.0, most]`.
    pub fn shells_scroll(&mut self, delta: f32, most: f32) {
        let Some(panel) = self.win_mut().shells.as_mut() else { return };
        panel.scroll = (panel.scroll + delta).clamp(0.0, most.max(0.0));
    }

    /// Closes the shells side panel when the window is too narrow for it.
    pub(super) fn shells_without_room(&mut self) {
        if self.win().shells.is_some() {
            self.win_mut().shells = None;
            self.say_short(refusals::no_room_for_shells(), refusals::no_room_for_shells_short());
        }
    }

    /// Closes any open shells panel in the active window (called when opening
    /// the chat panel, which shares the right-side slot).
    pub(super) fn close_shells_in_window(&mut self) {
        self.win_mut().shells = None;
    }

    /// Periodic refresh for an open read-only shell log: queues a read when
    /// due and returns the next wake instant while a running shell is viewed.
    pub fn shells_turn(&mut self, now: Instant) -> Option<Instant> {
        let panel = self.shells_shown()?;
        let View::Log(terminal) = panel.view else { return None };
        let items = self.shells_items_for(&panel.key);
        let running = items.iter().any(|i| i.terminal == terminal && i.running);
        let loaded = self.shells_cache.get(&panel.key.machine, &terminal).is_some_and(|l| l.loaded);
        if !running && loaded {
            return None;
        }
        if self.shells_cache.is_in_flight(&panel.key.machine, &terminal) {
            return None;
        }
        if let Some(due) = self.shells_cache.next_due(&panel.key.machine, &terminal)
            && due > now
        {
            return Some(due);
        }
        self.queue_shell_read(panel.key.machine, terminal, now);
        None
    }

    /// Stores a completed read-only shell read from the bridge.
    pub fn on_shell_read(
        &mut self,
        machine: &MachineId,
        terminal: &TerminalId,
        result: Result<ScreenText, Said>,
    ) -> bool {
        self.shells_cache.finish_read(machine.clone(), terminal.clone(), result, Instant::now());
        self.shells_shown().is_some_and(|p| p.key.machine == *machine && p.view == View::Log(terminal.clone()))
    }

    fn shells_pressed(&self, key: &ShellKey) -> bool {
        self.shells_shown().is_some_and(|p| &p.key == key)
    }

    fn close_chat_in_window(&mut self) {
        if let Some((chat_key, _)) = self.chat_shown() {
            self.win_mut().chat.close(&chat_key);
        }
    }

    fn queue_shell_read(&mut self, machine: MachineId, terminal: TerminalId, now: Instant) {
        if self.shells_cache.is_in_flight(&machine, &terminal) {
            return;
        }
        self.shells_cache.begin_read(machine.clone(), terminal.clone(), now);
        self.effects.push(Effect::ReadShell { machine, terminal, history: SHELL_HISTORY_LINES });
    }
}

fn shell_key_of(pane: &Pane) -> Option<ShellKey> {
    Some(ShellKey { machine: pane.machine.clone(), session: pane.session.clone()?, parent: pane.terminal.clone()? })
}

#[cfg(test)]
mod tests;
