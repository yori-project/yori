//! This device's own, in `layout.json`: the strip restored and kept, and part
//! 1's tabs migrated into their structures.

use super::super::super::cache::tab::{tab_in, tab_out};
use super::super::super::machines::{MachineId, Place};
use super::super::super::persist::{Saved, SavedFocus, SavedLayout, SavedNode, SavedPlace, SavedTab, SavedTabRef};
use super::super::super::structure::{Op, SNode, STab};
use super::super::Workspace;
use super::{KeptTabs, Own, Pending, is_provisional};
use std::collections::BTreeSet;
use yori_client::{Axis as SAxis, PaneId as SPaneId, Ratio, SessionId, TabId as STabId, TerminalId, TerminalState};
use yori_proto::keeping::{OrUnknown, OtherKeys};

impl Workspace {
    /// Take in what `saved` keeps of the strip (format 2).
    pub(in super::super) fn restore_strip(&mut self, saved: &Saved) {
        let place = |p: &SavedPlace| Place::new(MachineId::new(p.machine.clone()), SessionId::new(p.session.clone()));
        self.strip.order = saved.groups.iter().map(place).collect();
        self.strip.hidden = saved.hidden.iter().map(place).collect();
        self.strip.selected = saved.selected.as_ref().and_then(|s| {
            let tab = STabId::parse(&s.tab)?;
            Some((Place::new(MachineId::new(s.machine.clone()), SessionId::new(s.session.clone())), tab))
        });
        self.strip.focus = saved
            .focus
            .iter()
            .filter_map(|f| {
                let place = Place::new(MachineId::new(f.machine.clone()), SessionId::new(f.session.clone()));
                Some(((place, STabId::parse(&f.tab)?), SPaneId::parse(&f.pane)?))
            })
            .collect();
        // This device's own tabs of solo sessions: a tab this release
        // can't show (a later release's) is left out, and so is a layout of
        // none; `layout.json` keeps both as they were.
        for l in &saved.layouts {
            let place = Place::new(MachineId::new(l.machine.clone()), SessionId::new(l.session.clone()));
            let unknown: Vec<&serde_json::Value> = l
                .tabs
                .iter()
                .filter_map(|t| match t {
                    OrUnknown::Unknown(value) => Some(value),
                    OrUnknown::Known(_) => None,
                })
                .collect();
            if !unknown.is_empty() {
                let ids = unknown.iter().filter_map(|t| t.get("id")?.as_str()).map(str::to_string).collect();
                self.strip.kept.insert(place.clone(), KeptTabs { ids, known: l.known.clone() });
            }
            let tabs: Vec<STab> = l
                .tabs
                .iter()
                .filter_map(OrUnknown::known)
                .filter_map(tab_in)
                .map(|t| STab { id: t.id, root: SNode::from_node(&t.root) })
                .collect();
            if tabs.is_empty() {
                continue;
            }
            let known = l.known.iter().map(|t| TerminalId::new(t.clone())).collect();
            self.strip.own.insert(place, Own { tabs, known, listed: true });
        }
    }

    /// What `layout.json` keeps of this device's own tabs, in a stable
    /// order: a session's layout while it has tabs of its own here or
    /// tabs a later release added (written back by the write, as kept).
    pub(in super::super) fn saved_layouts(&self) -> Vec<SavedLayout> {
        let places: BTreeSet<&Place> = self.strip.own.keys().chain(self.strip.kept.keys()).collect();
        places
            .into_iter()
            .filter(|p| !is_provisional(p) && self.removed(&p.machine).is_none())
            .map(|p| (p, self.saved_layout(p)))
            .filter(|(p, l)| !l.tabs.is_empty() || self.strip.kept.contains_key(*p))
            .map(|(_, l)| l)
            .collect()
    }

    /// `place`'s layout as this device keeps it: its own tabs, if any.
    fn saved_layout(&self, place: &Place) -> SavedLayout {
        let own = self.strip.own.get(place);
        let tab = |t: &STab| Some(OrUnknown::Known(tab_out(&yori_client::Tab { id: t.id, root: t.root.to_node()? })));
        let known = match (own, self.strip.kept.get(place)) {
            (Some(o), _) => o.known.iter().map(|t| t.as_str().to_string()).collect(),
            (None, Some(k)) => k.known.clone(),
            (None, None) => Vec::new(),
        };
        SavedLayout {
            machine: place.machine.as_str().to_string(),
            session: place.session.as_str().to_string(),
            tabs: own.map(|o| o.tabs.iter().filter_map(tab).collect()).unwrap_or_default(),
            known,
            other: OtherKeys::default(),
        }
    }

    /// What `layout.json` keeps of the strip.
    pub(in super::super) fn saved_strip(
        &self,
    ) -> (Vec<SavedPlace>, Vec<SavedPlace>, Option<SavedTabRef>, Vec<SavedFocus>) {
        let out = |p: &Place| SavedPlace {
            machine: p.machine.as_str().to_string(),
            session: p.session.as_str().to_string(),
            other: OtherKeys::default(),
        };
        let groups = self.strip.order.iter().filter(|p| !is_provisional(p)).map(out).collect();
        let hidden = self.strip.hidden.iter().map(out).collect();
        let selected = self.saved_selected(self.layout.current());
        let focus = self
            .layout
            .tabs()
            .iter()
            .filter_map(|t| {
                let (place, tab) = self.strip.tab_keys.get(&t.id)?;
                let (_, pane) = self.strip.pane_keys.get(&t.focus)?;
                (!is_provisional(place)).then(|| SavedFocus {
                    machine: place.machine.as_str().to_string(),
                    session: place.session.as_str().to_string(),
                    tab: tab.to_string(),
                    pane: pane.to_string(),
                    other: OtherKeys::default(),
                })
            })
            .collect();
        (groups, hidden, selected, focus)
    }

    /// Part 1's tabs (`layout.json` format 1) move into their sessions'
    /// structures on this machine, once: a session with no structure
    /// yet is given them; where its machine already has one, the machine's
    /// wins and the tab kept here is dropped, saying so once in the
    /// footer. Panes whose terminals have gone are left out.
    pub(in super::super) fn migrate(&mut self, tabs: &[SavedTab], active: usize) {
        let here = self.machines.local_id().clone();
        let mut given: Vec<(Place, Vec<STab>)> = Vec::new();
        let mut dropped: Vec<String> = Vec::new();
        let mut shown: Option<(Place, STabId)> = None;
        for (i, saved) in tabs.iter().enumerate() {
            let mut panes = Vec::new();
            saved_terminals(&saved.root, &mut panes);
            let focus = panes.get(saved.focus).cloned().flatten();
            // The tab's session: its focused pane's, else its first pane's.
            let session = focus.iter().chain(panes.iter().flatten()).find_map(|t| {
                self.listed_terminal(&here, &TerminalId::new(t.clone()))
                    .filter(|(_, s)| *s != TerminalState::Lost)
                    .map(|(s, _)| s)
            });
            let Some(session) = session else { continue };
            let place = Place::new(here.clone(), session.clone());
            let mut focus_pane = None;
            let Some(root) = self.migrated_node(&saved.root, &session, focus.as_deref(), &mut focus_pane) else {
                continue;
            };
            let has =
                self.local_sessions().iter().find(|s| s.id == session).is_some_and(|s| !s.structure.tabs.is_empty());
            if has {
                dropped.push(self.place_name(&place).unwrap_or("its session").to_string());
                continue;
            }
            let tab = STab { id: STabId::fresh(), root };
            if let Some(f) = focus_pane {
                self.strip.focus.insert((place.clone(), tab.id), f);
            }
            if i == active {
                shown = Some((place.clone(), tab.id));
            }
            match given.iter_mut().find(|(p, _)| *p == place) {
                Some((_, tabs)) => tabs.push(tab),
                None => given.push((place, vec![tab])),
            }
        }
        for (place, tabs) in given {
            if !self.strip.order.contains(&place) {
                self.strip.order.push(place.clone());
            }
            self.strip.next_op += 1;
            let id = self.strip.next_op;
            self.strip.pending.push(Pending {
                id,
                place,
                op: Op::Begin(tabs),
                sent: false,
                failed: false,
                held_by: None,
            });
        }
        if let Some(s) = shown {
            self.strip.selected = Some(s);
        }
        self.say_dropped(dropped);
        self.layout_changed = true;
    }

    /// Say which sessions had tabs of their own, so the tabs kept here for
    /// them were dropped.
    fn say_dropped(&mut self, mut sessions: Vec<String>) {
        if sessions.is_empty() {
            return;
        }
        sessions.dedup();
        let n = sessions.len();
        let why = format!(
            "{n} tab{} kept here before {} dropped: {} already {} tabs on this machine",
            if n == 1 { "" } else { "s" },
            if n == 1 { "was" } else { "were" },
            sessions.join(", "),
            if n == 1 { "has its own" } else { "have their own" },
        );
        self.win_mut().message = Some(why.into());
    }

    /// A part 1 tree as `session`'s structure: panes of its terminals
    /// only, each terminal once, a split whose
    /// pane went replaced by its sibling.
    fn migrated_node(
        &self,
        node: &SavedNode,
        session: &SessionId,
        focus: Option<&str>,
        focus_pane: &mut Option<SPaneId>,
    ) -> Option<SNode> {
        match node {
            SavedNode::Pane { terminal } => {
                let t = TerminalId::new(terminal.clone()?);
                let (s, state) = self.listed_terminal(self.machines.local_id(), &t)?;
                if &s != session || state == TerminalState::Lost {
                    return None;
                }
                let id = SPaneId::fresh();
                if focus == Some(t.as_str()) {
                    *focus_pane = Some(id);
                }
                Some(SNode::pane(id, Some(t)))
            }
            SavedNode::Split { axis, ratio, first, second } => {
                let a = self.migrated_node(first, session, focus, focus_pane);
                let b = self.migrated_node(second, session, focus, focus_pane);
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let mut seen = Vec::new();
                        for (_, t) in a.panes().into_iter().chain(b.panes()) {
                            if let Some(t) = t {
                                if seen.contains(t) {
                                    return Some(a);
                                }
                                seen.push(t.clone());
                            }
                        }
                        Some(SNode::Split {
                            id: yori_client::SplitId::fresh(),
                            axis: if axis == "down" { SAxis::Down } else { SAxis::Right },
                            ratio: Ratio::new(*ratio).unwrap_or(Ratio::EVEN),
                            first: Box::new(a),
                            second: Box::new(b),
                        })
                    }
                    (one, None) | (None, one) => one,
                }
            }
        }
    }
}

/// The terminals of a part 1 tree, in tree order.
pub(super) fn saved_terminals(node: &SavedNode, out: &mut Vec<Option<String>>) {
    match node {
        SavedNode::Pane { terminal } => out.push(terminal.clone()),
        SavedNode::Split { first, second, .. } => {
            saved_terminals(first, out);
            saved_terminals(second, out);
        }
    }
}
