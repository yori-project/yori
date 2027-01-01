//! The app's windows on this device: up to
//! [`MAX_WINDOWS`], each the same app with its own sidebar, strip and
//! panes, holding some of this device's open tabs. Which window holds a tab
//! is this device's own, never in a structure, never sent.
//!
//! Each window's own is a [`WindowState`] in [`Workspace::windows`], keyed
//! by its id: its size and place, its sidebar, the strip's scroll, its
//! geometry and zoom, whether it is focused and shown, and what is open over
//! it (Jump anywhere, a menu, a question, the Share dialog, the SSH card,
//! the footer's last refusal). Nothing of one window is ever another's.
//! Which window the person acts in is only an id
//! ([`Layout::current`]): the app sets it for each event to the window the
//! event came from, and moving it copies or closes nothing.

mod block_panes;
mod block_state;
mod groups;
mod saved;
mod terminal_windows;
mod window_state;

use super::super::layout::{MAX_WINDOWS, WindowId};
use super::*;
use crate::language::messages::panes;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::layout_card;
pub(super) use block_panes::Shows;
pub(super) use block_state::BlockState;
pub use block_state::Change;
pub use window_state::WindowState;

/// How far a new window opens down and right of the one it came from,
/// where the platform places windows.
pub const CASCADE: i32 = 24;

impl Workspace {
    /// The window the person acts in now: what a command, a key or a click
    /// acts on.
    pub fn win(&self) -> &WindowState {
        static GONE: std::sync::OnceLock<WindowState> = std::sync::OnceLock::new();
        match self.windows.get(&self.layout.current()) {
            Some(w) => w,
            // Never: a window is in the map from opening to closing. Read as
            // a window with nothing in it rather than failing.
            None => GONE.get_or_init(|| WindowState::opened_from(&WindowState::blank())),
        }
    }

    /// The window the person acts in now, to change.
    pub fn win_mut(&mut self) -> &mut WindowState {
        let current = self.layout.current();
        self.windows.entry(current).or_insert_with(WindowState::blank)
    }

    /// Window `window`'s own.
    pub fn view_of(&self, window: WindowId) -> Option<&WindowState> {
        self.windows.get(&window)
    }

    /// Change what window `window` has of its own.
    pub fn change_view(&mut self, window: WindowId, f: impl FnOnce(&mut WindowState)) {
        if let Some(v) = self.windows.get_mut(&window) {
            f(v);
        }
    }

    /// Act in window `window` from now on: only which window is meant
    /// changes; every window keeps all of its own, open menus included.
    pub fn enter(&mut self, window: WindowId) -> bool {
        self.windows.contains_key(&window) && self.layout.set_current(window)
    }

    /// The windows, in the order they were opened, each with its own.
    pub fn windows(&self) -> impl Iterator<Item = (WindowId, &WindowState)> {
        self.layout.windows().iter().filter_map(|w| Some((*w, self.windows.get(w)?)))
    }

    /// The window that has the system's focus, if one of the app's does.
    pub fn focused_window(&self) -> Option<WindowId> {
        self.windows().find(|(_, v)| v.window_focused).map(|(w, _)| w)
    }

    /// The window things happening of themselves are about (a refusal from
    /// a daemon, a notice): the focused one, else the one focused last.
    pub fn front_window(&self) -> WindowId {
        self.focused_window().or_else(|| self.layout.recent().first().copied()).unwrap_or(self.layout.current())
    }

    /// Forget window `window` (not the last): its own goes with it.
    fn forget_window(&mut self, window: WindowId) {
        self.let_go_of_blocks(window, |_| true);
        if let Some(draft) = self.windows.remove(&window).and_then(|view| view.handover) {
            use crate::model::handover::protocol::{Call, Key, Request};
            let key = Key { window, generation: draft.generation };
            self.effects.push(Effect::Handover(Call { key, request: Request::Forget }));
        }
        self.layout.close_window(window);
    }

    /// A new window, its own copied from the current one (its size, its
    /// sidebar), not focused yet; the current window stays current. `None`
    /// past the bound.
    fn open_view(&mut self) -> Result<WindowId, Said> {
        let Some(id) = self.layout.new_window() else {
            return Err(refusals::too_many_windows(Theirs::number(MAX_WINDOWS)).into());
        };
        let state = WindowState::opened_from(self.win());
        self.windows.insert(id, state);
        self.arrange_groups(id);
        Ok(id)
    }

    /// ⌘N: a new window with a new session in
    /// it, which takes the focus.
    pub fn new_window(&mut self) -> Result<WindowId, Said> {
        // Refused as a new session is, before any window opens.
        self.machines.starred_now()?;
        self.place_for(layout_card::Asked::terminal())?;
        let from = self.layout.current();
        let id = self.open_view()?;
        self.enter(id);
        if let Err(why) = self.new_session(Run::Shell) {
            self.enter(from);
            self.forget_window(id);
            return Err(why);
        }
        self.bring(id);
        self.layout_changed = true;
        Ok(id)
    }

    /// `tab.to-new-window`: tab `tab` (else the one shown) in a new
    /// window of its own, which takes the focus.
    pub fn tab_to_new_window(&mut self, tab: Option<TabId>) -> Result<WindowId, Said> {
        self.tab_to_new_window_at(tab, None)
    }

    /// As [`Workspace::tab_to_new_window`], the new window at `position`
    /// (where the platform places windows) rather than down and right of
    /// the one it came from: a tab dragged out lands under the pointer.
    pub fn tab_to_new_window_at(&mut self, tab: Option<TabId>, position: Option<(i32, i32)>) -> Result<WindowId, Said> {
        let tab = tab.or(self.layout.active().map(|t| t.id)).ok_or(refusals::no_tab())?;
        let from = self.layout.window_of(tab).ok_or(refusals::tab_closed())?;
        if self.layout.tabs_in(from).len() < 2 {
            return Err(refusals::only_tab().into());
        }
        self.enter(from);
        self.place_for(layout_card::Asked::tab())?;
        let id = self.open_view()?;
        if let Some(p) = position {
            self.change_view(id, |v| v.window_position = Some(p));
        }
        self.move_tab_to(tab, id)?;
        Ok(id)
    }

    /// `tab.to-window`: tab `tab` to window `to`, shown there,
    /// and that window comes forward. Never refused for its session: which
    /// window holds a tab is this device's own. The window it left closes
    /// if that was its last tab.
    pub fn move_tab_to(&mut self, tab: TabId, to: WindowId) -> Result<(), Said> {
        let from = self.layout.window_of(tab).ok_or(refusals::tab_closed())?;
        if !self.layout.windows().contains(&to) {
            return Err(refusals::no_such_window().into());
        }
        if from == to {
            return Ok(());
        }
        self.place_in(to, layout_card::Asked::tab())?;
        if self.win().zoomed.is_some_and(|z| self.layout.tab(tab).is_some_and(|t| t.root.contains(z))) {
            self.win_mut().zoomed = None;
        }
        self.prepare_tab_choice(to);
        if self.strip.settings == Some(tab) {
            self.layouts.copies.editor = Default::default();
        }
        self.layout.move_to_window(tab, to);
        self.settle_terminal_windows();
        self.enter(to);
        self.bring(to);
        self.close_empty_windows();
        self.relayout();
        self.layout_changed = true;
        Ok(())
    }

    /// `window.close`: close window `window` (else the
    /// current one) with its tabs, as ⌘W closes each pane; asked first when
    /// any terminal would end ("Close 4 tabs? 3 terminals end."). The last
    /// window isn't closed here: closing it quits, the app's to do.
    pub fn close_window(&mut self, window: Option<WindowId>) -> Result<(), Said> {
        let window = window.unwrap_or(self.layout.current());
        if !self.layout.windows().contains(&window) {
            return Err(refusals::no_such_window().into());
        }
        if self.layout.windows().len() < 2 {
            return Err(refusals::only_window().into());
        }
        if self.has_settings(window) && self.draft_holds(super::AfterDraft::CloseWindow(window)) {
            return Ok(());
        }
        if self.handover_holds_window_close(window) {
            return Ok(());
        }
        let tabs: Vec<TabId> = self.layout.tabs_in(window).iter().map(|t| t.id).collect();
        let ending = tabs
            .iter()
            .filter_map(|t| self.layout.tab(*t))
            .flat_map(|t| t.root.panes())
            .filter(|p| matches!(self.closing(*p), super::tabs::Closing::End(_)))
            .count();
        if ending == 0 {
            return self.close_window_now(window);
        }
        let (tabs, terminals) = (panes::tabs(tabs.len() as u64), panes::terminals_end(ending as u64));
        self.win_mut().prompt = Some(Prompt {
            dimmed: None,
            text: panes::close_question(tabs, terminals).into(),
            confirm: Command::CloseWindow.title(),
            action: Asked::CloseWindow(window),
            pane: None,
        });
        Ok(())
    }

    /// Close window `window` and its tabs now, nothing asked.
    pub(super) fn close_window_now(&mut self, window: WindowId) -> Result<(), Said> {
        let back = self.layout.current();
        self.enter(window);
        // Never asking, and never ending a terminal someone else is on.
        let panes: Vec<PaneId> = self.layout.window_tabs().iter().flat_map(|t| t.root.panes()).collect();
        self.close_panes(&panes, &super::tabs::closing::CloseAs::Window)?;
        // A tab that couldn't close (a Viewer's hidden group, a machine
        // forgotten) goes to the window focused last as the window goes.
        if self.layout.windows().contains(&window) {
            let to = self.layout.recent().iter().copied().find(|w| *w != window).unwrap_or(back);
            self.enter(to);
            self.forget_window(window);
        }
        if self.layout.windows().contains(&back) {
            self.enter(back);
        }
        self.relayout();
        self.layout_changed = true;
        Ok(())
    }

    /// Close each window whose last tab went, but the last window. One whose
    /// tabs a machine has yet to list hasn't lost them. A private
    /// panel can outlive the window's last tab, even when hidden.
    pub(super) fn close_empty_windows(&mut self) {
        self.note_windows_with_tabs();
        for window in self.layout.empty_windows() {
            if self.layout.windows().len() < 2 {
                break;
            }
            if self.stays_without_tabs(window) || !self.awaited_tabs(window).is_empty() {
                continue;
            }
            if self.view_of(window).is_some_and(|w| {
                !matches!(w.panel.stage, crate::panel::Stage::Closed)
                    || w.handover.as_ref().is_some_and(|d| d.has_unsaved_text() || d.phase.busy())
            }) {
                continue;
            }
            if window == self.layout.current() {
                let to = self.layout.recent().iter().copied().find(|w| *w != window);
                let Some(to) = to.or_else(|| self.layout.windows().iter().copied().find(|w| *w != window)) else {
                    break;
                };
                self.enter(to);
            }
            self.forget_window(window);
            self.layout_changed = true;
        }
    }

    /// `window.next` and `window.previous`: the window after the
    /// current one (`step` 1) or before it (`step` -1), in the order they
    /// were opened, comes forward.
    pub fn step_window(&mut self, step: isize) -> Result<WindowId, Said> {
        let windows = self.layout.windows().to_vec();
        if windows.len() < 2 {
            return Err(refusals::no_other_window().into());
        }
        let i = windows.iter().position(|w| *w == self.layout.current()).unwrap_or(0);
        let next = windows[(i as isize + step).rem_euclid(windows.len() as isize) as usize];
        self.enter(next);
        self.bring(next);
        Ok(next)
    }

    /// `window.focus <window>`: window `window` comes forward.
    pub fn focus_window(&mut self, window: WindowId) -> Result<(), Said> {
        if !self.enter(window) {
            return Err(refusals::no_such_window().into());
        }
        self.bring(window);
        Ok(())
    }

    /// Bring window `window` forward: it takes the focus, so it is the
    /// latest focused from now.
    pub(super) fn bring(&mut self, window: WindowId) {
        self.layout.touch(window);
        self.raise = Some(window);
    }

    /// The window to bring forward, if anything asked for one: a window
    /// opened, or a tab gone to in another window. Going to a tab in
    /// another window makes that window the current one.
    pub fn take_raise(&mut self) -> Option<WindowId> {
        if let Some(w) = self.layout.take_wanted()
            && w != self.layout.current()
            && self.enter(w)
        {
            self.relayout();
            self.bring(w);
        }
        self.raise.take()
    }

    /// Each window showing this terminal needs one redraw. Prefer the
    /// keyboard's pane so that an echo there takes the fast path.
    pub fn shown_where(&self, name: PaneId) -> Vec<(WindowId, PaneId)> {
        let shows = |window: &WindowId| {
            let same = |pane: &PaneId| self.panes.are_one(*pane, name);
            let state = self.view_of(*window)?;
            let pane = if state.tree.is_none() {
                self.layout.active_in(*window)?.root.panes().into_iter().find(same)
            } else {
                let placement = self.placement_of(*window)?;
                placement.keyboard().filter(same).or_else(|| placement.in_view().iter().copied().find(same))
            };
            Some((*window, pane?))
        };
        self.layout.windows().iter().filter_map(shows).collect()
    }

    /// The panes of every window's tab shown that are in view there, whether
    /// or not the window can be seen.
    pub fn shown_panes(&self) -> Vec<PaneId> {
        let placements = self.layout.windows().iter().filter_map(|w| self.placement_of(*w));
        placements.flat_map(|placement| placement.in_view().to_vec()).collect()
    }

    /// The panes a person sees now: those in view in each window that isn't
    /// minimised or hidden, while one of the app's windows has the focus.
    pub fn viewed_panes(&self) -> Vec<PaneId> {
        if self.focused_window().is_none() {
            return Vec::new();
        }
        let placements =
            self.windows().filter(|(_, state)| state.window_shown).filter_map(|(w, _)| self.placement_of(w));
        placements.flat_map(|placement| placement.in_view().to_vec()).collect()
    }
}

#[cfg(test)]
mod control_tests;
#[cfg(test)]
mod screen_setup_tests;
#[cfg(test)]
mod tests;
