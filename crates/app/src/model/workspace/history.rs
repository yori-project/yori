//! The window's side of session history tabs (the tab itself is
//! `model::history`): a tab of its own in its session's group, as the changes
//! view is, opened from Jump anywhere (`session.history`) and the Share
//! dialog's footer, where this home is an Owner of the session's machine. That
//! is only a courtesy: the daemon decides who reads a history, and says so if
//! it refuses. Each tab reads through its machine's client, and hears what
//! happens from that client's history news, never polling (D27).

use super::super::history::{HistoryEffect, HistoryNotice, View};
use super::super::layout::{Node, PaneId, Tab, TabId};
use super::super::machines::{Kind, MachineId, Place};
use super::{Effect, Workspace};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::layout_card::Asked;
use yori_client::{Fingerprint, HistoryNews, SessionId};

/// The member colour `face` is drawn in, from [`Workspace::history_colours`].
pub fn history_colour(
    face: &super::super::history::Face,
    colours: &std::collections::BTreeMap<Fingerprint, usize>,
) -> usize {
    face.key.and_then(|k| colours.get(&k).copied()).unwrap_or(0)
}

/// Each person's colour: those in the session now keep the colour
/// presence draws them in (`present`, its people), and each one the tab
/// names who isn't there (in the order their keys sort) takes their own
/// pick if it is free, else the next free one, so two people of one tab
/// never share a colour while the palette lasts.
pub fn colours_for(
    present: &[(Fingerprint, String)],
    named: impl IntoIterator<Item = Fingerprint>,
) -> std::collections::BTreeMap<Fingerprint, usize> {
    use super::super::presence::{COLOURS, colours, pick};
    let mut out = colours(present.iter().map(|(k, _)| *k));
    let mut absent: Vec<Fingerprint> = named.into_iter().filter(|k| !out.contains_key(k)).collect();
    absent.sort();
    absent.dedup();
    for key in absent {
        let own = pick(&key);
        let taken = |i: usize| out.values().any(|c| *c == i);
        let free = (0..COLOURS).map(|step| (own + step) % COLOURS).find(|i| !taken(*i));
        out.insert(key, free.unwrap_or(own));
    }
    out
}

impl Workspace {
    /// `session.history`: the history tab of the focused pane's session
    /// (no arguments), or of the session `args` names (its id, then its
    /// machine if not this one). Refused where this home isn't an Owner of
    /// the machine, said whole in the pane and shorter in the footer, without
    /// asking the daemon.
    pub(super) fn history_command(&mut self, args: &[String]) -> Result<(), Said> {
        let (machine, session, pane) = match args {
            [] => {
                let focused = self.keyboard_pane().ok_or_else(refusals::no_session_history)?;
                if let Some(v) = self.history.get(&focused) {
                    (v.machine.clone(), v.session.clone(), None)
                } else {
                    let p = self.panes.get(&focused).ok_or_else(refusals::no_session_history)?;
                    let session = p.session.clone().ok_or_else(refusals::terminal_has_no_session)?;
                    (p.machine.clone(), session, Some(focused))
                }
            }
            [id] => (self.machines.local_id().clone(), SessionId::new(id.as_str()), None),
            [id, machine, ..] => (self.machines.find(machine)?.id.clone(), SessionId::new(id.as_str()), None),
        };
        let result = self.open_history(&machine, &session);
        if let Err(why) = &result
            && self.shares_only(&machine)
        {
            self.say_short(why.clone(), refusals::owners_only());
            if let Some(p) = pane.and_then(|p| self.panes.get_mut(&p)) {
                p.announce(why.clone());
            }
        }
        result
    }

    /// `machine` only shares sessions with this home, which owns nothing there.
    fn shares_only(&self, machine: &MachineId) -> bool {
        self.machines.get(machine).is_some_and(|m| matches!(m.kind, Kind::Shared(_)))
    }

    /// The Share dialog's footer link: the dialog closes (a
    /// join asked about waits for the next time it opens), and its
    /// session's history tab opens.
    pub fn history_from_share(&mut self) -> Result<(), Said> {
        let Some(share) = self.win().share.as_ref() else { return Ok(()) };
        let (machine, session) = (share.machine.clone(), share.session.clone());
        self.share_close();
        self.open_history(&machine, &session)
    }

    /// Whether `session.history` is offered for the focused pane (Jump
    /// anywhere): only where this home is an Owner of its machine.
    pub(super) fn history_offered(&self) -> bool {
        let Some(focused) = self.keyboard_pane() else { return false };
        if self.history.contains_key(&focused) {
            return true;
        }
        self.panes
            .get(&focused)
            .filter(|p| p.session.is_some())
            .and_then(|p| self.machines.get(&p.machine))
            .is_some_and(|m| !matches!(m.kind, Kind::Shared(_)))
    }

    /// Why this home can't read the history of `machine`'s sessions.
    pub(super) fn history_refused(&self, machine: &MachineId) -> Option<Said> {
        let Some(m) = self.machines.get(machine) else {
            return Some(refusals::machine_unknown().into());
        };
        if self.shares_only(machine) {
            return Some(refusals::only_owner_history(Theirs::name(&m.name)).into());
        }
        self.removed(machine)
    }

    /// Open the history tab of `session` on `machine`, or go to the one
    /// open (one per session).
    pub fn open_history(&mut self, machine: &MachineId, session: &SessionId) -> Result<(), Said> {
        self.place_for(Asked::view())?;
        if let Some(why) = self.history_refused(machine) {
            return Err(why);
        }
        let machine_name = self.machines.get(machine).map(|m| m.name.clone()).unwrap_or_default();
        if let Some(pane) =
            self.history.iter().find(|(_, v)| &v.machine == machine && &v.session == session).map(|(p, _)| *p)
        {
            self.layout.focus(pane);
            self.relayout();
            return Ok(());
        }
        let listed = self.sessions_of(machine).iter().find(|s| &s.id == session).map(|s| s.name.clone());
        let session_name = listed.unwrap_or_else(|| session.as_str().to_string());
        let pane = self.layout.new_pane_id();
        let tab = self.layout.new_tab_id();
        let first_here = !self.history.values().any(|v| &v.machine == machine);
        let mut view = View::new(machine.clone(), machine_name, session.clone(), session_name, tab);
        // Heard first, then read: nothing recorded between the two is missed
        // (an entry both give is shown once).
        if first_here {
            self.effects.push(Effect::History(HistoryEffect::Hear { machine: machine.clone() }));
        }
        self.effects.push(Effect::History(view.read_newest(pane)));
        self.history.insert(pane, view);
        self.win_mut().jump = None;
        self.win_mut().share = None;
        self.rebuild();
        self.layout.focus(pane);
        self.relayout();
        Ok(())
    }

    /// The session a history tab sits with, if it is one.
    pub fn history_place(&self, tab: TabId) -> Option<&Place> {
        self.history.values().find(|v| v.tab == tab).map(|v| &v.place)
    }

    /// Each history tab, after its session's last tab and that session's
    /// changes and history tabs (as the changes view), or at the
    /// strip's end when that session has no tab drawn.
    pub(super) fn place_history_tabs(&self, tabs: &mut Vec<Tab>) {
        for (pane, view) in &self.history {
            let tab = Tab::new(view.tab, Node::Pane(*pane), *pane);
            let of_place = |t: &Tab| {
                self.strip.tab_keys.get(&t.id).map(|(p, _)| p) == Some(&view.place)
                    || self.changes.get(&t.stored_focus()).is_some_and(|v| v.place.as_ref() == Some(&view.place))
                    || self.history.get(&t.stored_focus()).is_some_and(|v| v.place == view.place)
            };
            match tabs.iter().rposition(of_place) {
                Some(i) => tabs.insert(i + 1, tab),
                None => tabs.push(tab),
            }
        }
    }

    /// Close `pane` if it is a history tab's: its machine's news is heard
    /// no more once no tab of it is open.
    pub(super) fn close_history(&mut self, pane: PaneId) -> bool {
        let Some(view) = self.history.remove(&pane) else { return false };
        if !self.history.values().any(|v| v.machine == view.machine) {
            self.effects.push(Effect::History(HistoryEffect::Unhear { machine: view.machine }));
        }
        self.rebuild();
        self.layout_changed = true;
        true
    }

    /// The history tab shown: the focused pane's, while it is one.
    pub fn history_shown(&self) -> Option<(PaneId, &View)> {
        let pane = self.keyboard_pane()?;
        self.history.get(&pane).map(|v| (pane, v))
    }

    /// The colour of everyone `lines` (of tab `v`) names: [`colours_for`],
    /// with the people in its session as its machine lists them now.
    pub fn history_colours(
        &self,
        v: &View,
        lines: &[super::super::history::Line],
    ) -> std::collections::BTreeMap<Fingerprint, usize> {
        let present = self
            .sessions_of(&v.machine)
            .iter()
            .find(|s| s.id == v.session)
            .map(|s| super::super::presence::session_people(s, &v.machine))
            .unwrap_or_default();
        colours_for(&present, lines.iter().flat_map(|l| l.people.iter().filter_map(|p| p.key)))
    }

    /// "Show earlier" in tab `pane`: the next [`super::super::history::PAGE`].
    pub fn history_earlier(&mut self, pane: PaneId) -> Result<(), Said> {
        let machine = self.history.get(&pane).ok_or_else(refusals::history_closed)?.machine.clone();
        if let Some(why) = self.removed(&machine) {
            return Err(why);
        }
        let view = self.history.get_mut(&pane).ok_or_else(refusals::history_closed)?;
        if let Some(read) = view.read_earlier(pane) {
            self.effects.push(Effect::History(read));
        }
        Ok(())
    }

    /// Machine `machine` was reached (again, with a client of its own): its
    /// history tabs hear its news through that client, and read the newest
    /// again, as anything may have happened meanwhile.
    pub(super) fn history_reached(&mut self, machine: &MachineId) {
        let panes: Vec<PaneId> = self.history.iter().filter(|(_, v)| &v.machine == machine).map(|(p, _)| *p).collect();
        if panes.is_empty() {
            return;
        }
        self.effects.push(Effect::History(HistoryEffect::Hear { machine: machine.clone() }));
        for pane in panes {
            if let Some(v) = self.history.get_mut(&pane) {
                let read = v.read_newest(pane);
                self.effects.push(Effect::History(read));
            }
        }
    }

    /// What came back for the history tabs.
    pub fn on_history(&mut self, notice: HistoryNotice) {
        match notice {
            HistoryNotice::Read { pane, ask, result } => {
                if let Some(v) = self.history.get_mut(&pane) {
                    v.on_read(ask, result);
                }
            }
            HistoryNotice::News { machine, news: HistoryNews::Entry { session, entry } } => {
                for v in self.history.values_mut().filter(|v| v.machine == machine) {
                    v.on_entry(&session, (*entry).clone());
                }
            }
            // Some may have been missed: each tab of it reads the newest again.
            HistoryNotice::News { machine, news: HistoryNews::ReadAgain } => {
                let panes: Vec<PaneId> =
                    self.history.iter().filter(|(_, v)| v.machine == machine).map(|(p, _)| *p).collect();
                for pane in panes {
                    if let Some(v) = self.history.get_mut(&pane) {
                        let read = v.read_newest(pane);
                        self.effects.push(Effect::History(read));
                    }
                }
            }
        }
    }

    /// Scroll tab `pane` by `rows` (down is positive), at most to `most`
    /// (the first row that still fills the tab, as last drawn). Whether it
    /// moved.
    pub fn scroll_history(&mut self, pane: PaneId, rows: isize, most: usize) -> bool {
        let Some(v) = self.history.get_mut(&pane) else { return false };
        let now = v.scroll.min(most);
        let next = (now as isize + rows).clamp(0, most as isize) as usize;
        v.scroll = next;
        next != now
    }

    /// A key in the focused history tab, by its chord's name: whether the
    /// tab took it (the arrows, the page keys, Home and End scroll it).
    pub fn history_key(&mut self, key: Option<&str>, most: usize) -> bool {
        let Some(pane) = self.keyboard_pane().filter(|p| self.history.contains_key(p)) else { return false };
        let rows: isize = match key {
            Some("down") => 1,
            Some("up") => -1,
            Some("pagedown") => 10,
            Some("pageup") => -10,
            Some("home") => isize::MIN / 2,
            Some("end") => isize::MAX / 2,
            _ => return false,
        };
        self.scroll_history(pane, rows, most);
        true
    }
}

#[cfg(test)]
mod tests;
