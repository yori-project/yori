//! A machine's setup steps in Settings → Machines: each `asks` step's standing
//! ("Set up", "Set up, more available", "Needs setup", "Setting up…", "Not now",
//! or why it failed) and its Set up / Retry / Remove / See changes buttons.

use super::{BUTTON, Ink, LABEL, LINE, ROW, WIDE, button, text};
use crate::language::messages::setup;
use crate::language::{Said, Shown, Theirs};
use crate::model::machines::MachineView;
use crate::model::setup::{Hit, StepAction};
use crate::model::workspace::Workspace;
use crate::model::workspace::machine_settings::setup::step_said;
use crate::ui::scene::{Look, Target};
use crate::ui::text::Face;
use yori_client::setup::{Reason, Standing, Step};

/// Measured setup rows for one machine card.
pub(super) struct SetupPlan {
    rows: Vec<StepRow>,
    pub(super) height: f32,
}

struct StepRow {
    title: Shown,
    standing: Shown,
    is_error: bool,
    detail: Option<Shown>,
    buttons: Vec<(Shown, Target, Shown)>,
}

pub(super) fn setup_plan(w: &Workspace, look: &Look, m: &MachineView, width: f32) -> SetupPlan {
    let narrow = width < WIDE;
    let steps: Vec<&Step> = w.machine_settings.setup.steps(&m.id).iter().filter(|step| step.asks).collect();
    if steps.is_empty() {
        return SetupPlan { rows: Vec::new(), height: 0.0 };
    }
    let rows: Vec<StepRow> = steps.into_iter().map(|step| build_row(w, look, m, step)).collect();
    let mut height = 0.0;
    for row in &rows {
        height += if narrow { LINE + LINE } else { ROW };
        if row.detail.is_some() {
            height += LINE;
        }
        if !row.buttons.is_empty() {
            height += 4.0 + BUTTON;
        }
        height += 6.0;
    }
    SetupPlan { rows, height }
}

fn build_row(w: &Workspace, look: &Look, m: &MachineView, step: &Step) -> StepRow {
    let (title, _) = step_said(step);
    let detail = first_problem_text(w, look, m, step);
    let (standing, is_error) = match step.standing {
        Standing::NeedsSetup => (look.show(setup::needs_setup_on(Theirs::name(&m.name))), false),
        Standing::Working => (look.show(setup::working()), false),
        Standing::Failed if detail.is_some() => (look.show(setup::retry()), true),
        Standing::Failed => (look.show(setup::unknown_problem(Theirs::path("setup.state"))), true),
        Standing::SetUp { more: true } => (look.show(setup::set_up_more()), false),
        Standing::SetUp { more: false } => (look.show(setup::is_set_up()), false),
        Standing::NotNow | Standing::Unknown => (look.show(setup::declined()), false),
    };
    let buttons = step_buttons(look, m, step);
    StepRow { title: look.show(title), standing, is_error, detail, buttons }
}

fn first_problem_text(w: &Workspace, look: &Look, m: &MachineView, step: &Step) -> Option<Shown> {
    let problem = step.items.iter().flat_map(|item| &item.problems).next()?;
    let file = Theirs::path(w.file_from_home(&m.id, &problem.file));
    let said: Said = match &problem.reason {
        Reason::ChangedMeanwhile => setup::changed_meanwhile(file).into(),
        Reason::Unreadable => setup::unreadable(file).into(),
        Reason::NotWritable => setup::not_writable(file).into(),
        Reason::HasComments => setup::has_comments(file).into(),
        Reason::Foreign => setup::foreign(file).into(),
        Reason::NeedsProgram(p) => setup::needs_program(file, Theirs::name(p)).into(),
        Reason::AddToPath(line) => setup::add_to_path(Theirs::code(line)).into(),
        Reason::Unknown => setup::unknown_problem(file).into(),
    };
    Some(look.show(said))
}

fn step_buttons(look: &Look, m: &MachineView, step: &Step) -> Vec<(Shown, Target, Shown)> {
    if step.standing == Standing::Working {
        return Vec::new();
    }
    let make = |label: Shown, action: StepAction, tip: Shown| {
        let hit = Hit::StepAction { machine: m.id.clone(), step: step.id.clone(), action };
        (label, Target::Setup(hit), tip)
    };
    let machine_name = Theirs::name(&m.name);
    let mut buttons = Vec::new();
    match step.standing {
        Standing::SetUp { more: false } => {
            buttons.push(make(
                look.show(setup::remove()),
                StepAction::Remove,
                look.show(setup::remove_on(machine_name)),
            ));
        }
        Standing::SetUp { more: true } => {
            buttons.push(make(
                look.show(setup::remove()),
                StepAction::Remove,
                look.show(setup::remove_on(machine_name.clone())),
            ));
            buttons.push(make(look.show(setup::set_up()), StepAction::SetUp, look.show(setup::choose(machine_name))));
        }
        Standing::Failed => {
            buttons.push(make(
                look.show(setup::remove()),
                StepAction::Remove,
                look.show(setup::remove_on(machine_name.clone())),
            ));
            buttons.push(make(look.show(setup::retry()), StepAction::Retry, look.show(setup::retry_on(machine_name))));
        }
        Standing::NeedsSetup | Standing::NotNow | Standing::Unknown => {
            buttons.push(make(look.show(setup::set_up()), StepAction::SetUp, look.show(setup::choose(machine_name))));
        }
        Standing::Working => {}
    }
    if !matches!(step.standing, Standing::SetUp { more: false }) {
        buttons.push(make(look.show(setup::see_changes()), StepAction::SeeChanges, look.show(setup::see_changes())));
    }
    buttons
}

/// Horizontal bounds and starting vertical position for drawing setup rows.
pub(super) struct SetupArea {
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) y: f32,
}

/// Draw `plan` inside `area`: its new `y`.
pub(super) fn draw_setup(ink: Ink, plan: &SetupPlan, area: SetupArea) -> f32 {
    if plan.rows.is_empty() {
        return area.y;
    }
    let Ink { s, look, fonts, .. } = ink;
    let mut y = area.y;
    for row in &plan.rows {
        y = draw_setup_row(s, look, fonts, row, SetupArea { left: area.left, right: area.right, y });
    }
    y
}

fn draw_setup_row(
    s: &mut crate::ui::scene::Scene,
    look: &Look,
    fonts: &mut crate::ui::text::Fonts,
    row: &StepRow,
    area: SetupArea,
) -> f32 {
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    let narrow = area.right - area.left < WIDE;
    let value_x = if narrow { area.left } else { area.left + LABEL };
    let mut y = area.y;
    let h = if narrow { LINE } else { ROW };

    text(s, fonts, Face::Ui, small, area.left, y, h, ui.label, look.show(setup::setup_label()));
    if narrow {
        y += LINE;
    }
    let combined = format!("{} — {}", row.title.text(), row.standing.text());
    let fitted = fonts.fit(Face::Ui, small, &combined, (area.right - value_x).max(0.0));
    let colour = if row.is_error { ui.needs_you_text } else { ui.text };
    text(s, fonts, Face::Ui, small, value_x, y, h, colour, look.show(Said::AsSent(fitted)));
    y += h;
    if let Some(detail) = &row.detail {
        let fitted = fonts.fit_shown(Face::Ui, small, detail.clone(), (area.right - value_x).max(0.0));
        text(s, fonts, Face::Ui, small, value_x, y, LINE, ui.label, fitted);
        y += LINE;
    }
    y = draw_setup_buttons(s, look, fonts, row, SetupArea { left: area.left, right: area.right, y });
    y + 6.0
}

fn draw_setup_buttons(
    s: &mut crate::ui::scene::Scene,
    look: &Look,
    fonts: &mut crate::ui::text::Fonts,
    row: &StepRow,
    area: SetupArea,
) -> f32 {
    if row.buttons.is_empty() {
        return area.y;
    }
    let (mut end, y) = (area.right, area.y + 4.0);
    for (label, target, tip) in &row.buttons {
        let b = button(s, look, fonts, end, y, label.clone(), target.clone(), tip.clone(), false);
        end = b.x - 8.0;
    }
    y + BUTTON
}
