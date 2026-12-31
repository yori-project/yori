//! The setup screen on the workspace: when it opens by itself, and what is
//! sent when the person answers. What it says of each machine is `rows`.

mod actions;
mod rows;

pub use rows::{Phase, RowShown, RowState, step_said};

use super::super::{Effect, Workspace};
use crate::language::messages::setup;
use crate::language::{Said, Theirs};
use crate::model::machines::{MachineId, MachineView, Reach};
use crate::model::setup::{
    Changes, Opened, Planned, Row, SetupEffect, SetupNotice, SetupScreen, StepAction, StepId, Tick, Told, UndoAdded,
    needs_setup,
};
use std::time::Instant;
use yori_client::setup::{Answer, Standing, Step, StepAnswer};

impl Workspace {
    /// What a machine's daemon said of its setup.
    pub fn on_setup(&mut self, notice: SetupNotice, now: Instant) {
        self.version += 1;
        match notice {
            SetupNotice::Told { machine, told } => {
                self.machine_settings.setup.told.insert(machine.clone(), told);
                self.follow_setup(&machine);
                self.tell_of_added_items(&machine);
                let awaited = self.is_awaited_for_setup(&machine);
                self.open_setup_by_itself(awaited, now);
            }
            SetupNotice::Planned { machine, result } => {
                let changes = self.shown_setup_mut().and_then(|screen| screen.changes.as_mut());
                let mut planned = changes.into_iter().flat_map(|changes| &mut changes.planned);
                if let Some(planned) = planned.find(|planned| planned.machine == machine) {
                    planned.parts = Some(result);
                }
            }
            SetupNotice::Refused { machine, why } => {
                if let Some(row) = self.setup_row(&machine) {
                    (row.sent, row.refused) = (false, Some(why));
                }
            }
        }
    }

    /// The open screen, in whichever window it is: there is one for the app.
    fn shown_setup(&self) -> Option<&SetupScreen> {
        self.windows().find_map(|(_, view)| view.setup.as_ref())
    }

    fn shown_setup_mut(&mut self) -> Option<&mut SetupScreen> {
        self.windows.values_mut().find_map(|view| view.setup.as_mut())
    }

    fn setup_row(&mut self, machine: &MachineId) -> Option<&mut Row> {
        self.shown_setup_mut()?.row_mut(machine)
    }

    /// The open screen as `machine` now stands: once its daemon has told of
    /// what was sent, its row says what it says. That holds too for an answer
    /// that seemed refused, the connection ending before the daemon's yes.
    fn follow_setup(&mut self, machine: &MachineId) {
        let Some(screen) = self.shown_setup() else { return };
        let steps: Vec<&Step> = screen.about(self.machine_settings.setup.steps(machine)).collect();
        let waits = steps.iter().any(|step| needs_setup(step));
        let agreed = |step: &&Step| matches!(step.standing, Standing::Working | Standing::SetUp { more: false });
        let took_it_up = !steps.is_empty() && steps.iter().all(agreed);
        let Some(row) = self.setup_row(machine) else { return };
        if !waits {
            row.sent = false;
        }
        if took_it_up {
            row.refused = None;
        }
    }

    /// Say which items a machine set up by itself since anyone was told.
    fn tell_of_added_items(&mut self, machine: &MachineId) {
        let Some(name) = self.machines.get(machine).map(|m| m.name.clone()) else { return };
        let mut answers = Vec::new();
        let mut added = Vec::new();
        let mut undo_step: Option<(String, u32, Vec<String>)> = None;
        for step in self.machine_settings.setup.steps(machine).iter().filter(|step| !step.untold.is_empty()) {
            let named = step.items.iter().filter(|item| step.untold.contains(&item.id));
            added.extend(named.map(|item| Said::from(Theirs::name(&item.name))));
            if undo_step.is_none() {
                undo_step = Some((step.id.clone(), step.revision, step.untold.clone()));
            }
            let answer = Answer::Told(step.untold.clone());
            answers.push(StepAnswer { step: step.id.clone(), revision: step.revision, answer });
        }
        if let Some(agents) = Said::list(added) {
            let notice: Said = setup::added(agents, Theirs::name(&name)).into();
            if let Some((step, revision, items)) = undo_step {
                self.machine_settings.setup.undo_added =
                    Some(UndoAdded { machine: machine.clone(), step, revision, items, notice: notice.clone() });
            }
            self.say(notice);
        }
        self.send_setup_answers(machine, answers);
    }

    pub(super) fn send_setup_answers(&mut self, machine: &MachineId, answers: Vec<StepAnswer>) {
        if !answers.is_empty() {
            self.effects.push(Effect::Setup(SetupEffect::Answer { machine: machine.clone(), answers }));
        }
    }

    /// Open the screen for steps it hasn't opened for before, unless that would
    /// take keys or clicks from what the person is doing: then their machines
    /// are only marked, and it opens at a later start. `awaited`: the machine
    /// that has just told is one they are waiting for.
    fn open_setup_by_itself(&mut self, awaited: bool, now: Instant) {
        let book = &self.machine_settings.setup;
        let first = book.shown.is_empty();
        if self.shown_setup().is_some() || self.setup_would_interrupt(first && awaited) {
            return;
        }
        let steps = self.steps_waiting(|step| !book.shown.contains(&StepId::of(step)));
        if steps.is_empty() {
            return;
        }
        self.machine_settings.setup.note_shown(steps.iter().cloned());
        self.layout_changed = true;
        self.show_setup(Opened::ByItself(now), first, steps, None);
    }

    /// Whether nobody has work in a terminal yet when `machine` first tells:
    /// this one on a first launch, or the first one of an app that had none.
    /// Another that comes back meanwhile is never waited for.
    fn is_awaited_for_setup(&mut self, machine: &MachineId) -> bool {
        let is_first_paired = self.machine_settings.setup.first_paired.take_if(|paired| paired == machine).is_some();
        is_first_paired || (self.quick_start_pending && machine == self.machines.local_id())
    }

    /// Whether the screen would open over what the person is doing; `welcome`
    /// when it is the first thing they are to see.
    fn setup_would_interrupt(&self, welcome: bool) -> bool {
        let win = self.win();
        if win.share.is_some() || win.jump.is_some() {
            return true;
        }
        !welcome && (self.connect_here() || self.machine_settings.setup.acted)
    }

    /// The steps a connected machine waits for an answer about, of those
    /// `wanted`.
    fn steps_waiting(&self, wanted: impl Fn(&Step) -> bool) -> Vec<StepId> {
        let mut steps = Vec::new();
        for m in self.machines_to_set_up().filter(|m| is_connected(m)) {
            for step in self.machine_settings.setup.steps(&m.id).iter().filter(|step| needs_setup(step) && wanted(step))
            {
                if !steps.contains(&StepId::of(step)) {
                    steps.push(StepId::of(step));
                }
            }
        }
        steps
    }

    /// Yours, this one first; not this device where it runs no daemon.
    fn machines_to_set_up(&self) -> impl Iterator<Item = &MachineView> {
        self.machines.visible_owned()
    }

    pub(super) fn show_setup(&mut self, opened: Opened, first: bool, steps: Vec<StepId>, only: Option<&MachineId>) {
        let mut screen = SetupScreen {
            opened,
            first,
            steps,
            rows: Vec::new(),
            from: 0,
            changes: None,
            begun: false,
            focused_row: None,
        };
        let shown = self.machines_to_set_up().filter(|m| only.is_none_or(|only| only == &m.id));
        screen.rows = shown.filter_map(|m| self.new_setup_row(m, &screen)).collect();
        for view in self.windows.values_mut() {
            view.setup = None;
        }
        let win = self.win_mut();
        win.setup = Some(screen);
        win.agent_picker = None;
        self.version += 1;
    }

    /// `m`'s row as the screen opens; none for one known to have nothing to do.
    fn new_setup_row(&self, m: &MachineView, screen: &SetupScreen) -> Option<Row> {
        let told = self.machine_settings.setup.told.get(&m.id);
        let to_do = match told {
            Some(Told::Steps(steps)) => {
                screen.about(steps).any(|step| step.standing != (Standing::SetUp { more: false }))
            }
            Some(Told::Older) | None => true,
        };
        let connected = is_connected(m);
        if connected && !to_do {
            return None;
        }
        let tick = if connected && matches!(told, Some(Told::Steps(_))) { Tick::On } else { Tick::Unasked };
        Some(Row { machine: m.id.clone(), tick, sent: false, refused: None })
    }

    /// Open the screen for every machine of yours, at the person's word.
    pub fn open_setup(&mut self) -> Result<(), Said> {
        self.open_setup_for(None)
    }

    /// Open the screen for `machine`, at the person's word.
    pub fn open_setup_of(&mut self, machine: &MachineId) {
        if let Err(why) = self.open_setup_for(Some(machine)) {
            self.say(why);
        }
    }

    fn open_setup_for(&mut self, only: Option<&MachineId>) -> Result<(), Said> {
        let mut steps: Vec<StepId> = Vec::new();
        for m in self.machines_to_set_up().filter(|m| only.is_none_or(|only| only == &m.id)) {
            let asks = self.machine_settings.setup.steps(&m.id).iter().filter(|step| step.asks);
            let to_do = asks.filter(|step| step.standing != (Standing::SetUp { more: false })).map(StepId::of);
            for step in to_do {
                if !steps.contains(&step) {
                    steps.push(step);
                }
            }
        }
        if steps.is_empty() {
            return Err(setup::nothing_to_set_up().into());
        }
        let first = self.machine_settings.setup.shown.is_empty();
        self.machine_settings.setup.note_shown(steps.iter().cloned());
        self.layout_changed = true;
        self.show_setup(Opened::ByPerson, first, steps, only);
        Ok(())
    }

    /// Whether `machine`'s row in the sidebar says it needs setup.
    pub fn is_marked_for_setup(&self, machine: &MachineId) -> bool {
        self.machines.get(machine).is_some_and(is_connected)
            && self.machine_settings.setup.steps(machine).iter().any(needs_setup)
    }

    /// Close the screen. Nothing it hasn't sent is answered.
    pub fn close_setup(&mut self) {
        self.win_mut().setup = None;
        self.version += 1;
    }

    /// Tick `machine`, or take it out, while nothing was sent.
    pub fn tick_setup(&mut self, machine: &MachineId) {
        if self.win().setup.as_ref().is_none_or(|screen| screen.begun) || !self.can_be_ticked(machine) {
            return;
        }
        if let Some(row) = self.setup_row(machine) {
            row.tick = if row.tick == Tick::On { Tick::TakenOut } else { Tick::On };
            row.refused = None;
        }
    }

    fn can_be_ticked(&self, machine: &MachineId) -> bool {
        self.machines.get(machine).is_some_and(is_connected)
            && matches!(self.machine_settings.setup.told.get(machine), Some(Told::Steps(_)))
    }

    /// "Set up": each ticked machine is asked to, and each taken out is told
    /// "Not now". One nobody chose keeps its mark. Nothing with none ticked.
    pub fn begin_setup(&mut self) {
        if !self.setup_rows().iter().any(|row| row.state == RowState::Choose { ticked: true }) {
            return;
        }
        let Some(mut screen) = self.win().setup.clone() else { return };
        for at in 0..screen.rows.len() {
            let Row { machine, tick, .. } = screen.rows[at].clone();
            if !self.can_be_ticked(&machine) {
                screen.rows[at].tick = Tick::Unasked;
                continue;
            }
            let answers = screen.answers(tick, self.machine_settings.setup.steps(&machine));
            screen.rows[at].sent = tick == Tick::On && !answers.is_empty();
            self.send_setup_answers(&machine, answers);
        }
        screen.begun = true;
        screen.changes = None;
        self.win_mut().setup = Some(screen);
        self.version += 1;
    }

    /// "Not now", for every machine that could be chosen when the screen
    /// opened. One that wasn't there keeps its mark.
    pub fn decline_setup(&mut self) {
        let Some(screen) = self.win_mut().setup.take() else { return };
        for row in screen.rows.iter().filter(|row| row.tick != Tick::Unasked) {
            let answers = screen.answers(Tick::TakenOut, self.machine_settings.setup.steps(&row.machine));
            self.send_setup_answers(&row.machine, answers);
        }
        self.version += 1;
    }

    /// "Retry", for what failed on `machine`, or was refused there. Steps that
    /// changed since they were shown are shown anew, and nothing is sent.
    pub fn retry_setup(&mut self, machine: &MachineId) {
        let Some(screen) = &self.win().setup else { return };
        let answers = screen.answers_again(self.machine_settings.setup.steps(machine));
        if answers.is_empty() {
            self.open_setup_of(machine);
            return;
        }
        if let Some(row) = self.setup_row(machine) {
            (row.sent, row.refused) = (true, None);
        }
        self.send_setup_answers(machine, answers);
    }

    /// Move the machines, or what would be written, by `rows` lines, to show
    /// at most from line `last`.
    pub fn scroll_setup(&mut self, rows: isize, last: usize) {
        let Some(screen) = &mut self.win_mut().setup else { return };
        let from = screen.changes.as_mut().map_or(&mut screen.from, |changes| &mut changes.from);
        *from = from.saturating_add_signed(rows).min(last);
    }

    /// "See changes", and back: those of each machine ticked.
    pub fn turn_setup_changes(&mut self) {
        let Some(screen) = &mut self.win_mut().setup else { return };
        if screen.changes.take().is_some() {
            return;
        }
        let ticked = self.setup_rows().into_iter().filter(|row| row.state == RowState::Choose { ticked: true });
        let machines: Vec<MachineId> = ticked.map(|row| row.machine).collect();
        let Some(mut screen) = self.win().setup.clone().filter(|_| !machines.is_empty()) else { return };
        for machine in &machines {
            let answers = screen.answers(Tick::On, self.machine_settings.setup.steps(machine));
            let steps = answers.into_iter().map(|answer| answer.step).collect();
            self.effects.push(Effect::Setup(SetupEffect::Plan { machine: machine.clone(), steps }));
        }
        let planned = machines.into_iter().map(|machine| Planned { machine, parts: None }).collect();
        screen.changes = Some(Changes { planned, from: 0 });
        self.win_mut().setup = Some(screen);
    }
}

pub(super) fn is_connected(m: &MachineView) -> bool {
    matches!(m.reach, Reach::Local | Reach::Online { .. } | Reach::NotAnswering)
}

#[cfg(test)]
mod action_tests;
#[cfg(test)]
mod tests;
