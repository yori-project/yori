//! Starting terminals: a new session, a new tab, a split, and the answer once
//! one has started.

use super::super::super::layout::{Axis, PaneId};
use super::super::super::machines::{MachineId, Place};
use super::super::super::pane::Status;
use super::super::super::run::Run;
use super::super::super::structure::{Op, SNode, STab};
use super::super::effect::Effect;
use super::super::{MIN_COLS, MIN_ROWS, Workspace};
use super::{MAX_TABS, PROVISIONAL, is_provisional};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::panes;
use crate::language::messages::refusals;
use std::path::PathBuf;
use yori_client::{Axis as SAxis, PaneId as SPaneId, SessionId, StartTerminal, Started, TabId as STabId, TerminalId};

impl Workspace {
    /// The focused pane's session and its id there, and the tab's.
    fn focused_key(&self) -> Option<(Place, SPaneId, STabId)> {
        let pane = self.layout.focused()?;
        let (place, sp) = self.strip.pane_keys.get(&pane)?.clone();
        let tab = self.layout.active().and_then(|t| self.tab_key(t.id))?;
        Some((place, sp, tab))
    }

    pub(in super::super) fn room_for_a_tab(&self) -> Result<(), Said> {
        let open = self.layout.tabs().len() + self.strip.unshown;
        if open >= MAX_TABS {
            return Err(refusals::too_many_tabs(Theirs::number(MAX_TABS)).into());
        }
        Ok(())
    }

    /// A provisional place for a new session on `machine`, until its
    /// terminal has started and says which session it is.
    fn provisional(&mut self, machine: MachineId) -> Place {
        self.strip.provisional += 1;
        Place::new(machine, SessionId::new(format!("{PROVISIONAL}{}", self.strip.provisional)))
    }

    /// ⌘N: a new session on the starred machine, in a tab of its own, in
    /// its home folder; a starred machine that isn't
    /// answering starts nothing and says so, never falling back to another.
    /// Its terminal runs `run` (an agent from the new-tab menu).
    pub(in super::super) fn new_session(&mut self, run: Run) -> Result<(), Said> {
        let machine = self.machines.starred_now()?.id.clone();
        self.new_session_on(machine, run).map(drop)
    }

    /// A new session on `machine`, in a new tab, its terminal running
    /// `run` in its home folder: the new tab's pane. This machine's home
    /// folder is known here; another's is its daemon's to choose (its home).
    pub(in super::super) fn new_session_on(&mut self, machine: MachineId, run: Run) -> Result<PaneId, Said> {
        let folder = if &machine == self.machines.local_id() { self.home.clone() } else { None };
        self.new_session_in(machine, folder, run)
    }

    /// A new session on `machine`, in a tab of its own, in `folder` (its
    /// home if none): a pin's new terminal tab where no session is named
    /// after its folder, and [`Workspace::new_session_on`].
    pub(in super::super) fn new_session_in(
        &mut self,
        machine: MachineId,
        folder: Option<PathBuf>,
        run: Run,
    ) -> Result<PaneId, Said> {
        self.start_session(machine, folder, run, true)
    }

    /// A new session on `machine`, in a tab of its own, in `folder`,
    /// running `run`; the tab is shown only if `show` (an SSH run's
    /// stays behind Add a machine's card).
    pub(in super::super) fn start_session(
        &mut self,
        machine: MachineId,
        folder: Option<PathBuf>,
        run: Run,
        show: bool,
    ) -> Result<PaneId, Said> {
        let pane = self.provisional_tab(&machine, show)?;
        let size = self.panes[&pane].cells;
        let (command, conversation) = run.into_parts();
        let keep = Some(self.keep_terminals);
        let what = StartTerminal { session: None, folder, command, size, keep, conversation };
        self.effects.push(Effect::Start { machine, pane, what });
        Ok(pane)
    }

    /// The machine resolves the agent, saved conversation and folder at
    /// launch. A title, command or session name cannot identify the source.
    pub(in super::super) fn fork_source(&self, id: PaneId) -> Result<(MachineId, TerminalId), &'static str> {
        // A closing pane can remain attached while its end is answered.
        self.layout.tab_of(id).ok_or("that pane has closed")?;
        let pane = self.panes.get(&id).ok_or("focus a terminal to fork its conversation")?;
        let terminal = pane.terminal.as_ref().ok_or("this pane has no terminal yet")?;
        let listed = self.listed(&pane.machine, terminal).ok_or("its machine hasn't listed it")?;
        if pane.status != Status::Live || listed.state != yori_client::TerminalState::Running {
            return Err("fork conversation needs a live terminal");
        }
        Ok((pane.machine.clone(), terminal.clone()))
    }

    /// Ask once, using the new pane's size even when the source is split.
    pub(in super::super) fn fork_conversation(&mut self, machine: MachineId, terminal: TerminalId) -> Result<(), Said> {
        let pane = self.provisional_tab(&machine, true)?;
        let size = self.panes[&pane].cells;
        let keep = self.keep_terminals;
        self.effects.push(Effect::ForkConversation(super::confirmed::ForkRequest {
            machine,
            pane,
            terminal,
            size,
            keep,
        }));
        Ok(())
    }

    /// A refused fork leaves no failed tab. The person may already have
    /// closed it or switched windows while waiting.
    pub fn on_fork_refused(&mut self, pane: PaneId, why: Said) {
        let Some(window) = self.layout.window_of_pane(pane) else { return };
        if !self.place_of_pane(pane).is_some_and(is_provisional) {
            return;
        }
        let why = self.languages.show(&why).text().to_owned();
        if let Err(reason) = self.close_pane(pane) {
            let reason = self.languages.show(&reason).text().to_owned();
            self.say_in(window, Said::AsSent(format!("couldn't fork conversation: {why}. {reason}")));
            return;
        }
        let window = self.view_of(window).map_or_else(|| self.front_window(), |_| window);
        self.say_in(window, Said::AsSent(format!("couldn't fork conversation: {why}")));
    }

    /// The request may have started a session. Leave the placeholder
    /// unattached and warn even if the person already closed it.
    pub fn on_fork_unknown(&mut self, pane: PaneId) {
        let warning: Said = crate::language::messages::panes::fork_unknown().into();
        let Some(window) = self.layout.window_of_pane(pane) else {
            self.say(warning);
            return;
        };
        if !self.place_of_pane(pane).is_some_and(is_provisional) {
            return;
        }
        if let Some(p) = self.panes.get_mut(&pane) {
            p.status = Status::ForkUnknown;
        }
        self.say_in(window, warning);
    }

    /// Reserve the new session's place before asking its machine to start it.
    pub(in super::super) fn provisional_tab(&mut self, machine: &MachineId, show: bool) -> Result<PaneId, Said> {
        self.reachable(machine)?;
        self.room_for_a_terminal(machine)?;
        self.room_for_a_tab()?;
        let place = self.provisional(machine.clone());
        let (tab, pane) = (STabId::fresh(), SPaneId::fresh());
        self.push_op(place.clone(), Op::Begin(vec![STab { id: tab, root: SNode::pane(pane, None) }]));
        if show {
            self.show_key(&place, tab);
        }
        self.strip.pane_ids.get(&(place, pane)).copied().ok_or_else(|| refusals::tab_not_drawn().into())
    }

    /// ⌘T: a new tab in the focused pane's session, after the tab shown,
    /// running `run`.
    pub(in super::super) fn new_tab_in_session(&mut self, run: Run) -> Result<(), Said> {
        let Some((place, _, shown)) = self.focused_key() else { return self.new_session(run) };
        if self.machines.local_launch_blocked() && &place.machine == self.machines.local_id() {
            return self.new_session(run);
        }
        let folder = self.focused_folder();
        self.new_tab_after(place, folder, Some(shown), run).map(drop)
    }

    /// Open a new tab in the focused session when it already belongs to the
    /// explicitly resolved `machine`, else open a new session on `machine`.
    pub(in super::super) fn new_tab_in_focused_session_for(
        &mut self,
        machine: MachineId,
        run: Run,
    ) -> Result<(), Said> {
        let Some((place, _, shown)) = self.focused_key().filter(|(p, _, _)| p.machine == machine) else {
            return self.new_session_on(machine, run).map(drop);
        };
        let folder = self.focused_folder();
        self.new_tab_after(place, folder, Some(shown), run).map(drop)
    }

    /// A new tab in `place`'s session, in `folder`, at the end of its tabs
    /// (a pin's new terminal tab), running `run` (an agent from a pin's
    /// quick action): the new tab's pane.
    pub(in super::super) fn new_tab_in(
        &mut self,
        place: Place,
        folder: Option<PathBuf>,
        run: Run,
    ) -> Result<PaneId, Said> {
        self.reachable(&place.machine)?;
        self.new_tab_after(place, folder, None, run)
    }

    /// A new tab in `place`'s session, after its tab `shown` (at the end if
    /// `None`), in `folder`, running `run`: the new tab's pane.
    fn new_tab_after(
        &mut self,
        place: Place,
        folder: Option<PathBuf>,
        shown: Option<STabId>,
        run: Run,
    ) -> Result<PaneId, Said> {
        self.editable(&place)?;
        // Its new terminal starts on its machine, solo session or not.
        self.reachable(&place.machine)?;
        self.room_for_a_terminal(&place.machine)?;
        self.room_for_a_tab()?;
        let tabs = self.shown_tabs(&place);
        let before =
            shown.and_then(|shown| tabs.iter().position(|t| t.id == shown)).and_then(|i| tabs.get(i + 1)).map(|t| t.id);
        let (tab, pane) = (STabId::fresh(), SPaneId::fresh());
        self.push_op(place.clone(), Op::AddTab { tab, pane, terminal: None, before });
        self.show_key(&place, tab);
        let Some(app) = self.strip.pane_ids.get(&(place.clone(), pane)).copied() else {
            return Err(refusals::tab_not_drawn().into());
        };
        let size = self.panes[&app].cells;
        let (command, conversation) = run.into_parts();
        let keep = Some(self.keep_terminals);
        let what = StartTerminal { session: Some(place.session), folder, command, size, keep, conversation };
        self.effects.push(Effect::Start { machine: place.machine, pane: app, what });
        Ok(app)
    }

    /// Show `place`'s tab `tab`, if drawn.
    pub(super) fn show_key(&mut self, place: &Place, tab: STabId) {
        if let Some(id) = self.strip.tab_ids.get(&(place.clone(), tab)).copied() {
            self.layout.show(id);
            self.relayout();
        }
    }

    /// Whether the focused pane may be split along `axis`, and where it
    /// is in its session's structure: the refusal `split` would give,
    /// with nothing changed (the pane menu dims a split by it).
    pub(in super::super) fn split_check(&self, axis: Axis) -> Result<(Place, SPaneId), Said> {
        let Some(focused) = self.layout.focused() else { return Err(refusals::no_pane().into()) };
        if self.settings_tab == Some(focused) {
            return Err(refusals::cant_split().into());
        }
        if self.is_agents_view(focused) {
            return Err(refusals::cant_split().into());
        }
        if self.viewers.contains_key(&focused) {
            return Err(refusals::cant_split().into());
        }
        let Some((place, sp, _)) = self.focused_key() else { return Err(refusals::cant_split().into()) };
        if self.machines.local_launch_blocked() && &place.machine == self.machines.local_id() {
            return Err(if self.machines.local_hidden() {
                refusals::cant_split().into()
            } else {
                crate::language::messages::sandbox::not_ready().into()
            });
        }
        self.editable(&place)?;
        // Its new terminal starts on its machine, solo session or not.
        self.reachable(&place.machine)?;
        self.room_for_a_terminal(&place.machine)?;
        if let Some(mut root) = self.layout.active().map(|t| t.root.clone()) {
            // A pane for the trial only: an id no pane has.
            root.split(focused, axis, PaneId(u64::MAX));
            if !self.fits(&root) {
                return Err(refusals::no_room_for_a_pane(Theirs::number(MIN_COLS), Theirs::number(MIN_ROWS)).into());
            }
        }
        Ok((place, sp))
    }

    /// ⌘D and ⌘⇧D: a new terminal beside the focused pane, in its session.
    pub(in super::super) fn split(&mut self, axis: Axis) -> Result<(), Said> {
        self.split_running(axis, Run::Shell)
    }

    /// A new terminal beside the focused pane running `run` (a plain shell, a
    /// catalog agent, or a snippet command).
    pub(in super::super) fn split_running(&mut self, axis: Axis, run: Run) -> Result<(), Said> {
        let (place, sp) = self.split_check(axis)?;
        let folder = self.focused_folder();
        let (split, new) = (yori_client::SplitId::fresh(), SPaneId::fresh());
        let axis = if axis == Axis::Down { SAxis::Down } else { SAxis::Right };
        self.push_op(place.clone(), Op::Split { pane: sp, axis, split, new, terminal: None });
        let Some(app) = self.strip.pane_ids.get(&(place.clone(), new)).copied() else {
            return Err(refusals::pane_not_drawn().into());
        };
        self.layout.focus(app);
        self.relayout();
        let size = self.panes[&app].cells;
        let session = Some(place.session.clone());
        let (command, conversation) = run.into_parts();
        let what = StartTerminal { session, folder, command, size, keep: Some(self.keep_terminals), conversation };
        self.effects.push(Effect::Start { machine: place.machine.clone(), pane: app, what });
        Ok(())
    }

    /// The terminal started for `pane`, or why it didn't.
    pub fn on_started(&mut self, pane: PaneId, result: Result<Started, Said>) {
        let Some((place, sp)) = self.strip.pane_keys.get(&pane).cloned() else { return };
        let Some(i) = self.strip.pending.iter().position(|p| p.place == place && p.op.waits_for() == Some(sp)) else {
            return;
        };
        match result {
            Ok(started) => {
                self.resume_started(pane);
                self.strip.pending[i].op.started(sp, &started.terminal);
                if is_provisional(&place) {
                    // The new session's own place from now on, in the strip's order
                    // once: listed by its daemon meanwhile, it may be there already.
                    let real = Place::new(place.machine.clone(), started.session.clone());
                    self.confirmed_start(&real);
                    self.strip.pending.iter_mut().filter(|p| p.place == place).for_each(|p| p.place = real.clone());
                    self.strip.order.retain(|p| *p != real);
                    self.strip.order.iter_mut().filter(|p| **p == place).for_each(|p| *p = real.clone());
                    let (from, to) = (place.clone(), real.clone());
                    self.rekey_maps(|p| *p == from, |_| to.clone());
                }
                if let Some(p) = self.panes.get_mut(&pane) {
                    p.terminal = Some(started.terminal.clone());
                    p.session = Some(started.session.clone());
                    p.status = Status::Attaching;
                    p.attach_sent = true;
                    let (session, machine) = (p.session.clone(), p.machine.clone());
                    self.effects.push(Effect::Attach {
                        machine,
                        pane,
                        terminal: started.terminal,
                        session,
                        size: p.cells,
                    });
                }
                self.layout_changed = true;
                self.rebuild();
                self.send_ops();
            }
            Err(why) => {
                self.strip.pending[i].failed = true;
                if let Some(p) = self.panes.get_mut(&pane) {
                    p.status = Status::Failed(panes::start_failed(why.clone()).into());
                }
                self.send_ops();
                // An SSH run's terminal that never started: its card says so.
                self.install_heard(pane);
                self.update_heard(pane);
                self.resume_refused(pane, why);
            }
        }
    }
}
