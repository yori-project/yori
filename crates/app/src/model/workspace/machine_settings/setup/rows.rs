//! What the setup screen says of each machine, and of what went wrong there.

use super::is_connected;
use crate::language::messages::setup;
use crate::language::{Said, Theirs};
use crate::model::machines::{MachineId, MachineView};
use crate::model::setup::{Row, SetupScreen, Tick, Told};
use crate::model::workspace::Workspace;
use std::path::Path;
use yori_client::setup::{Problem, Reason, Standing, Step};

/// How a machine's row stands on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowState {
    /// It can be ticked or not.
    Choose {
        /// Whether it is.
        ticked: bool,
    },
    /// It can't be chosen now, and why.
    Unavailable(Said),
    /// Its daemon is at it.
    Working,
    /// It is set up.
    Done,
    /// It was left out.
    Declined,
    /// Some of it failed, and why.
    Failed(Said),
}

/// A machine's row, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowShown {
    /// The machine.
    pub machine: MachineId,
    /// Its name.
    pub name: Said,
    /// What is there to set up, or how it goes.
    pub detail: Option<Said>,
    /// How it stands.
    pub state: RowState,
}

/// Which buttons the screen has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Nothing was answered yet.
    Choosing,
    /// A machine is still at it.
    Working,
    /// Every one is through.
    Finished,
}

impl Workspace {
    /// The screen's machines, as each stands now.
    pub fn setup_rows(&self) -> Vec<RowShown> {
        self.win().setup.as_ref().map_or_else(Vec::new, |screen| self.setup_rows_of(screen))
    }

    fn setup_rows_of(&self, screen: &SetupScreen) -> Vec<RowShown> {
        screen.rows.iter().filter_map(|row| self.setup_row_shown(screen, row)).collect()
    }

    fn setup_row_shown(&self, screen: &SetupScreen, row: &Row) -> Option<RowShown> {
        let m = self.machines.get(&row.machine)?;
        let name = m.label();
        if row.tick == Tick::Unasked && self.has_nothing_for(screen, m) {
            return None;
        }
        let state = self.setup_row_state(screen, row, m);
        let detail = self.setup_row_detail(screen, row, m, &state);
        Some(RowShown { machine: m.id.clone(), name, detail, state })
    }

    fn setup_row_detail(&self, screen: &SetupScreen, row: &Row, m: &MachineView, state: &RowState) -> Option<Said> {
        match state {
            RowState::Choose { .. } => {
                let items = screen.about(self.machine_settings.setup.steps(&m.id)).flat_map(|step| &step.items);
                Said::list(items.map(|item| Theirs::name(&item.name).into()))
            }
            RowState::Unavailable(why) | RowState::Failed(why) => Some(why.clone()),
            RowState::Working => Some(setup::working().into()),
            RowState::Done => Some(setup::is_set_up().into()),
            RowState::Declined if row.tick == Tick::Unasked && self.is_marked_for_setup(&m.id) => {
                Some(setup::needs_setup_on(Theirs::name(&m.name)).into())
            }
            RowState::Declined => Some(setup::declined().into()),
        }
    }

    /// Whether `m`, asked nothing, has told that `screen` isn't about it: it
    /// was away, or hadn't told, when the screen opened.
    fn has_nothing_for(&self, screen: &SetupScreen, m: &MachineView) -> bool {
        let told = self.machine_settings.setup.told.get(&m.id);
        is_connected(m) && matches!(told, Some(Told::Steps(steps)) if screen.about(steps).next().is_none())
    }

    fn setup_row_state(&self, screen: &SetupScreen, row: &Row, m: &MachineView) -> RowState {
        if let Some(why) = &row.refused {
            return RowState::Failed(why.clone());
        }
        if !is_connected(m) {
            return RowState::Unavailable(setup::offline().into());
        }
        let told = match self.machine_settings.setup.told.get(&m.id) {
            Some(Told::Steps(told)) => told,
            Some(Told::Older) => return RowState::Unavailable(setup::older().into()),
            None => return RowState::Unavailable(setup::checking().into()),
        };
        let working = row.sent || screen.about(told).any(|step| step.standing == Standing::Working);
        if !screen.begun && !working && !screen.answers(Tick::On, told).is_empty() {
            return RowState::Choose { ticked: row.tick == Tick::On };
        }
        if working { RowState::Working } else { self.settled(row, &screen.about(told).collect::<Vec<_>>()) }
    }

    /// How a machine ended up that nothing is asked of any more: `steps` are
    /// those the screen is about, as it told them, none when they changed.
    fn settled(&self, row: &Row, steps: &[&Step]) -> RowState {
        let is = |standing: Standing| steps.iter().any(|step| step.standing == standing);
        if !steps.is_empty() && steps.iter().all(|step| matches!(step.standing, Standing::SetUp { .. })) {
            RowState::Done
        } else if row.tick != Tick::On {
            RowState::Declined
        } else if is(Standing::Failed) {
            RowState::Failed(self.failure_said(&row.machine, steps))
        } else if is(Standing::NotNow) {
            RowState::Declined
        } else {
            RowState::Failed(setup::step_changed().into())
        }
    }

    fn failure_said(&self, machine: &MachineId, steps: &[&Step]) -> Said {
        match first_failure(steps) {
            Some(problem) => reason_said(&problem.reason, Theirs::path(self.file_from_home(machine, &problem.file))),
            None => setup::unknown_problem(Theirs::path("setup.state")).into(),
        }
    }

    /// `file` on `machine` as people write one in their home.
    pub fn file_from_home(&self, machine: &MachineId, file: &str) -> String {
        let inside = self.home_of(machine).and_then(|home| Path::new(file).strip_prefix(home).ok());
        inside.map_or_else(|| file.to_string(), |inside| format!("~/{}", inside.display()))
    }

    /// Whether a row of the screen, in any window, shows a machine at work.
    pub fn setup_spins(&self) -> bool {
        let rows = self.shown_setup().map_or_else(Vec::new, |screen| self.setup_rows_of(screen));
        rows.iter().any(|row| row.state == RowState::Working)
    }

    /// Which buttons the screen has now.
    pub fn setup_phase(&self) -> Phase {
        if self.win().setup.is_none() {
            return Phase::Choosing;
        }
        let states: Vec<RowState> = self.setup_rows().into_iter().map(|row| row.state).collect();
        if states.iter().any(|state| matches!(state, RowState::Choose { .. })) {
            Phase::Choosing
        } else if states.contains(&RowState::Working) {
            Phase::Working
        } else {
            Phase::Finished
        }
    }
}

/// The first problem that trying again may mend.
fn first_failure<'a>(steps: &[&'a Step]) -> Option<&'a Problem> {
    let mut problems = steps.iter().flat_map(|step| &step.items).flat_map(|item| &item.problems);
    problems.find(|problem| {
        matches!(problem.reason, Reason::ChangedMeanwhile | Reason::Unreadable | Reason::NotWritable | Reason::Unknown)
    })
}

/// Why `file` wasn't changed, in words.
pub fn reason_said(reason: &Reason, file: Theirs) -> Said {
    match reason {
        Reason::ChangedMeanwhile => setup::changed_meanwhile(file),
        Reason::Unreadable => setup::unreadable(file),
        Reason::NotWritable => setup::not_writable(file),
        Reason::HasComments => setup::has_comments(file),
        Reason::Foreign => setup::foreign(file),
        Reason::NeedsProgram(program) => setup::needs_program(file, Theirs::name(program)),
        Reason::AddToPath(line) => setup::add_to_path(Theirs::code(line)),
        Reason::Unknown => setup::unknown_problem(file),
    }
    .into()
}

/// What `step` is called, and what it gives a person: in their language for a
/// step this release knows, else as its daemon says it.
pub fn step_said(step: &Step) -> (Said, Said) {
    match (step.id.as_str(), step.revision) {
        ("agents", 1) => (setup::agents_title().into(), setup::agents_help().into()),
        ("command", 1) => (setup::command_title().into(), setup::command_help().into()),
        _ => (Said::AsSent(step.title.clone()), Said::AsSent(step.line.clone())),
    }
}
