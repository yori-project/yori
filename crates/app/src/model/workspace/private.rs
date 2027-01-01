//! The Owner's private move, in the app: a session's
//! Owner takes a pane's terminal out of a **shared** session into a private
//! session of their own, by dragging the pane's bar onto a strip or by
//! "Move pane to a private session" (`pane.to-private`).
//!
//! The machine's daemon decides everything (D27): who may, every refusal
//! and its words, the new session's name, an agent's helpers going with
//! it, a tab's only pane staying, and closing the others' panes. This app
//! only asks
//! ([`Effect::MovePrivate`]) and shows what it is told:
//!
//! - **Asking.** A pane lifts for the private move only where its machine
//!   says this app is an Owner of a shared session ([`Workspace::lifts`]);
//!   anyone else's stays. The command asks whoever picks
//!   it, and a refusal is said on the pane's bar in the daemon's words.
//! - **Where it lands** ([`Workspace::adopt_private`]). The terminal keeps
//!   its id, so once its machine lists it in another session and its old
//!   session's tabs no longer show it, this app gives the new session (a
//!   solo one: this device's own layout) one tab of that terminal, in
//!   the window it was asked from, its group where it was dropped, shown
//!   and focused. The pane is the same pane: its attachment, screen and
//!   scrollback carry on, as its channel does on its machine.
//! - **The others** are told nothing ("The pane
//!   should disappear and there deamon shared layout would update
//!   naturally"): their pane on it goes as the shared session's tabs lose
//!   it, as any pane closed elsewhere does, and focus goes as then.
//! - **Only a pane of a split** ("No, never"): a
//!   tab's only pane never goes private, by drag (its bar drags its tab)
//!   or by the command, refused here as `pane.to-tab` is, and by its
//!   machine's daemon whatever a client asks.

use super::tabs::{Own, is_provisional};
use super::*;
use crate::language::Said;
use crate::language::messages::refusals;
use yori_client::{PaneId as SPaneId, Role, TabId as STabId};

/// The most private moves waiting for their machines at once: one asked
/// past it is refused here, saying so.
const MAX_GOING: usize = 64;

/// How a pane's bar lifts it ([`Workspace::lifts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lift {
    /// A solo session's pane: to a tab of its own or beside another pane,
    /// this device's own edit.
    Own,
    /// A shared session's pane, by an Owner of the session: onto a strip,
    /// its terminal goes to a private session.
    Private,
}

/// Where the tab of a terminal taken private lands on the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivateSlot {
    /// Its new session's group right after the group it left
    /// (`pane.to-private`).
    AfterItsGroup,
    /// Its group before the group of this tab (a drop on the strip).
    BeforeGroupOf(TabId),
    /// Its group after every other session's.
    End,
}

/// Where a new session's group goes among the strip's.
#[derive(Debug, Clone, PartialEq, Eq)]
enum At {
    Before(Place),
    After(Place),
    End,
}

/// A terminal this app asked its machine to move to a private session,
/// until it is there or refused.
#[derive(Debug, Clone)]
pub(in crate::model) struct GoingPrivate {
    /// Which ask, for its answer.
    op: u64,
    /// The terminal, which keeps its id.
    terminal: TerminalId,
    /// The pane that showed it when asked.
    pane: PaneId,
    /// The session it leaves.
    from: Place,
    /// The window its tab goes to.
    window: WindowId,
    /// Where its new session's group goes.
    at: At,
}

impl Workspace {
    /// How pane `pane`'s bar lifts it, or why it stays: a solo session's pane
    /// is this device's to move; a shared session's lifts only for an Owner of
    /// the session, by the role its machine says this app has there (never
    /// guessed), to go private, and only out of a split (a tab's only pane
    /// never goes private); for anyone else it stays,
    /// the bar saying why.
    pub fn lifts(&self, pane: PaneId) -> Result<Lift, Said> {
        let stays = match self.movable(pane) {
            Ok(()) => return Ok(Lift::Own),
            Err(why) => why,
        };
        let Some((place, _)) = self.strip.pane_keys.get(&pane).cloned() else { return Err(stays) };
        let shared = self.place_session(&place).is_some_and(|s| s.shared);
        if is_provisional(&place) || !shared || self.role(&place) != Role::Owner || self.alone_in_its_tab(pane) {
            return Err(stays);
        }
        // Its machine has to answer the ask: not lifted only to be told no.
        self.reachable(&place.machine)?;
        Ok(Lift::Private)
    }

    /// Whether pane `pane` is its tab's only pane.
    fn alone_in_its_tab(&self, pane: PaneId) -> bool {
        self.layout.tab_of(pane).is_some_and(|t| self.terminal_count(t) < 2)
    }

    /// Whether pane `pane`'s bar takes its terminal to a private session
    /// when dragged onto a strip ([`Lift::Private`]).
    pub fn goes_private(&self, pane: PaneId) -> bool {
        self.lifts(pane) == Ok(Lift::Private)
    }

    /// Ask pane `pane`'s machine to move its terminal to a private session
    /// of this person's, its tab to land at `slot` of the
    /// current window's strip. But for a tab's only pane, which never goes,
    /// nothing is decided here: the daemon answers
    /// ([`Workspace::on_moved_private`]), and the pane stays as it is
    /// until its machine lists the terminal in its new session.
    pub fn move_to_private(&mut self, pane: PaneId, slot: PrivateSlot) -> Result<(), Said> {
        self.require_tab_pane(pane)?;
        let Some((place, _)) = self.strip.pane_keys.get(&pane).cloned() else {
            return Err(refusals::only_session_panes().into());
        };
        if is_provisional(&place) {
            return Err(refusals::still_starting().into());
        }
        let Some(terminal) = self.panes.get(&pane).and_then(|p| p.terminal.clone()) else {
            return Err(refusals::still_starting().into());
        };
        // A tab's only pane never goes private:
        // not asked, as `pane.to-tab` isn't; its machine would refuse it.
        if self.alone_in_its_tab(pane) {
            return Err(refusals::only_pane().into());
        }
        // Asked already: its machine hasn't answered yet.
        if self.strip.going_private.iter().any(|g| g.from.machine == place.machine && g.terminal == terminal) {
            return Ok(());
        }
        if self.strip.going_private.len() >= MAX_GOING {
            return Err(refusals::too_many_moves().into());
        }
        let at = self.private_tab_position(slot, &place);
        self.strip.next_op += 1;
        let op = self.strip.next_op;
        let window = self.layout.current();
        self.strip.going_private.push(GoingPrivate {
            op,
            terminal: terminal.clone(),
            pane,
            from: place.clone(),
            window,
            at,
        });
        self.effects.push(Effect::MovePrivate { machine: place.machine, terminal, op });
        Ok(())
    }

    fn private_tab_position(&self, slot: PrivateSlot, from: &Place) -> At {
        match slot {
            PrivateSlot::AfterItsGroup => At::After(from.clone()),
            PrivateSlot::BeforeGroupOf(tab) => match self.place_of_tab(tab) {
                Some(before) => At::Before(before.clone()),
                None => At::End,
            },
            PrivateSlot::End => At::End,
        }
    }

    /// The machine answered ask `op` ([`Effect::MovePrivate`]): the new
    /// session, which its list has already or soon will
    /// ([`Workspace::adopt_private`]); or its refusal, said on the pane's
    /// bar in its words, nothing changed.
    pub fn on_moved_private(&mut self, op: u64, result: Result<SessionId, Said>) {
        let Some(i) = self.strip.going_private.iter().position(|g| g.op == op) else { return };
        match result {
            Ok(_) => {
                let machine = self.strip.going_private[i].from.machine.clone();
                self.settle_homes(&machine);
                self.rebuild();
            }
            Err(why) => {
                let asked = self.strip.going_private.remove(i);
                self.version += 1;
                self.say_on(asked.pane, why);
            }
        }
    }

    /// Give each terminal this app took private its tab,
    /// once `machine` lists it in another session (`sessions`, its list
    /// now) and the session it left no longer shows it: one tab of that
    /// terminal in its new session, this device's own, in the window
    /// it was asked from, its group where it was dropped; the pane that
    /// showed it goes on showing it, never detached.
    pub(super) fn adopt_private(&mut self, machine: &MachineId, sessions: &[SessionView]) {
        let waiting: Vec<GoingPrivate> =
            self.strip.going_private.iter().filter(|g| &g.from.machine == machine).cloned().collect();
        for asked in waiting {
            let Some(there) = sessions
                .iter()
                .find(|s| s.id != asked.from.session && s.terminals.iter().any(|t| t.id == asked.terminal))
            else {
                continue;
            };
            let still_shown = self
                .machine_tabs(&asked.from)
                .iter()
                .flat_map(|t| t.root.panes())
                .any(|(_, t)| t == Some(&asked.terminal));
            if still_shown {
                continue;
            }
            self.strip.going_private.retain(|g| g.op != asked.op);
            let place = Place::new(machine.clone(), there.id.clone());
            // A session of its own, new to this device: only if its daemon
            // says it is solo is its layout this device's to make.
            if there.shared || self.strip.own.contains_key(&place) {
                continue;
            }
            let (tab, spane) = (STabId::fresh(), SPaneId::fresh());
            let mut tabs = Vec::new();
            st::apply(
                &mut tabs,
                &Op::AddTab { tab, pane: spane, terminal: Some(asked.terminal.clone()), before: None },
            );
            let known: BTreeSet<TerminalId> = [asked.terminal.clone()].into();
            self.strip.own.insert(place.clone(), Own { tabs, known, listed: true });
            // The same pane, if it still shows it: nothing detaches.
            let shows = self.panes.get(&asked.pane).is_some_and(|p| p.terminal.as_ref() == Some(&asked.terminal));
            let was = self.strip.pane_keys.get(&asked.pane).cloned().filter(|(from, _)| *from == asked.from && shows);
            if let Some(key) = was {
                self.strip.pane_ids.remove(&key);
                self.strip.pane_ids.insert((place.clone(), spane), asked.pane);
                self.strip.pane_keys.insert(asked.pane, (place.clone(), spane));
                if let Some(p) = self.panes.get_mut(&asked.pane) {
                    p.session = Some(place.session.clone());
                }
                for w in self.windows.values_mut().filter(|w| w.zoomed == Some(asked.pane)) {
                    w.zoomed = None;
                }
            }
            // Its group, where it was dropped.
            self.strip.order.retain(|p| *p != place);
            let order = &self.strip.order;
            let i = match &asked.at {
                At::Before(p) => order.iter().position(|q| q == p),
                At::After(p) => order.iter().position(|q| q == p).map(|i| i + 1),
                At::End => None,
            };
            self.strip.order.insert(i.unwrap_or(self.strip.order.len()), place.clone());
            self.strip.hidden.remove(&place);
            // Its tab, in the window it was asked from, shown there.
            self.strip.windows.insert((place.clone(), tab), asked.window);
            if asked.window == self.layout.current() {
                self.strip.selected = Some((place, tab));
            } else {
                self.strip.window_selected.push((asked.window, place, tab));
            }
            self.layout_changed = true;
        }
    }
}
