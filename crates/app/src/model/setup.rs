//! Setting up machines: what each one's daemon says its setup steps need, and
//! the screen a person answers on. The daemon decides what a step needs and
//! does the work; this only shows it and sends the answers.

use super::machines::MachineId;
use super::share::ANSWER_AFTER;
use crate::language::Said;
use crate::language::messages::setup;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;
use yori_client::setup::{Answer, PlannedPart, Standing, Step, StepAnswer};

/// The most steps kept as already shown: more than any release has.
const MAX_SHOWN: usize = 64;

/// A step at a revision: what a person agrees to. Machines on different
/// releases may have one step at two revisions, with different words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct StepId {
    /// The step's own id, as the daemon names it.
    pub step: String,
    /// Its revision.
    pub revision: u32,
}

impl StepId {
    /// Which step `step` is.
    pub fn of(step: &Step) -> StepId {
        StepId { step: step.id.clone(), revision: step.revision }
    }
}

/// What a machine's daemon told of its setup.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// How its steps stand.
    Steps(Arc<[Step]>),
    /// It is of a release that can't be set up from here.
    Older,
}

/// Items added by themselves on a machine that can be undone from the notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoAdded {
    /// The machine.
    pub machine: MachineId,
    /// The step that added them.
    pub step: String,
    /// The step's revision when added.
    pub revision: u32,
    /// The item ids to undo.
    pub items: Vec<String>,
    /// The exact footer notice text this undo applies to.
    pub notice: Said,
}

/// What is known of every machine's setup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetupBook {
    /// What each machine told last, connected or not.
    pub told: BTreeMap<MachineId, Told>,
    /// The steps the screen has opened by itself for, oldest first (kept in
    /// `layout.json`).
    pub shown: Vec<StepId>,
    /// The person has typed or clicked since the app started, so nothing
    /// opens over what they do.
    pub acted: bool,
    /// The first machine of an app that had none, from when it is paired until
    /// it tells: the person is waiting for it.
    pub first_paired: Option<MachineId>,
    /// The last auto-added agent notice, while Undo can take those items out.
    pub undo_added: Option<UndoAdded>,
}

impl SetupBook {
    /// The steps `machine` told, none for an older one or before it told.
    pub fn steps(&self, machine: &MachineId) -> &[Step] {
        match self.told.get(machine) {
            Some(Told::Steps(steps)) => steps,
            Some(Told::Older) | None => &[],
        }
    }

    /// Keep that the screen opened by itself for `steps`.
    pub fn note_shown(&mut self, steps: impl IntoIterator<Item = StepId>) {
        for step in steps {
            if !self.shown.contains(&step) {
                self.shown.push(step);
            }
        }
        let over = self.shown.len().saturating_sub(MAX_SHOWN);
        self.shown.drain(..over);
    }
}

/// Whether `step` waits for an owner's answer.
pub fn needs_setup(step: &Step) -> bool {
    step.asks && step.standing == Standing::NeedsSetup
}

/// An action on one setup step from Settings → Machines or Settings → General.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAction {
    /// Apply the step.
    SetUp,
    /// Retry failed parts.
    Retry,
    /// Remove Yori's entries for the step.
    Remove,
    /// Open "See changes" for the step.
    SeeChanges,
}

/// Something clickable on the setup screen, or the mark that opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// Outside the card, or its ✕: closes it, answering nothing.
    Outside,
    /// The card itself.
    Card,
    /// A machine's row: ticks or unticks it.
    Tick(MachineId),
    /// "Set up".
    SetUp,
    /// "Not now".
    NotNow,
    /// "See changes", or back to the machines.
    Changes,
    /// "Retry", on a machine where some of it failed.
    Retry(MachineId),
    /// Why a machine failed: only says it whole, where it is cut.
    Problem(MachineId),
    /// "Done", or "Continue in background".
    Finish,
    /// "Set up" on a machine's row in the sidebar.
    Mark(MachineId),
    /// A Settings → Machines or Settings → General step button.
    StepAction {
        /// The machine.
        machine: MachineId,
        /// The step id (`"agents"`, `"command"`, …).
        step: String,
        /// Which button was pressed.
        action: StepAction,
    },
    /// "Undo" on the notice of an agent added by itself.
    UndoAdded,
}

/// Who opened the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// It opened by itself, then: only a click answers, and not at once.
    ByItself(Instant),
    /// The person did.
    ByPerson,
}

/// Whether a machine is to be set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// It is.
    On,
    /// The person took it out: it is told "Not now".
    TakenOut,
    /// Nobody chose: it wasn't there to be chosen when the screen opened, so
    /// it is told nothing.
    Unasked,
}

/// A machine on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The machine.
    pub machine: MachineId,
    /// Whether it is to be set up.
    pub tick: Tick,
    /// "Set up" was sent, and its daemon hasn't told of it yet.
    pub sent: bool,
    /// Why its daemon refused what was sent.
    pub refused: Option<Said>,
}

/// What would be written, while it is looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    /// Each machine that would be set up.
    pub planned: Vec<Planned>,
    /// The first line shown.
    pub from: usize,
}

/// What would be written on one machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The machine asked.
    pub machine: MachineId,
    /// Its answer, once there.
    pub parts: Option<Result<Vec<PlannedPart>, Said>>,
}

/// A line of what would be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeLine {
    /// The machine the lines after it are of.
    Machine(MachineId),
    /// Why there is nothing to show for it.
    Says(Said),
    /// A file.
    File(MachineId, String),
    /// What is added to it.
    Adds(String),
    /// More of the line above, too long for one.
    Continues(String),
}

impl Changes {
    /// Everything that would be written, machine by machine, in lines of at
    /// most `columns` characters.
    pub fn lines(&self, columns: usize) -> Vec<ChangeLine> {
        self.planned.iter().flat_map(|planned| planned.lines(columns.max(1))).collect()
    }
}

impl Planned {
    fn lines(&self, columns: usize) -> Vec<ChangeLine> {
        let mut lines = vec![ChangeLine::Machine(self.machine.clone())];
        let parts = match &self.parts {
            None => return [lines, vec![ChangeLine::Says(setup::looking().into())]].concat(),
            Some(Err(why)) => return [lines, vec![ChangeLine::Says(why.clone())]].concat(),
            Some(Ok(parts)) => parts,
        };
        let mut last = None;
        for part in parts {
            if last != Some(&part.file) {
                lines.push(ChangeLine::File(self.machine.clone(), part.file.clone()));
                last = Some(&part.file);
            }
            for line in part.adds.lines() {
                let mut pieces = wrapped(line, columns).into_iter();
                lines.extend(pieces.next().map(ChangeLine::Adds));
                lines.extend(pieces.map(ChangeLine::Continues));
            }
        }
        lines
    }
}

/// `line` in pieces of at most `columns` characters, broken after a space
/// where there is one. Together they are all of it.
fn wrapped(line: &str, columns: usize) -> Vec<String> {
    let mut rest: Vec<char> = line.chars().collect();
    let mut pieces = Vec::new();
    while rest.len() > columns {
        let indent = rest.iter().take_while(|c| **c == ' ').count();
        let space = rest[..columns].iter().rposition(|c| *c == ' ').filter(|at| *at >= indent);
        let after = rest.split_off(space.map_or(columns, |at| at + 1));
        pieces.push(rest.into_iter().collect());
        rest = after;
    }
    pieces.push(rest.into_iter().collect());
    pieces
}

/// The setup screen, while open in a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupScreen {
    /// Who opened it.
    pub opened: Opened,
    /// Whether nothing was ever set up from this app before.
    pub first: bool,
    /// What it is about, in the order the machines tell it.
    pub steps: Vec<StepId>,
    /// The machines, this one first.
    pub rows: Vec<Row>,
    /// The first of them shown, where there is no room for all.
    pub from: usize,
    /// "See changes", while it shows them.
    pub changes: Option<Changes>,
    /// "Set up" was pressed.
    pub begun: bool,
    /// Keyboard-focused machine row index when opened by the person.
    pub focused_row: Option<usize>,
}

impl SetupScreen {
    /// Whether a click may answer at `now`: one meant for what was under a
    /// screen that has just opened by itself mustn't.
    pub fn answerable(&self, now: Instant) -> bool {
        match self.opened {
            Opened::ByItself(at) => now >= at + ANSWER_AFTER,
            Opened::ByPerson => true,
        }
    }

    /// `machine`'s row.
    pub fn row_mut(&mut self, machine: &MachineId) -> Option<&mut Row> {
        self.rows.iter_mut().find(|row| &row.machine == machine)
    }

    /// The steps of `told` this screen is about.
    pub fn about<'a>(&'a self, told: &'a [Step]) -> impl Iterator<Item = &'a Step> + 'a {
        told.iter().filter(|step| self.steps.contains(&StepId::of(step)))
    }

    /// What `tick` answers for a machine that told `told`, a step at a time.
    pub fn answers(&self, tick: Tick, told: &[Step]) -> Vec<StepAnswer> {
        let answer = |step: &Step| {
            let answer = match tick {
                Tick::On if step.standing != (Standing::SetUp { more: false }) => Answer::SetUp,
                Tick::TakenOut if needs_setup(step) => Answer::NotNow,
                Tick::On | Tick::TakenOut | Tick::Unasked => return None,
            };
            Some(StepAnswer { step: step.id.clone(), revision: step.revision, answer })
        };
        self.about(told).filter_map(answer).collect()
    }

    /// What is sent to try again on a machine that told `told`.
    pub fn answers_again(&self, told: &[Step]) -> Vec<StepAnswer> {
        let mut answers = self.answers(Tick::On, told);
        let failed = |id: &str| told.iter().any(|step| step.id == id && step.standing == Standing::Failed);
        for answer in answers.iter_mut().filter(|answer| failed(&answer.step)) {
            answer.answer = Answer::Retry;
        }
        answers
    }
}

/// What the app asks of a machine's daemon about its setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupEffect {
    /// Keep the owner's answers.
    Answer {
        /// The machine.
        machine: MachineId,
        /// One for each step answered.
        answers: Vec<StepAnswer>,
    },
    /// What setting up these steps would write.
    Plan {
        /// The machine.
        machine: MachineId,
        /// The steps, by id.
        steps: Vec<String>,
    },
    /// Ask the daemon to look again for newly installed agents.
    LookAgain {
        /// The machine.
        machine: MachineId,
    },
}

impl SetupEffect {
    /// The machine it is asked of.
    pub fn machine(&self) -> &MachineId {
        match self {
            SetupEffect::Answer { machine, .. }
            | SetupEffect::Plan { machine, .. }
            | SetupEffect::LookAgain { machine } => machine,
        }
    }

    /// What it comes to when it can't be asked, saying `why`.
    pub fn unanswered(self, why: Said) -> SetupNotice {
        match self {
            SetupEffect::Answer { machine, .. } => SetupNotice::Refused { machine, why },
            SetupEffect::Plan { machine, .. } => SetupNotice::Planned { machine, result: Err(why) },
            SetupEffect::LookAgain { machine } => SetupNotice::Refused { machine, why },
        }
    }
}

/// What a machine's daemon said about its setup.
#[derive(Debug, Clone, PartialEq)]
pub enum SetupNotice {
    /// How it stands: at first, and at each change.
    Told {
        /// The machine.
        machine: MachineId,
        /// What it told.
        told: Told,
    },
    /// What setting it up would write.
    Planned {
        /// The machine.
        machine: MachineId,
        /// The parts, or why it can't say.
        result: Result<Vec<PlannedPart>, Said>,
    },
    /// It kept none of the answers sent.
    Refused {
        /// The machine.
        machine: MachineId,
        /// Why.
        why: Said,
    },
}
