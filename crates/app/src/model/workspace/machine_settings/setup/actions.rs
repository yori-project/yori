//! Setup actions for Settings rows, footer Undo, daemon re-scan, and keyboard focus.

use super::{SetupEffect, StepAction, Told};
use crate::model::machines::MachineId;
use crate::model::setup::{Opened, StepId};
use crate::model::workspace::{Effect, Workspace};
use yori_client::setup::{Answer, StepAnswer};

impl Workspace {
    /// Take out the items named in the auto-added setup notice.
    pub fn undo_added_setup(&mut self) {
        let Some(undo) = self.machine_settings.setup.undo_added.take() else { return };
        let answer = StepAnswer { step: undo.step, revision: undo.revision, answer: Answer::Undo(undo.items) };
        self.send_setup_answers(&undo.machine, vec![answer]);
        if self.win().message.as_ref() == Some(&undo.notice) {
            self.win_mut().message = None;
        }
        self.version += 1;
    }

    /// Whether the footer currently shows the auto-added setup notice with Undo.
    pub fn shows_setup_undo(&self) -> bool {
        let Some(undo) = &self.machine_settings.setup.undo_added else { return false };
        self.footer().as_ref() == Some(&undo.notice)
    }

    /// Ask a machine's daemon to look again when the app detected a catalog
    /// agent not listed in the daemon's `agents` setup step.
    pub(crate) fn maybe_recheck_setup_after_look(&mut self, machine: &MachineId) {
        let Some(installed) = self.installs.of(machine) else { return };
        let Some(Told::Steps(steps)) = self.machine_settings.setup.told.get(machine) else { return };
        let listed: Vec<&str> = steps
            .iter()
            .filter(|step| step.id == "agents")
            .flat_map(|step| step.items.iter().map(|item| item.id.as_str()))
            .collect();
        let has_unlisted =
            self.catalog.agents().any(|agent| installed.has(agent) && !listed.contains(&agent.id.as_str()));
        if has_unlisted {
            self.effects.push(Effect::Setup(SetupEffect::LookAgain { machine: machine.clone() }));
        }
    }

    /// Run a Settings → Machines or Settings → General button for one step.
    pub fn setup_step_action(&mut self, machine: &MachineId, step_id: &str, action: StepAction) {
        let Some(step) = self.machine_settings.setup.steps(machine).iter().find(|s| s.id == step_id).cloned() else {
            return;
        };
        if action == StepAction::SeeChanges {
            let steps = vec![StepId::of(&step)];
            let first = self.machine_settings.setup.shown.is_empty();
            self.show_setup(Opened::ByPerson, first, steps, Some(machine));
            self.turn_setup_changes();
            return;
        }
        let answer = match action {
            StepAction::SetUp => Answer::SetUp,
            StepAction::Retry => Answer::Retry,
            StepAction::Remove => Answer::Remove,
            StepAction::SeeChanges => unreachable!(),
        };
        self.send_setup_answers(machine, vec![StepAnswer { step: step.id, revision: step.revision, answer }]);
    }

    /// Move keyboard focus across rows on a person-opened setup screen.
    pub fn move_setup_focus(&mut self, delta: isize) {
        let count = self.setup_rows().len();
        if count == 0 {
            return;
        }
        let Some(screen) = self.win_mut().setup.as_mut() else { return };
        if screen.opened != Opened::ByPerson || screen.begun || screen.changes.is_some() {
            return;
        }
        let next = match screen.focused_row {
            Some(i) => (i as isize + delta).rem_euclid(count as isize) as usize,
            None if delta >= 0 => 0,
            None => count - 1,
        };
        screen.focused_row = Some(next);
        self.version += 1;
    }

    /// Toggle the keyboard-focused row on a person-opened setup screen.
    pub fn toggle_focused_setup(&mut self) {
        let focused =
            self.win().setup.as_ref().and_then(|s| (s.opened == Opened::ByPerson).then_some(s.focused_row)?);
        let Some(row) = focused.and_then(|idx| self.setup_rows().into_iter().nth(idx)) else { return };
        self.tick_setup(&row.machine);
    }
}
