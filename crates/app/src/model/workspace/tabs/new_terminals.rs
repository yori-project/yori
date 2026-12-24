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
use std::path::PathBuf;
use yori_client::{Axis as SAxis, PaneId as SPaneId, SessionId, StartTerminal, Started, TabId as STabId};

impl Workspace {
    /// The focused pane's session and its id there, and the tab's.
    fn focused_key(&self) -> Option<(Place, SPaneId, STabId)> {
        let pane = self.layout.focused()?;
        let (place, sp) = self.strip.pane_keys.get(&pane)?.clone();
        let tab = self.layout.active().and_then(|t| self.tab_key(t.id))?;
        Some((place, sp, tab))
    }

    pub(super) fn room_for_a_tab(&self) -> Result<(), String> {
        let open = self.layout.tabs().len() + self.strip.unshown;
        if open >= MAX_TABS {
            return Err(format!("at most {MAX_TABS} tabs are open on this device: close some first"));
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
    pub(in super::super) fn new_session(&mut self, run: Run) -> Result<(), String> {
        let machine = self.machines.starred_now()?.id.clone();
        self.new_session_on(machine, run).map(drop)
    }

    /// A new session on `machine`, in a new tab, its terminal running
    /// `run` in its home folder: the new tab's pane. This machine's home
    /// folder is known here; another's is its daemon's to choose (its home).
    pub(in super::super) fn new_session_on(&mut self, machine: MachineId, run: Run) -> Result<PaneId, String> {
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
    ) -> Result<PaneId, String> {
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
    ) -> Result<PaneId, String> {
        self.reachable(&machine)?;
        self.room_for_a_terminal(&machine)?;
        self.room_for_a_tab()?;
        let place = self.provisional(machine.clone());
        let (tab, pane) = (STabId::fresh(), SPaneId::fresh());
        self.push_op(place.clone(), Op::Begin(vec![STab { id: tab, root: SNode::pane(pane, None) }]));
        if show {
            self.show_key(&place, tab);
        }
        let app = self.strip.pane_ids.get(&(place, pane)).copied();
        let Some(app) = app else { return Err("the new tab couldn't be drawn".into()) };
        let size = self.panes[&app].cells;
        let (command, conversation) = run.into_parts();
        let keep = Some(self.keep_terminals);
        let what = StartTerminal { session: None, folder, command, size, keep, conversation };
        self.effects.push(Effect::Start { machine, pane: app, what });
        Ok(app)
    }

    /// ⌘T: a new tab in the focused pane's session, after the tab shown,
    /// running `run`.
    pub(in super::super) fn new_tab_in_session(&mut self, run: Run) -> Result<(), String> {
        let Some((place, _, shown)) = self.focused_key() else { return self.new_session(run) };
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
    ) -> Result<PaneId, String> {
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
    ) -> Result<PaneId, String> {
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
            return Err("the new tab couldn't be drawn".into());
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
    pub(in super::super) fn split_check(&self, axis: Axis) -> Result<(Place, SPaneId), String> {
        let Some(focused) = self.layout.focused() else { return Err("there's no pane to split".into()) };
        if self.settings_tab == Some(focused) {
            return Err("the settings tab can't be split".into());
        }
        if self.is_agents_view(focused) {
            return Err("the Agents view can't be split".into());
        }
        if self.viewers.contains_key(&focused) {
            return Err("a file's tab isn't split: open a terminal tab beside it".into());
        }
        let Some((place, sp, _)) = self.focused_key() else { return Err("this pane can't be split".into()) };
        self.editable(&place)?;
        // Its new terminal starts on its machine, solo session or not.
        self.reachable(&place.machine)?;
        self.room_for_a_terminal(&place.machine)?;
        if let Some(mut root) = self.layout.active().map(|t| t.root.clone()) {
            // A pane for the trial only: an id no pane has.
            root.split(focused, axis, PaneId(u64::MAX));
            if !self.fits(&root) {
                return Err(format!(
                    "no room to split: a pane can't be smaller than {MIN_COLS} columns by {MIN_ROWS} rows"
                ));
            }
        }
        Ok((place, sp))
    }

    /// ⌘D and ⌘⇧D: a new terminal beside the focused pane, in its session.
    pub(in super::super) fn split(&mut self, axis: Axis) -> Result<(), String> {
        self.split_running(axis, Run::Shell)
    }

    /// A new terminal beside the focused pane running `run` (a plain shell, a
    /// catalog agent, or a snippet command).
    pub(in super::super) fn split_running(&mut self, axis: Axis, run: Run) -> Result<(), String> {
        let (place, sp) = self.split_check(axis)?;
        let folder = self.focused_folder();
        let (split, new) = (yori_client::SplitId::fresh(), SPaneId::fresh());
        let axis = if axis == Axis::Down { SAxis::Down } else { SAxis::Right };
        self.push_op(place.clone(), Op::Split { pane: sp, axis, split, new, terminal: None });
        let Some(app) = self.strip.pane_ids.get(&(place.clone(), new)).copied() else {
            return Err("the new pane couldn't be drawn".into());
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
    pub fn on_started(&mut self, pane: PaneId, result: Result<Started, String>) {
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
                    p.status = Status::Failed(format!("couldn't start a terminal: {why}"));
                }
                self.send_ops();
                // An SSH run's terminal that never started: its card says so.
                self.install_heard(pane);
                self.update_heard(pane);
                self.resume_refused(pane, &why);
            }
        }
    }
}
