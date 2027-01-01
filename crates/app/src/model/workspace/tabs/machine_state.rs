//! Machines as the strip sees them: the launch cache shown until each lists
//! again, a machine whose id changes, its tabs hidden, and whether it can
//! be reached now.

use super::super::super::machines::{MachineId, MachineView, Place, Reach};
use super::super::{Daemon, Workspace};
use crate::language::messages::{footer, refusals};
use crate::language::{Said, Theirs};
use std::collections::BTreeSet;
use yori_client::SessionId;

impl Workspace {
    /// Show what the launch cache kept: each machine dimmed and
    /// read-only until it lists its sessions again. This machine's own is
    /// shown under its id as cached (its key's fingerprint), which its
    /// daemon confirms (or changes) once it answers.
    pub fn show_cached(&mut self, cached: Vec<super::super::super::cache::Cached>) {
        for c in cached {
            let id = c.id();
            if c.here {
                if !self.machines.local().listed {
                    let old = self.machines.local_id().clone();
                    let name = self.machines.local().name.clone();
                    self.machines.set_local(id.clone(), name);
                    let local = self.machines.local_mut();
                    local.set_sessions(c.sessions());
                    local.pins = c.pins();
                    self.rekey(&old, &id);
                }
            } else if self.machines.get(&id).is_none()
                && self.machines.list.len() < super::super::super::machines::MAX_MACHINES
            {
                let view = MachineView::cached(id, c.name.clone(), c.shared, c.sessions(), c.pins());
                self.machines.list.push(view);
            }
        }
        self.rebuild();
        self.keep_machines();
    }

    /// Everything kept of `old`'s sessions belongs to `new` from now on
    /// (this machine's id, once its daemon says it).
    pub(in super::super) fn rekey(&mut self, old: &MachineId, new: &MachineId) {
        if old == new {
            return;
        }
        for pane in self.panes.values_mut().filter(|p| &p.machine == old) {
            pane.machine = new.clone();
        }
        let move_place = |p: &mut Place| {
            if &p.machine == old {
                p.machine = new.clone();
            }
        };
        self.strip.order.iter_mut().for_each(move_place);
        let mut seen = BTreeSet::new();
        self.strip.order.retain(|p| seen.insert(p.clone()));
        self.strip.hidden = std::mem::take(&mut self.strip.hidden)
            .into_iter()
            .map(|mut p| {
                move_place(&mut p);
                p
            })
            .collect();
        self.strip.pending.iter_mut().for_each(|p| move_place(&mut p.place));
        self.strip.endings.waiting.iter_mut().for_each(|c| move_place(&mut c.place));
        self.rekey_maps(|p| &p.machine == old, |p| Place::new(new.clone(), p.session.clone()));
        if self.tabbed.remove(old) {
            self.tabbed.insert(new.clone());
        }
    }

    /// Re-key the id maps' places that `which` picks with `to`.
    pub(super) fn rekey_maps(&mut self, which: impl Fn(&Place) -> bool, to: impl Fn(&Place) -> Place) {
        let s = &mut self.strip;
        let places = s.tab_keys.values_mut().map(|(p, _)| p).chain(s.pane_keys.values_mut().map(|(p, _)| p));
        for place in places {
            if which(place) {
                *place = to(place);
            }
        }
        s.tab_ids = s.tab_keys.iter().map(|(app, (p, t))| ((p.clone(), *t), *app)).collect();
        s.pane_ids = s.pane_keys.iter().map(|(app, (p, t))| ((p.clone(), *t), *app)).collect();
        s.focus = std::mem::take(&mut s.focus)
            .into_iter()
            .map(|((p, t), f)| ((if which(&p) { to(&p) } else { p }, t), f))
            .collect();
        s.own = std::mem::take(&mut s.own).into_iter().map(|(p, o)| (if which(&p) { to(&p) } else { p }, o)).collect();
        s.confirmed =
            std::mem::take(&mut s.confirmed).into_iter().map(|p| if which(&p) { to(&p) } else { p }).collect();
        if let Some((p, _)) = s.selected.as_mut()
            && which(p)
        {
            *p = to(p);
        }
    }

    /// The machines forgotten since last asked, whose launch-cache files go.
    pub fn take_cache_forgets(&mut self) -> Vec<MachineId> {
        std::mem::take(&mut self.cache_forgets).into_iter().collect()
    }

    /// The machines whose sessions changed since last asked, for the
    /// launch cache: only those listed since launch, by their key's id.
    pub fn take_cache_writes(&mut self) -> Vec<super::super::super::cache::Cached> {
        let keys = std::mem::take(&mut self.cache_writes);
        let local = self.machines.local_id().clone();
        keys.iter()
            .filter_map(|k| self.machines.get(k))
            .filter(|m| m.listed && m.id.is_file_name())
            .map(|m| {
                let mut c =
                    super::super::super::cache::Cached::of(&m.id, &m.name, m.id == local, &m.sessions, m.pins.as_ref());
                c.shared = m.is_shared();
                c
            })
            .collect()
    }

    /// Hide `machine`'s groups (or only `session`'s) from this strip: it
    /// is being forgotten or left. Nothing is sent: the
    /// structures there stay as they are.
    pub(in super::super) fn hide_tabs_of(&mut self, machine: &MachineId, session: Option<&SessionId>) {
        let places: Vec<Place> = self
            .strip
            .tab_keys
            .values()
            .map(|(p, _)| p.clone())
            .filter(|p| &p.machine == machine && session.is_none_or(|s| &p.session == s))
            .collect();
        self.strip.hidden.extend(places);
        self.strip.pending.retain(|p| !(&p.place.machine == machine && session.is_none_or(|s| &p.place.session == s)));
        self.rebuild();
        self.layout_changed = true;
    }

    /// Whether `machine` answers edits now, or why not: listed since
    /// launch, and reached (an edit is never queued).
    pub(in super::super) fn reachable(&self, machine: &MachineId) -> Result<(), Said> {
        if let Some(why) = self.refused_on(machine) {
            return Err(why);
        }
        match self.machines.get(machine) {
            Some(m) if m.listed => Ok(()),
            Some(m) if m.kind == super::super::super::machines::Kind::Local => Err(refusals::not_connected().into()),
            Some(m) => Err(refusals::not_connected_yet(Theirs::name(&m.name)).into()),
            None => Err(refusals::no_longer_dialed().into()),
        }
    }

    /// What a pane on `machine` says while it can't show its terminal
    /// (its machine not listed since launch, or not answering): `None`
    /// once it can attach.
    pub(in super::super) fn waiting_note(&self, machine: &MachineId) -> Option<Said> {
        let m = self.machines.get(machine)?;
        if m.kind == super::super::super::machines::Kind::Local {
            return match (&self.daemon, m.listed) {
                (Daemon::Connected, true) => None,
                (Daemon::Unavailable(_), _) => Some(refusals::not_connected().into()),
                _ => Some(footer::connecting().into()),
            };
        }
        let connecting = || refusals::connecting_to(Theirs::name(&m.name)).into();
        match (&m.reach, m.listed) {
            (r, true) if r.answers() => None,
            (Reach::Connecting, _) => Some(connecting()),
            (r, _) => Some(r.refusal(&m.name).unwrap_or_else(connecting)),
        }
    }

    /// Whether `machine`'s tabs are dulled: it isn't answering now.
    pub(in super::super) fn dulled(&self, machine: &MachineId) -> bool {
        match self.machines.get(machine) {
            Some(m) if m.kind == super::super::super::machines::Kind::Local => self.daemon != Daemon::Connected,
            Some(m) => !m.reach.answers(),
            None => true,
        }
    }
}
