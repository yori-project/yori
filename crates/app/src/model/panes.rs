//! Every terminal the app has open, each once, whatever number of panes show
//! it: a machine lets one connection attach a terminal once. A pane that
//! shows one names it ([`Panes::get`]). The terminal's own name is the pane it
//! was first shown in ([`Pane::id`]): that is what its attachment goes by,
//! and it stays when that pane goes and another still shows it.

use super::layout::PaneId;
use super::machines::MachineId;
use super::pane::Pane;
use std::collections::BTreeMap;
use std::ops::Index;
use yori_client::TerminalId;

/// Every terminal open, and the panes that show them.
#[derive(Default)]
pub struct Panes {
    /// By their own names.
    open: BTreeMap<PaneId, Pane>,
    /// The terminal each pane shows, by its own name.
    shown: BTreeMap<PaneId, PaneId>,
    /// As `shown`, for the panes that went since [`Panes::forget_gone`].
    gone: BTreeMap<PaneId, PaneId>,
    /// The pane each terminal in several was last used in, which sizes it.
    used: BTreeMap<PaneId, PaneId>,
}

impl Panes {
    /// The own name of the terminal `pane` shows, or that is itself one.
    pub fn name_of(&self, pane: PaneId) -> Option<PaneId> {
        self.shown.get(&pane).copied().or_else(|| self.open.contains_key(&pane).then_some(pane))
    }

    /// The terminal `pane` shows.
    pub fn get(&self, pane: &PaneId) -> Option<&Pane> {
        self.open.get(&self.name_of(*pane)?)
    }

    /// As [`Panes::get`], to change it.
    pub fn get_mut(&mut self, pane: &PaneId) -> Option<&mut Pane> {
        self.open.get_mut(&self.name_of(*pane)?)
    }

    /// Whether `pane` shows a terminal.
    pub fn contains_key(&self, pane: &PaneId) -> bool {
        self.name_of(*pane).is_some()
    }

    /// Whether `a` and `b` show the same terminal.
    pub fn are_one(&self, a: PaneId, b: PaneId) -> bool {
        self.name_of(a).is_some_and(|name| self.name_of(b) == Some(name))
    }

    /// Every pane that shows a terminal.
    pub fn keys(&self) -> impl Iterator<Item = &PaneId> {
        self.shown.keys()
    }

    /// Every pane that shows a terminal, with it: one in several comes once
    /// for each.
    pub fn shown(&self) -> impl Iterator<Item = (PaneId, &Pane)> {
        self.shown.iter().filter_map(|(pane, name)| Some((*pane, self.open.get(name)?)))
    }

    /// Every pane that shows `terminal` of `machine`.
    pub fn showing(&self, machine: &MachineId, terminal: &TerminalId) -> impl Iterator<Item = PaneId> {
        let name = self.named(machine, terminal);
        self.shown.iter().filter(move |(_, shows)| Some(**shows) == name).map(|(pane, _)| *pane)
    }

    /// The own name of `terminal` of `machine`, if it is open.
    pub fn named(&self, machine: &MachineId, terminal: &TerminalId) -> Option<PaneId> {
        self.values().find(|p| &p.machine == machine && p.terminal.as_ref() == Some(terminal)).map(|p| p.id)
    }

    /// Each terminal once, by its own name.
    pub fn iter(&self) -> impl Iterator<Item = (&PaneId, &Pane)> {
        self.open.iter()
    }

    /// As [`Panes::iter`], to change them.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&PaneId, &mut Pane)> {
        self.open.iter_mut()
    }

    /// Each terminal once.
    pub fn values(&self) -> impl Iterator<Item = &Pane> {
        self.open.values()
    }

    /// As [`Panes::values`], to change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Pane> {
        self.open.values_mut()
    }

    /// `pane`, which shows none yet, shows the new terminal `shows`, called
    /// after it.
    pub fn insert(&mut self, pane: PaneId, shows: Pane) {
        debug_assert!(!self.open.contains_key(&pane), "another pane still shows the terminal called {pane}");
        self.open.insert(pane, shows);
        self.shown.insert(pane, pane);
    }

    /// Adopt an existing screen, replacing only an unassigned start placeholder.
    pub(super) fn share_open(&mut self, pane: PaneId, machine: &MachineId, terminal: &TerminalId) -> bool {
        let Some(open) = self.named(machine, terminal) else { return false };
        if open != pane {
            if let Some(placeholder) = self.open.remove(&pane) {
                debug_assert!(placeholder.terminal.is_none() && !placeholder.attach_sent);
            }
            self.show_too(pane, open);
        }
        true
    }

    /// `pane`, which shows none yet, shows the terminal called `name` too.
    pub fn show_too(&mut self, pane: PaneId, name: PaneId) {
        self.shown.insert(pane, name);
    }

    /// `pane` shows its terminal no more: the terminal, if no pane does now.
    pub fn remove(&mut self, pane: &PaneId) -> Option<Pane> {
        let name = self.shown.remove(pane)?;
        self.gone.insert(*pane, name);
        self.used.retain(|_, used| used != pane);
        if self.shown.values().any(|shows| *shows == name) {
            return None;
        }
        self.open.remove(&name)
    }

    /// The own name of the terminal `pane` shows, or showed until it went
    /// this turn.
    pub fn name_of_latest(&self, pane: PaneId) -> Option<PaneId> {
        self.name_of(pane).or_else(|| self.gone.get(&pane).copied())
    }

    /// What went is forgotten: nothing names it any more.
    pub fn forget_gone(&mut self) {
        self.gone.clear();
    }

    /// Whether any terminal is in several panes.
    pub fn any_in_several(&self) -> bool {
        self.shown.len() > self.open.len()
    }

    /// `pane` has the keyboard, so it sizes its terminal from now on. Whether
    /// another did.
    pub fn use_in(&mut self, pane: PaneId) -> bool {
        let Some(name) = self.shown.get(&pane) else { return false };
        self.used.insert(*name, pane) != Some(pane)
    }

    /// Whether `pane` is the one of `placed`, which have a size, that sizes
    /// its terminal: the one last used, else the first.
    pub fn sizes(&self, pane: PaneId, mut placed: impl Iterator<Item = PaneId> + Clone) -> bool {
        if !self.any_in_several() {
            return true;
        }
        let used = self.name_of(pane).and_then(|name| self.used.get(&name)).copied();
        let used = used.filter(|used| placed.clone().any(|placed| placed == *used));
        used.or_else(|| placed.find(|placed| self.are_one(*placed, pane))) == Some(pane)
    }
}

impl Index<&PaneId> for Panes {
    type Output = Pane;

    fn index(&self, pane: &PaneId) -> &Pane {
        self.get(pane).expect("the pane shows a terminal")
    }
}

#[cfg(test)]
mod tests;
