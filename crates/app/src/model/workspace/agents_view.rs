//! The Agents view's tab: opened from the agents
//! section's heading, the rail's Agents icon and Jump anywhere
//! (`agents.view`), one per window, this device's own and in no session's
//! group, closed like any tab. Its choices ("By urgency" or "By machine",
//! "Mine only") are kept in `window-state.json`; the tab itself isn't, as the
//! settings tab isn't.
//!
//! Its rows' buttons go to the agent's pane, opening its tab and attaching
//! where this window has none; "Take" and "Ask to drive" do what the pane
//! bar's "take" and "ask" do (D26), once that pane is attached. The daemon
//! decides each, as it decides the bar's.

use super::super::agent_list;
use super::super::agents_view::{self as view, Button, Order};
use super::super::layout::{PaneId, TabId};
use super::super::machines::MachineId;
use super::{Effect, Workspace};
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::layout_card::Asked;
use yori_client::{SessionId, TerminalId};

/// How long after its button an Agents view row's Take or Ask to drive
/// still goes once its pane has attached: the person is
/// still there for it.
pub const DRIVE_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The Agents view's tab, while it's open, and its choices.
#[derive(Debug, Clone, Default)]
pub struct AgentsView {
    /// Its pane, while it's open: a pane of the layout with no terminal.
    pub pane: Option<PaneId>,
    /// Its tab, while it's open.
    pub tab: Option<TabId>,
    /// How it orders its rows (kept in `window-state.json`).
    pub order: Order,
    /// Only agents your person started (kept in `window-state.json`).
    pub mine_only: bool,
    /// How far its rows are scrolled, in logical pixels: the window holds
    /// it within what there is when it draws.
    pub scroll: f32,
    /// A take or an ask a row's button asked for, waiting for its pane to
    /// attach (a pane this window had no tab for).
    pub(super) pending: Option<(PaneId, Drive, std::time::Instant)>,
}

/// What a row's button asks of a pane someone else drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Drive {
    /// As the pane bar's "take" (an Owner).
    Take,
    /// As the pane bar's "ask" (an Editor).
    Ask,
}

impl Workspace {
    /// Go to the Agents view's tab, opening it at the strip's end, after
    /// every session's group: one per window.
    pub(super) fn open_agents_view(&mut self) {
        if self.place_for(Asked::view()).is_err() {
            return;
        }
        if let Some(pane) = self.agents_view.pane
            && self.layout.focus(pane)
        {
            self.relayout();
            return;
        }
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        self.agents_view.pane = Some(pane);
        self.agents_view.tab = Some(tab);
        self.agents_view.scroll = 0.0;
        self.rebuild();
        self.layout.focus(pane);
        self.relayout();
    }

    /// The Agents view's tab closed (⌘W, its x): nothing to leave or end.
    pub(super) fn close_agents_view(&mut self) {
        self.agents_view.pane = None;
        self.agents_view.tab = None;
        self.rebuild();
        self.layout_changed = true;
    }

    /// Whether `pane` is the Agents view's.
    pub fn is_agents_view(&self, pane: PaneId) -> bool {
        self.agents_view.pane == Some(pane)
    }

    /// Whether the Agents view is the tab shown, in a window that can be
    /// seen: its "2m" moves on only then.
    pub fn agents_view_shown(&self) -> bool {
        // Shown in whichever window holds it.
        self.agents_view.pane.is_some_and(|pane| {
            self.windows()
                .any(|(w, v)| v.window_shown && self.layout.active_in(w).is_some_and(|t| t.stored_focus() == pane))
        })
    }

    /// What the view lists now, from the one list.
    pub fn agents_listing(&self) -> view::Listing {
        view::listing(agent_list::in_window(self), self.agents_view.order, self.agents_view.mine_only)
    }

    /// "By urgency" or "By machine": kept in `window-state.json`.
    pub fn set_agents_order(&mut self, order: Order) {
        if self.agents_view.order != order {
            self.agents_view.order = order;
            self.agents_view.scroll = 0.0;
            self.layout_changed = true;
        }
    }

    /// "Mine only" on or off: kept in `window-state.json`.
    pub fn toggle_mine_only(&mut self) {
        self.agents_view.mine_only = !self.agents_view.mine_only;
        self.agents_view.scroll = 0.0;
        self.layout_changed = true;
    }

    /// Scroll the view's rows by `dy` (down positive), within `most`.
    pub fn scroll_agents_view(&mut self, dy: f32, most: f32) -> bool {
        let to = (self.agents_view.scroll + dy).clamp(0.0, most.max(0.0));
        let moved = to != self.agents_view.scroll;
        self.agents_view.scroll = to;
        moved
    }

    /// A row of the view clicked: its pane, focused, its tab opened
    /// and attached where this window has none. With `button`, what the
    /// row's button does there besides: "Take" and "Ask to drive" do as
    /// the pane bar's "take" and "ask", once the pane is attached.
    pub fn agents_view_go(
        &mut self,
        machine: &MachineId,
        session: &SessionId,
        terminal: &TerminalId,
        button: bool,
    ) -> Result<(), Said> {
        let listed = agent_list::listed(self);
        let Some(agent) = listed.iter().find(|a| &a.machine == machine && &a.terminal == terminal) else {
            return Err(refusals::agent_unlisted().into());
        };
        let drive = match view::button(agent) {
            Button::Take if button => Some(Drive::Take),
            Button::AskToDrive if button => Some(Drive::Ask),
            _ => None,
        };
        self.open_terminal(machine.as_str(), session.as_str(), terminal.as_str())?;
        let Some(drive) = drive else { return Ok(()) };
        let pane = self.panes.values().find(|p| &p.machine == machine && p.terminal.as_ref() == Some(terminal));
        let Some(pane) = pane.map(|p| p.id) else { return Ok(()) };
        if self.panes.get(&pane).is_some_and(|p| p.status.takes_keys()) {
            self.agents_view.pending = None;
            self.drive_from_view(pane, drive)
        } else {
            self.agents_view.pending = Some((pane, drive, std::time::Instant::now()));
            Ok(())
        }
    }

    /// `pane` attached (a redraw came): a take or an ask a row's button
    /// asked for it goes now.
    pub(super) fn drive_when_attached(&mut self, pane: PaneId) {
        let Some((waiting, drive, asked)) = self.agents_view.pending else { return };
        if waiting != pane || !self.panes.get(&pane).is_some_and(|p| p.status.takes_keys()) {
            return;
        }
        self.agents_view.pending = None;
        // Only while the person is still there for it: the pane focused, a
        // moment after the click. A take that came minutes later, after
        // they had moved on, would take control from someone unasked.
        let is_there = self.keyboard_pane().is_some_and(|there| self.panes.are_one(there, pane));
        if !is_there || asked.elapsed() > DRIVE_WAIT {
            return;
        }
        if let Err(why) = self.drive_from_view(pane, drive) {
            self.say(why);
        }
    }

    /// Take or ask on `pane`, as its bar's link would: nothing when this
    /// window drives it already or asks already.
    fn drive_from_view(&mut self, pane: PaneId, drive: Drive) -> Result<(), Said> {
        let Some(p) = self.panes.get(&pane) else { return Ok(()) };
        if p.is_driving() || p.is_asking() {
            return Ok(());
        }
        if self.watches_only(p) {
            return Err(refusals::cant_drive().into());
        }
        self.effects.push(match drive {
            Drive::Take => Effect::Take { pane },
            Drive::Ask => Effect::Ask { pane },
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
