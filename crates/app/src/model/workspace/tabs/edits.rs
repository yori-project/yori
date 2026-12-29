//! This app's edits of a structure: who may make them, each sent to its
//! machine's daemon or kept here for a solo session, and the daemon's answer.

use super::super::super::machines::{Place, SessionView};
use super::super::super::structure::{self as st, Op};
use super::super::Workspace;
use super::super::effect::Effect;
use super::{PROVISIONAL, Pending, is_provisional};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use std::collections::BTreeSet;
use yori_client::{Role, TerminalId};

impl Workspace {
    /// Whether this app may change `place`'s structure now, or why not.
    pub fn editable(&self, place: &Place) -> Result<(), Said> {
        if is_provisional(place) {
            return Err(refusals::still_starting().into());
        }
        // A solo session's tabs are this device's own: changed here at
        // once, whether its machine answers or not.
        if !self.machine_keeps(place) {
            return Ok(());
        }
        self.reachable(&place.machine)?;
        if let Some(why) = self.place_session(place).and_then(|s| s.structure.read_only.clone()) {
            return Err(Said::AsSent(why));
        }
        if self.role(place) == Role::Viewer {
            let name = self.place_name(place).unwrap_or("this session");
            return Err(refusals::viewer_cant_edit(Theirs::name(name)).into());
        }
        Ok(())
    }

    /// This app's role in `place`, as its machine says it: the role its
    /// daemon lists for this app in that session now, and keeps current;
    /// until it has answered since launch (the launch cache keeps no role),
    /// as it said when it let this home in (its trust store's grant); an
    /// Owner of this machine's own sessions.
    pub(in super::super) fn role(&self, place: &Place) -> Role {
        if let Some(role) = self.place_session(place).and_then(SessionView::listed_role) {
            return role;
        }
        if let Some(super::super::super::machines::Kind::Shared(given)) =
            self.machines.get(&place.machine).map(|m| &m.kind)
            && let Some(g) = given.iter().find(|g| g.session == place.session)
        {
            return g.role;
        }
        Role::Owner
    }

    /// Whether this app only watches `pane`'s session: a Viewer there, as
    /// [`Workspace::role`] says it (its machine's grant, D3; never what a
    /// message claims), so it may never drive there and nothing offers it
    /// the take ("watch only").
    pub fn watches_only(&self, pane: &super::super::super::pane::Pane) -> bool {
        self.role_in_pane(pane) == Some(Role::Viewer)
    }

    /// This app's role in `pane`'s session ([`Workspace::role`]), if the
    /// pane is a session's.
    pub fn role_in_pane(&self, pane: &super::super::super::pane::Pane) -> Option<Role> {
        let place = match (self.place_of_pane(pane.id), &pane.session) {
            (Some(place), _) => place.clone(),
            (None, Some(session)) => Place::new(pane.machine.clone(), session.clone()),
            (None, None) => return None,
        };
        Some(self.role(&place))
    }

    /// Draw `op` on `place` now and send it once it can go.
    pub(in super::super) fn push_op(&mut self, place: Place, op: Op) -> u64 {
        // A tab made here opens in the window it was asked from.
        for tab in op.new_tabs() {
            self.strip.windows.insert((place.clone(), tab), self.layout.current());
        }
        self.strip.next_op += 1;
        let id = self.strip.next_op;
        self.strip.pending.push(Pending { id, place, op, sent: false, failed: false, held_by: None });
        self.rebuild();
        self.send_ops();
        self.layout_changed = true;
        id
    }

    /// Draw `op` on `place` now, held until end `ending` is answered done
    /// ([`super::super::ending`]): neither sent nor kept meanwhile, and
    /// the edits after it in its session wait behind it.
    pub(in super::super) fn push_held_op(&mut self, place: Place, op: Op, ending: u64) -> u64 {
        self.strip.next_op += 1;
        let id = self.strip.next_op;
        self.strip.pending.push(Pending { id, place, op, sent: false, failed: false, held_by: Some(ending) });
        self.rebuild();
        self.send_ops();
        self.layout_changed = true;
        id
    }

    /// Send each session's next edit, one at a time and in order, once
    /// every terminal it names has started (the daemon orders them).
    pub(in super::super) fn send_ops(&mut self) {
        self.keep_own_ops();
        self.undo_stranded_own_ops();
        let mut busy: BTreeSet<Place> = self.strip.pending.iter().filter(|p| p.sent).map(|p| p.place.clone()).collect();
        let mut closed: Vec<(Place, Op)> = Vec::new();
        for p in self.strip.pending.iter_mut() {
            if p.failed || busy.contains(&p.place) {
                continue;
            }
            busy.insert(p.place.clone());
            if is_provisional(&p.place) || p.held_by.is_some() {
                continue;
            }
            let Some(edit) = p.op.to_arrange() else { continue };
            p.sent = true;
            if p.op.closes() {
                closed.push((p.place.clone(), p.op.clone()));
            }
            self.effects.push(Effect::Arrange {
                machine: p.place.machine.clone(),
                session: p.place.session.clone(),
                op: p.id,
                edit,
            });
        }
        for (place, op) in &closed {
            self.close_in_own(place, op);
        }
    }

    /// A solo session's own edit waiting behind another, once the session is
    /// shared, is never sent: undone, saying why.
    fn undo_stranded_own_ops(&mut self) {
        let stale: Vec<Pending> = self
            .strip
            .pending
            .iter()
            .filter(|p| p.op.local() && !is_provisional(&p.place) && self.machine_keeps(&p.place))
            .cloned()
            .collect();
        if stale.is_empty() {
            return;
        }
        self.strip.pending.retain(|p| !stale.iter().any(|s| s.id == p.id));
        for done in &stale {
            let why = self.stays_put(&done.place);
            self.refused(done, why);
        }
        self.rebuild();
    }

    /// A solo session's edits are this device's own: each
    /// is kept here, in order, as soon as every terminal it names has
    /// started, and nothing is sent. One that waits for its terminal holds
    /// up those after it in its session, drawn meanwhile; one sent to its
    /// machine while the session was shared is the machine's to answer.
    fn keep_own_ops(&mut self) {
        let mut held: BTreeSet<Place> = BTreeSet::new();
        let mut kept = false;
        let mut i = 0;
        while i < self.strip.pending.len() {
            let p = &self.strip.pending[i];
            if p.failed {
                i += 1;
                continue;
            }
            let mine = !p.sent
                && p.held_by.is_none()
                && !held.contains(&p.place)
                && !is_provisional(&p.place)
                && self.removed(&p.place.machine).is_none()
                && !self.machine_keeps(&p.place)
                && p.op.ready();
            if !mine {
                held.insert(p.place.clone());
                i += 1;
                continue;
            }
            let done = self.strip.pending.remove(i);
            let _ = self.close_settled(done.id, true);
            let own = self.strip.own.entry(done.place.clone()).or_default();
            st::apply(&mut own.tabs, &done.op);
            let placed: Vec<TerminalId> =
                own.tabs.iter().flat_map(|t| t.root.panes()).filter_map(|(_, t)| t.cloned()).collect();
            own.known.extend(placed);
            // Its last tab closed: this device shows the session no more.
            if own.tabs.is_empty() {
                self.strip.own.remove(&done.place);
            }
            kept = true;
        }
        if kept {
            self.layout_changed = true;
        }
    }

    /// The daemon answered edit `op`: done (the session list has it
    /// already), or refused, which undoes it, its reason in the pane bar.
    pub fn on_arranged(&mut self, op: u64, result: Result<(), Said>) {
        let Some(i) = self.strip.pending.iter().position(|p| p.id == op) else { return };
        let done = self.strip.pending.remove(i);
        let ends_a_terminal = self.close_settled(op, result.is_ok());
        if done.op.closes() && result.is_err() {
            self.copy_shared_again(&done.place);
        }
        self.rebuild();
        if let Err(why) = result {
            // A close after its terminal's end, of a pane already gone
            // elsewhere: the pane is gone either way, nothing to say.
            let gone =
                matches!(done.op, Op::ClosePane(sp) if !self.strip.pane_ids.contains_key(&(done.place.clone(), sp)));
            if !(ends_a_terminal && gone) {
                self.refused(&done, why);
            }
        }
        self.send_ops();
        self.layout_changed = true;
    }

    /// Say `why` `done` was refused, in the pane bar of the pane it was
    /// about (or its session's focused pane), else in the footer.
    fn refused(&mut self, done: &Pending, why: Said) {
        // Its session is gone (its last terminal ended, an SSH run's once
        // done): there's nothing left to change or say.
        let listed = self
            .machines
            .get(&done.place.machine)
            .is_some_and(|m| m.sessions.iter().any(|s| s.id == done.place.session));
        if !listed && !done.place.session.as_str().starts_with(PROVISIONAL) {
            return;
        }
        let about = match &done.op {
            Op::Split { pane, .. } | Op::ClosePane(pane) | Op::ToTab { pane, .. } | Op::MovePane { pane, .. } => {
                self.strip.pane_ids.get(&(done.place.clone(), *pane)).copied()
            }
            _ => None,
        };
        let about = about.or_else(|| {
            let tab = self.layout.tabs().iter().find(|t| self.place_of_tab(t.id) == Some(&done.place))?;
            Some(tab.stored_focus())
        });
        match about.and_then(|p| self.panes.get_mut(&p)) {
            Some(p) => p.refused = Some((why, std::time::Instant::now())),
            None => self.win_mut().message = Some(why),
        }
    }
}
