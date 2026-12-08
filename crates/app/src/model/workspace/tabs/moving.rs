//! Moving tabs, panes and groups: within a group, out to a tab of their own,
//! between groups, and the splits' ratios.

use super::super::super::layout::{Axis, Node, PaneId, TabId};
use super::super::super::machines::Place;
use super::super::super::structure::{self as st, Op};
use super::super::{MIN_COLS, MIN_ROWS, Workspace};
use super::{TabSlot, is_provisional};
use yori_client::{Ratio, TabId as STabId};

impl Workspace {
    /// Drag tab `from` onto tab `onto`: moved within its group; a
    /// tab never goes into another session's group.
    pub fn move_tab(&mut self, from: TabId, onto: TabId) -> Result<(), String> {
        let (Some((place, tab)), Some((there, target))) =
            (self.strip.tab_keys.get(&from).cloned(), self.strip.tab_keys.get(&onto).cloned())
        else {
            return Err("only a session's tabs are moved".into());
        };
        if place != there {
            return Err("a tab stays in its session's group".into());
        }
        if tab == target {
            return Ok(());
        }
        self.editable(&place)?;
        let tabs = self.shown_tabs(&place);
        let (Some(a), Some(b)) = (tabs.iter().position(|t| t.id == tab), tabs.iter().position(|t| t.id == target))
        else {
            return Ok(());
        };
        let before = if a < b { tabs.get(b + 1).map(|t| t.id) } else { Some(target) };
        // One move waiting replaces the last, while it isn't sent.
        if let Some(last) = self.strip.pending.iter_mut().rev().find(|p| p.place == place)
            && !last.sent
            && matches!(last.op, Op::MoveTab { tab: t, .. } if t == tab)
        {
            last.op = Op::MoveTab { tab, before };
            self.rebuild();
            self.layout_changed = true;
            return Ok(());
        }
        self.push_op(place, Op::MoveTab { tab, before });
        Ok(())
    }

    /// Move tab `tab` before `before` in its group (`None`: to its group's
    /// end), where a drag let it go.
    pub fn place_tab(&mut self, tab: TabId, before: Option<TabId>) -> Result<(), String> {
        let Some((place, stab)) = self.strip.tab_keys.get(&tab).cloned() else {
            return Err("only a session's tabs are moved".into());
        };
        let sbefore = match before.map(|b| self.strip.tab_keys.get(&b).cloned()) {
            Some(Some((there, b))) if there == place => Some(b),
            Some(Some(_)) => return Err("a tab stays in its session's group".into()),
            // A viewer's tab, after the session's own: to their end.
            Some(None) | None => None,
        };
        if sbefore == Some(stab) {
            return Ok(());
        }
        let tabs = self.shown_tabs(&place);
        let Some(at) = tabs.iter().position(|t| t.id == stab) else { return Ok(()) };
        let next = tabs.get(at + 1).map(|t| t.id);
        if sbefore == next {
            return Ok(());
        }
        self.editable(&place)?;
        self.push_op(place, Op::MoveTab { tab: stab, before: sbefore });
        Ok(())
    }

    /// Say `why` on pane `pane`'s bar for a while, as a refused edit does, else
    /// in the footer.
    pub fn say_on(&mut self, pane: PaneId, why: String) {
        match self.panes.get_mut(&pane) {
            Some(p) => p.refused = Some((why, std::time::Instant::now())),
            None => self.say(why),
        }
    }

    /// Why `place`'s panes stay in their tabs: only a solo
    /// session's layout is this device's to change.
    pub(in super::super) fn stays_put(&self, place: &Place) -> String {
        let name = self.place_name(place).unwrap_or("this session");
        match self.place_session(place) {
            Some(s) if s.shared.is_none() => {
                let machine = self.machine_view(&place.machine).map(|m| m.name.clone()).unwrap_or_default();
                format!("{machine}'s yori is older: its panes stay in their tabs (update it)")
            }
            _ => format!("{name} is shared: its panes stay in their tabs"),
        }
    }

    /// Whether pane `pane` may leave its place, by a drag or `pane.to-tab`,
    /// or why not: a solo session's pane only, its
    /// layout this device's own.
    pub fn movable(&self, pane: PaneId) -> Result<(), String> {
        let Some(place) = self.place_of_pane(pane).cloned() else {
            return Err("only a session's panes move".into());
        };
        if is_provisional(&place) {
            return Err("its session is still starting".into());
        }
        if self.machine_keeps(&place) {
            return Err(self.stays_put(&place));
        }
        Ok(())
    }

    /// Whether pane `pane`'s bar drags: a tab of
    /// one pane drags its tab; a pane of a split lifts where it may move.
    pub fn pane_lifts(&self, pane: PaneId) -> bool {
        match self.layout.tab_of(pane) {
            Some(t) if t.root.panes().len() == 1 => self.tab_key(t.id).is_some(),
            Some(_) => self.lifts(pane).is_ok(),
            None => false,
        }
    }

    /// Pane `pane` out of its split into a tab of its own: this device's own
    /// edit, nothing sent, the pane keeping its id, its terminal and its
    /// screen. Selected, its pane focused.
    pub fn pane_to_tab(&mut self, pane: PaneId, at: TabSlot) -> Result<TabId, String> {
        self.movable(pane)?;
        let Some((place, sp)) = self.strip.pane_keys.get(&pane).cloned() else {
            return Err("only a session's panes move".into());
        };
        let Some(tab) = self.layout.tab_of(pane).map(|t| t.id) else { return Err("that pane is gone".into()) };
        if self.layout.tab(tab).is_some_and(|t| t.root.panes().len() < 2) {
            return Err("it's its tab's only pane".into());
        }
        let Some(stab) = self.tab_key(tab) else { return Err("only a session's panes move".into()) };
        let tabs = self.shown_tabs(&place);
        let before = match at {
            TabSlot::AfterItsTab => {
                let i = tabs.iter().position(|t| t.id == stab);
                i.and_then(|i| tabs.get(i + 1)).map(|t| t.id)
            }
            TabSlot::Before(b) => match self.strip.tab_keys.get(&b) {
                Some((there, b)) if *there == place => Some(*b),
                _ => None,
            },
            TabSlot::End => None,
        };
        if self.win().zoomed == Some(pane) {
            self.win_mut().zoomed = None;
        }
        let new = STabId::fresh();
        self.push_op(place.clone(), Op::ToTab { pane: sp, tab: new, before });
        let Some(app) = self.strip.tab_ids.get(&(place, new)).copied() else {
            return Err("the new tab couldn't be drawn".into());
        };
        self.layout.focus(pane);
        self.relayout();
        Ok(app)
    }

    /// Pane `pane` dropped onto pane `onto` of its tab: beside it on `side`, or
    /// the two swapped. This device's own, as [`Workspace::pane_to_tab`]; focus
    /// stays with the moved pane.
    pub fn move_pane(&mut self, pane: PaneId, onto: PaneId, side: st::Side) -> Result<(), String> {
        self.movable(pane)?;
        let (Some((place, sp)), Some((there, so))) =
            (self.strip.pane_keys.get(&pane).cloned(), self.strip.pane_keys.get(&onto).cloned())
        else {
            return Err("only a session's panes move".into());
        };
        let Some(tab) = self.layout.tab_of(pane) else { return Err("that pane is gone".into()) };
        if pane == onto {
            return Ok(());
        }
        if place != there || !tab.root.contains(onto) {
            return Err("a pane moves within its tab, or out to a tab of its own".into());
        }
        if side != st::Side::Swap {
            let axis = if matches!(side, st::Side::Up | st::Side::Down) { Axis::Down } else { Axis::Right };
            let mut trial = tab.root.clone().remove(pane).unwrap_or(Node::Pane(onto));
            trial.split(onto, axis, pane);
            if !self.fits(&trial) {
                return Err(format!(
                    "no room there: a pane can't be smaller than {MIN_COLS} columns by {MIN_ROWS} rows"
                ));
            }
        }
        if self.win().zoomed == Some(pane) {
            self.win_mut().zoomed = None;
        }
        self.push_op(place, Op::MovePane { pane: sp, onto: so, side, split: yori_client::SplitId::fresh() });
        self.layout.focus(pane);
        self.relayout();
        Ok(())
    }

    /// Drag the group of tab `from` onto the group of tab `onto`: this
    /// device's own order.
    pub fn move_group(&mut self, from: TabId, onto: TabId) {
        let (Some(a), Some(b)) = (self.place_of_tab(from).cloned(), self.place_of_tab(onto).cloned()) else { return };
        let (Some(i), Some(j)) =
            (self.strip.order.iter().position(|p| *p == a), self.strip.order.iter().position(|p| *p == b))
        else {
            return;
        };
        if i == j {
            return;
        }
        let moving = self.strip.order.remove(i);
        self.strip.order.insert(j, moving);
        self.rebuild();
        self.layout_changed = true;
    }

    /// Set the ratio of the split at `path` of tab `tab`: drawn at once,
    /// and while one is on its way only the latest waits.
    pub(in super::super) fn set_ratio_of(&mut self, tab: TabId, path: &[bool], ratio: f32) {
        let Some((place, stab)) = self.strip.tab_keys.get(&tab).cloned() else { return };
        let Some(old) = self.layout.ratio(tab, path) else { return };
        if self.editable(&place).is_err() {
            return;
        }
        self.layout.set_ratio(tab, path, ratio);
        let fits = self.layout.tab(tab).map(|t| self.fits(&t.root)).unwrap_or(true);
        let value = self.layout.ratio(tab, path);
        self.layout.set_ratio(tab, path, old);
        let (true, Some(value)) = (fits, value) else { return };
        let Some(split) = self.shown_tabs(&place).iter().find(|t| t.id == stab).and_then(|t| t.root.split_at(path))
        else {
            return;
        };
        let Some(ratio) = Ratio::new(value) else { return };
        if let Some(last) = self.strip.pending.iter_mut().rev().find(|p| p.place == place)
            && !last.sent
            && matches!(last.op, Op::SetRatio { split: s, .. } if s == split)
        {
            last.op = Op::SetRatio { split, ratio };
            self.rebuild();
            self.layout_changed = true;
            return;
        }
        self.push_op(place, Op::SetRatio { split, ratio });
    }

    /// The next group's first tab (`step` 1) or the previous one's
    /// (`step` -1), wrapping (`tab.next-session`).
    pub(in super::super) fn step_group(&mut self, step: isize) -> Result<(), String> {
        let groups = self.groups();
        let shown = self.layout.active().map(|t| t.id);
        let Some(i) = groups.iter().position(|g| shown.is_some_and(|s| g.tabs.contains(&s))) else {
            return Err("there's no tab to move from".into());
        };
        let next = &groups[(i as isize + step).rem_euclid(groups.len() as isize) as usize];
        self.layout.show(next.tabs[0]);
        self.relayout();
        self.layout_changed = true;
        Ok(())
    }
}
