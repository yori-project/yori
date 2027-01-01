//! Every machine the sidebar shows: this
//! machine, then each machine this home is an Owner of, and each that
//! shares sessions with it ("Shared with you"), with how it is reached,
//! its sessions and its pins as the app's client of it last said them.
//!
//! This is the seam the rest of the app reads (the tab strip, the pins):
//! per machine, its [`MachineId`] (what the bridge's client of it is kept
//! under: effects that name a machine reach that client), its [`Reach`]
//! and its session list. The star, the order and which machines are
//! collapsed are this device's own, kept in `window-state.json`.

use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{refusals, sandbox as sandbox_msg};
use std::collections::BTreeSet;
use std::time::SystemTime;
use yori_client::{Gives, Machine};

mod files_not_read;
mod kept_unseen;
mod machine_id;
mod machine_view;
mod pinned;
mod place;
mod reach;
mod sandbox_visibility;
mod session_view;
mod told;
mod unreachable;

pub use files_not_read::FilesShown;
pub use kept_unseen::KeptUnseen;
pub use machine_id::MachineId;
pub use machine_view::{Kind, MachineView, SharedRow, version_short};
pub use place::Place;
pub use reach::{Reach, round_trip, seen, seen_short};
pub use session_view::{SessionView, Source};
pub use told::Told;
pub use unreachable::Unreachable;

/// The most other machines the app keeps a client of at once (the owner's
/// limit): the starred one, every one with
/// a tab open (kept even past this: tabs are bounded on their own, 128),
/// then those expanded in the sidebar, in its order. Machines past the
/// 32nd start collapsed.
pub const KEPT: usize = 32;
/// The most machines drawn: the trust store's.
pub const MAX_MACHINES: usize = 1024;
/// The most session rows drawn under one machine, then "N more".
pub const MAX_SESSION_ROWS: usize = 500;

/// Every machine the sidebar shows, and this device's own choices about
/// them.
#[derive(Debug, Clone)]
pub struct Machines {
    /// This machine first, then the others in this device's order:
    /// the order they were added, unless a row was dragged.
    pub list: Vec<MachineView>,
    /// The order rows were dragged into, by id (this device's own).
    pub order: Vec<MachineId>,
    /// The starred machine: `None` is this machine, the default.
    pub star: Option<MachineId>,
    /// The machines collapsed in the sidebar.
    pub collapsed: BTreeSet<MachineId>,
    /// Whether this home's daemon has listed the machines it dials since
    /// the app opened (the star may name one not known before).
    pub listed: bool,
    /// Every machine this device has listed before (kept in `window-state.json`):
    /// only one not among them is new here, and may start collapsed.
    pub known: BTreeSet<MachineId>,
    /// This machine's own home relay, as a person reads it, or why it has
    /// none, as its daemon told this app: `None`
    /// while it hasn't told.
    pub this_relay: Option<Result<String, yori_client::NoRelay>>,
    /// Whether this machine goes direct, as its daemon says.
    pub direct_paths: yori_client::DirectPaths,
    /// The forwards this machine's daemon holds, as it told this app.
    pub forwards: super::forwards::Forwards,
    /// Running without a local daemon (`YORI_REMOTE_ONLY=1` / Windows).
    pub remote_only: bool,
    /// True when the sandbox hides `This machine` from the sidebar (`SandboxOnly`).
    pub sandbox_hides_local: bool,
    /// True while `SandboxOnly` awaits startup/restart so implicit launches stay off host.
    pub sandbox_blocks_local_launch: bool,
    /// Machine ID of the active local sandbox VM, if known.
    pub sandbox_id: Option<MachineId>,
}

impl Machines {
    /// Whether any is moving to a direct path now: its mark's dashes move.
    pub fn any_moving(&self) -> bool {
        use yori_client::Path::MovingToDirect;
        self.list.iter().any(|m| matches!(&m.reach, Reach::Online { path: MovingToDirect { .. }, .. }))
    }

    /// Only this machine, by its name, until its daemon has said its key.
    pub fn new(local_name: String) -> Machines {
        Machines {
            list: vec![MachineView::new(MachineId::new("local"), local_name, Kind::Local, Vec::new())],
            order: Vec::new(),
            star: None,
            collapsed: BTreeSet::new(),
            listed: false,
            known: BTreeSet::new(),
            this_relay: None,
            direct_paths: yori_client::DirectPaths::On,
            forwards: super::forwards::Forwards::default(),
            remote_only: crate::paths::remote_only_mode(),
            sandbox_hides_local: false,
            sandbox_blocks_local_launch: false,
            sandbox_id: None,
        }
    }

    /// This machine.
    pub fn local(&self) -> &MachineView {
        &self.list[0]
    }

    /// This machine, to change.
    pub fn local_mut(&mut self) -> &mut MachineView {
        &mut self.list[0]
    }

    /// This machine's id.
    pub fn local_id(&self) -> &MachineId {
        &self.list[0].id
    }

    /// Machine `id`.
    pub fn get(&self, id: &MachineId) -> Option<&MachineView> {
        self.list.iter().find(|m| &m.id == id)
    }

    /// Machine `id`, to change.
    pub fn get_mut(&mut self, id: &MachineId) -> Option<&mut MachineView> {
        self.list.iter_mut().find(|m| &m.id == id)
    }

    /// The machine named `who` here: its name, or its id (or one this
    /// machine's id starts with, at least 8 digits). Ambiguity is refused.
    pub fn find(&self, who: &str) -> Result<&MachineView, Said> {
        if let Some(m) = self.list.iter().find(|m| m.name == who || m.id.as_str() == who) {
            return Ok(m);
        }
        let digits: String = who.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
        if digits.len() >= 8 {
            let found: Vec<&MachineView> = self.list.iter().filter(|m| m.id.as_str().starts_with(&digits)).collect();
            if let [one] = found.as_slice() {
                return Ok(one);
            }
        }
        Err(refusals::machine_called(Theirs::name(who)).into())
    }

    /// This machine's key is known: it is called `name` with id `id`.
    pub fn set_local(&mut self, id: MachineId, name: String) {
        let local = self.local_mut();
        local.id = id;
        if !name.is_empty() {
            local.name = name;
        }
    }

    /// The machines this home dials, as its daemon listed them: each new
    /// one is added (connecting), one no longer listed goes, and each
    /// listed keeps what its client said. At most [`MAX_MACHINES`].
    pub fn set_dialed(&mut self, dialed: Vec<Machine>) {
        let local = self.list.remove(0);
        let mut old: Vec<MachineView> = std::mem::take(&mut self.list);
        let mut list = vec![local];
        for m in dialed.into_iter().take(MAX_MACHINES) {
            let id = MachineId::of(&m.fingerprint);
            if id == list[0].id || list.iter().any(|x| x.id == id) {
                continue;
            }
            let kind = match m.gives {
                Gives::Owner => Kind::Owner,
                Gives::Sessions(given) => Kind::Shared(given),
            };
            let view = match old.iter().position(|o| o.id == id) {
                Some(i) => {
                    let mut v = old.swap_remove(i);
                    v.name = m.name;
                    v.kind = kind;
                    v.addresses = m.addresses;
                    v.ssh = m.ssh;
                    v.last_seen = m.last_seen;
                    v.relay = m.relay;
                    v.daemon_is_sandbox = m.is_sandbox;
                    v.is_sandbox = m.is_sandbox;
                    v
                }
                None => {
                    let mut v = MachineView::new(id, m.name, kind, m.addresses);
                    v.ssh = m.ssh;
                    v.last_seen = m.last_seen;
                    v.relay = m.relay;
                    v.daemon_is_sandbox = m.is_sandbox;
                    v.is_sandbox = m.is_sandbox;
                    v
                }
            };
            list.push(view);
        }
        self.list = list;
        self.apply_sandbox_flag();
        self.listed = true;
        self.sort();
        // Past the 32nd in this device's order, a machine new to this
        // device starts collapsed (KEPT); one it knew keeps what it had.
        let new: Vec<MachineId> = self
            .owned()
            .skip(1)
            .enumerate()
            .filter(|(i, m)| *i >= KEPT && !self.known.contains(&m.id))
            .map(|(_, m)| m.id.clone())
            .collect();
        self.collapsed.extend(new);
        let ids: BTreeSet<MachineId> = self.list.iter().map(|m| m.id.clone()).collect();
        self.known = ids.iter().filter(|m| *m != self.local_id()).cloned().collect();
        if self.star.as_ref().is_some_and(|s| !ids.contains(s)) {
            self.star = None;
        }
        // What this device kept of a machine forgotten goes with it.
        self.collapsed.retain(|m| ids.contains(m));
        self.order.retain(|m| ids.contains(m));
    }

    /// Put the others in this device's order: an unplaced local sandbox sits
    /// directly under this machine, then machines in this device's dragged
    /// order, then the rest as their daemon listed them.
    fn sort(&mut self) {
        let order = &self.order;
        let local_sandbox = self.sandbox_id.as_ref();
        let local = self.list.remove(0);
        let mut rest: Vec<(usize, MachineView)> = self.list.drain(..).enumerate().collect();
        rest.sort_by_key(|(i, m)| {
            if let Some(pos) = order.iter().position(|o| o == &m.id) {
                (1, pos, *i)
            } else if local_sandbox == Some(&m.id) {
                (0, 0, *i)
            } else {
                (2, 0, *i)
            }
        });
        self.list = std::iter::once(local).chain(rest.into_iter().map(|(_, m)| m)).collect();
    }

    /// Move machine `id`'s row before the row at `to` among the machines
    /// under "Machines" (dragged; this machine stays first).
    pub fn move_row(&mut self, id: &MachineId, to: usize) -> bool {
        let mut owned: Vec<MachineId> = self.owned().map(|m| m.id.clone()).collect();
        let Some(from) = owned.iter().position(|m| m == id) else { return false };
        if from == 0 || to == 0 {
            return false;
        }
        let it = owned.remove(from);
        let to = if to > from { to - 1 } else { to }.min(owned.len());
        owned.insert(to.max(1), it);
        if owned.iter().skip(1).eq(self.owned().skip(1).map(|m| &m.id)) {
            return false;
        }
        self.order = owned.into_iter().skip(1).collect();
        self.sort();
        true
    }

    /// The machines under "Machines": this one, then those this home owns.
    pub fn owned(&self) -> impl Iterator<Item = &MachineView> {
        self.list.iter().filter(|m| !m.is_shared())
    }

    /// Owned machines shown in the sidebar and rail: hides `Kind::Local` when
    /// running in remote-only (daemonless) mode or sandbox-only visibility.
    pub fn visible_owned(&self) -> impl Iterator<Item = &MachineView> {
        self.owned().filter(|m| !(self.local_hidden() && m.kind == Kind::Local))
    }

    /// The machines whose sessions are under "Shared with you".
    pub fn shared(&self) -> impl Iterator<Item = &MachineView> {
        self.list.iter().filter(|m| m.is_shared())
    }

    /// The starred machine: this machine unless another is starred.
    /// In `SandboxOnly` mode, deterministically targets `sandbox_id` (never
    /// falling back to an unrelated server). In `remote_only` mode, defaults
    /// to the first paired owned server.
    pub fn starred(&self) -> &MachineView {
        if self.sandbox_hides_local {
            return self.sandbox_id.as_ref().and_then(|s| self.get(s)).unwrap_or(self.local());
        }
        if self.remote_only {
            return self
                .star
                .as_ref()
                .and_then(|s| self.get(s))
                .filter(|m| m.kind != Kind::Local)
                .or_else(|| self.visible_owned().next())
                .unwrap_or(self.local());
        }
        self.star.as_ref().and_then(|s| self.get(s)).unwrap_or(self.local())
    }

    /// The starred machine, or why new sessions can't be told where to
    /// start yet: another machine is starred, and the machines this home
    /// dials haven't been listed since the app opened.
    pub fn starred_now(&self) -> Result<&MachineView, Said> {
        if self.sandbox_hides_local {
            return self.sandbox_id.as_ref().and_then(|s| self.get(s)).ok_or_else(|| sandbox_msg::not_ready().into());
        }
        if self.sandbox_blocks_local_launch {
            return Err(sandbox_msg::not_ready().into());
        }
        if self.remote_only && self.visible_owned().next().is_none() {
            return Err(refusals::add_server_first().into());
        }
        match &self.star {
            Some(s) if !self.listed && self.get(s).is_none() => Err(refusals::starred_unknown().into()),
            _ => Ok(self.starred()),
        }
    }

    /// Star machine `id` (one star: it moves).
    pub fn set_star(&mut self, id: &MachineId) {
        self.star = if id == self.local_id() { None } else { Some(id.clone()) };
    }

    /// Whether machine `id`'s sessions are hidden in the sidebar.
    pub fn is_collapsed(&self, id: &MachineId) -> bool {
        self.collapsed.contains(id)
    }

    /// Which other machines the app keeps a client of ([`KEPT`]): the
    /// starred one, every one with a tab open (`has_tabs`, kept even past
    /// the limit), then those expanded, in the sidebar's order (those under
    /// "Machines", then those sharing sessions, which have no row to
    /// collapse), up to [`KEPT`] in all. The rest are not checked.
    pub fn kept(&self, has_tabs: impl Fn(&MachineId) -> bool) -> Vec<MachineId> {
        let mut kept: Vec<MachineId> = Vec::new();
        let local = self.local_id();
        let active_star = if self.sandbox_hides_local { self.sandbox_id.as_ref() } else { self.star.as_ref() };
        if let Some(star) = active_star.filter(|s| *s != local && self.get(s).is_some()) {
            kept.push(star.clone());
        }
        for m in self.list.iter().skip(1) {
            if has_tabs(&m.id) && !kept.contains(&m.id) {
                kept.push(m.id.clone());
            }
        }
        self.keep_the_rest(&mut kept);
        // In the sidebar's order, so the set compares the same each time.
        let order: Vec<&MachineId> = self.list.iter().map(|m| &m.id).collect();
        kept.sort_by_key(|id| order.iter().position(|o| *o == id));
        kept
    }

    /// Up to [`KEPT`] in all, every other machine not `kept` yet, expanded
    /// ones first: collapsing a row only hides it, its connection stays.
    /// Past the limit, expanding one is what gets it checked.
    fn keep_the_rest(&self, kept: &mut Vec<MachineId>) {
        for collapsed in [false, true] {
            for m in self.owned().skip(1).chain(self.shared()) {
                if kept.len() >= KEPT {
                    break;
                }
                if self.collapsed.contains(&m.id) == collapsed && !kept.contains(&m.id) {
                    kept.push(m.id.clone());
                }
            }
        }
    }

    /// When any row's meta next changes by itself.
    pub fn next_change(&self, now: SystemTime) -> Option<SystemTime> {
        self.list.iter().filter_map(|m| m.shown_reach().next_change(now)).min()
    }
}

#[cfg(test)]
mod tests;

/// Test support: fingerprints without a daemon.
#[cfg(test)]
pub(crate) mod tests_support {
    use yori_client::Fingerprint;

    /// A fingerprint whose every byte is `n`.
    pub fn fingerprint(n: u8) -> Fingerprint {
        Fingerprint::parse(&format!("{n:02x}").repeat(8)).expect("16 hex digits")
    }

    /// A daemon's build as a stamped version says it.
    pub fn build(version: &str) -> yori_client::Build {
        let v = yori_version::Version::parse(version);
        yori_client::Build { release: v.release.into(), build: "0123456789ab".into(), made: v.made() }
    }
}
