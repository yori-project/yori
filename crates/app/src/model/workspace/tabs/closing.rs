//! Closing a tab or a pane, and what that does to its terminal.

use super::super::super::layout::PaneId;
use super::super::super::pane::Status;
use super::super::super::structure::Op;
use super::super::Workspace;
use super::super::effect::Effect;
use super::{Closing, Pending};
use yori_client::{Role, TerminalState};

impl Workspace {
    /// Close tab `tab`: each of its panes as ⌘W closes it (a hovered
    /// tab's x).
    pub fn close_tab(&mut self, tab: crate::model::layout::TabId) -> Result<(), String> {
        let Some(panes) = self.layout.tab(tab).map(|t| t.root.panes()) else {
            return Err("that tab has closed".into());
        };
        for pane in panes {
            if self.layout.tab_of(pane).is_some() {
                self.close_pane(pane)?;
            }
        }
        Ok(())
    }

    /// Close `pane`: the last pane anyone has on its terminal ends it (see
    /// [`Self::closing`]). A Viewer's last tab of a session only goes
    /// from this strip.
    pub fn close_pane(&mut self, pane: PaneId) -> Result<(), String> {
        if self.win().prompt.as_ref().is_some_and(|p| p.pane == Some(pane)) {
            self.win_mut().prompt = None;
        }
        if self.settings_tab == Some(pane) {
            self.settings_tab = None;
            self.strip.settings = None;
            self.settings_closed();
            self.rebuild();
            self.layout_changed = true;
            return Ok(());
        }
        if self.is_agents_view(pane) {
            self.close_agents_view();
            return Ok(());
        }
        if self.viewers.contains_key(&pane) {
            self.close_viewer(pane);
            return Ok(());
        }
        if self.close_view(pane) {
            return Ok(());
        }
        let Some((place, sp)) = self.strip.pane_keys.get(&pane).cloned() else {
            return Err("that pane has closed".into());
        };
        // Its machine was forgotten: it goes from this device only, nothing
        // sent, drawn as an edit that never goes.
        if self.removed(&place.machine).is_some() {
            self.strip.next_op += 1;
            let id = self.strip.next_op;
            self.strip.pending.push(Pending { id, place, op: Op::ClosePane(sp), sent: false, failed: true });
            self.rebuild();
            self.layout_changed = true;
            return Ok(());
        }
        // An edit not sent yet that made this pane alone: drop it instead.
        let unsent = self.strip.pending.iter().position(|p| p.place == place && !p.sent && p.op.new_panes() == [sp]);
        if let Some(i) = unsent {
            self.strip.pending.remove(i);
            self.rebuild();
            self.send_ops();
            self.layout_changed = true;
            return Ok(());
        }
        if let Err(why) = self.editable(&place) {
            // A Viewer's own view of a session with no structure goes whole.
            if self.strip.viewing.remove(&place) {
                self.rebuild();
                self.layout_changed = true;
                return Ok(());
            }
            let last = self.layout.tabs().iter().filter(|t| self.place_of_tab(t.id) == Some(&place)).count() == 1
                && self.layout.tab_of(pane).is_some_and(|t| t.root.panes().len() == 1);
            if self.role(&place) == Role::Viewer && last {
                self.strip.hidden.insert(place);
                self.rebuild();
                self.layout_changed = true;
                return Ok(());
            }
            return Err(why);
        }
        let after = self.closing(pane);
        let machine = place.machine.clone();
        // Ending goes first, before this app leaves the session (as closing
        // its last pane does).
        if let Closing::End(terminal) = &after {
            self.effects.push(Effect::EndAndRemove { machine: machine.clone(), terminal: terminal.clone() });
        }
        self.push_op(place, Op::ClosePane(sp));
        if let Closing::Remove(terminal) = after {
            self.effects.push(Effect::Remove { machine, terminal });
        }
        Ok(())
    }

    /// What closing `pane` does to its terminal, beyond closing the pane:
    /// the last pane anyone has on a terminal
    /// ends it and removes it, whatever runs there and kept or not; one
    /// that ended or was lost is removed (a kept one too, no longer
    /// left listed). Someone else watching or driving
    /// it, or another pane here showing it, leaves it running, and so does
    /// one whose holder isn't answering (nobody can end it then).
    pub(in super::super) fn closing(&self, pane: PaneId) -> Closing {
        let Some(p) = self.panes.get(&pane) else { return Closing::Leave };
        let Some(terminal) = p.terminal.clone() else { return Closing::Leave };
        let listed = self.sessions_of(&p.machine).iter().flat_map(|s| s.terminals.iter()).find(|t| t.id == terminal);
        let state = listed.map(|t| t.state.clone());
        if matches!(p.status, Status::Exited(_) | Status::Lost | Status::LostKept)
            || matches!(state, Some(TerminalState::Exited { .. } | TerminalState::LostKept))
        {
            return Closing::Remove(terminal);
        }
        if !matches!(p.status, Status::Live | Status::Attaching | Status::Reconnecting)
            || state == Some(TerminalState::Unreachable)
        {
            return Closing::Leave;
        }
        let someone_else = listed.is_some_and(|t| t.watchers.iter().chain(t.driver.as_ref()).any(|m| !m.is_you))
            || p.presence.others().next().is_some();
        let shown_here = self
            .panes
            .values()
            .any(|q| q.id != pane && q.machine == p.machine && q.terminal.as_ref() == Some(&terminal));
        if someone_else || shown_here { Closing::Leave } else { Closing::End(terminal) }
    }
}
