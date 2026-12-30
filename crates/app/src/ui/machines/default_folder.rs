//! A machine's default starting folder in Settings → Machines: editable on
//! this machine and every owned machine, with a "Reset to default" button
//! whenever a custom folder is configured.

use super::plan::{Line, said_line, wrapped};
use super::{BUTTON, FIELD, Ink, LABEL, LINE, ROW, WIDE, button, field, text};
use crate::language::messages::machines;
use crate::language::{Shown, Theirs};
use crate::model::files::display_folder;
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::workspace::{CardField, CardState, Typing, Workspace};
use crate::ui::scene::{Look, Target};
use crate::ui::text::{Face, Fonts};

/// Minimum room reserved for the folder field before placing "Reset to
/// default" on the row below.
const MIN_FOLDER_FIELD: f32 = 160.0;
/// Widest the default folder field stretches on wide cards.
const MAX_FOLDER_FIELD: f32 = 340.0;

/// A card's default folder row, measured before it is drawn.
pub(super) struct DefaultFolderPlan {
    typing: bool,
    shown: String,
    placeholder: Shown,
    offers_choose: bool,
    choose_w: f32,
    offers_reset: bool,
    actions_beside: bool,
    reset_w: f32,
    lines: Vec<Line>,
    pub(super) height: f32,
}

pub(super) fn default_folder_plan(
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    m: &MachineView,
    width: f32,
) -> Option<DefaultFolderPlan> {
    if w.can_edit_default_folder(m).is_err() {
        return None;
    }
    let small = look.ui_size * 12.0 / 13.0;
    let narrow = width < WIDE;
    let value_w = if narrow { width } else { width - LABEL };
    let card = w.machine_settings.cards.get(&m.id).cloned().unwrap_or_default();
    let typing =
        w.machine_settings.typing.as_ref().filter(|t| t.machine == m.id && t.field == CardField::DefaultFolder);
    let offers_choose = m.kind == crate::model::machines::Kind::Local;
    let offers_reset = w.default_folder_is_custom(&m.id);
    let (choose_w, reset_w, actions_beside) =
        measure_actions(look, fonts, ActionMeasure { small, value_w, choose: offers_choose, reset: offers_reset });
    let configured = w.default_folder(&m.id);
    let shown = match typing {
        Some(t) => t.text.clone(),
        None if configured.is_empty() => String::new(),
        None => display_folder(configured),
    };
    let placeholder = look.show(Theirs::path("~"));
    let lines = wrapped(fonts, small, under_folder(look, &card, typing), value_w);
    let height = measured_height(narrow, offers_choose || offers_reset, actions_beside, lines.len());
    Some(DefaultFolderPlan {
        typing: typing.is_some(),
        shown,
        placeholder,
        offers_choose,
        choose_w,
        offers_reset,
        actions_beside,
        reset_w,
        lines,
        height,
    })
}

struct ActionMeasure {
    small: f32,
    value_w: f32,
    choose: bool,
    reset: bool,
}

fn measure_actions(look: &Look, fonts: &mut Fonts, m: ActionMeasure) -> (f32, f32, bool) {
    let choose_w = if m.choose {
        fonts.measure(Face::UiMedium, m.small, look.show(machines::choose_folder()).text()) + 20.0
    } else {
        0.0
    };
    let reset_w =
        if m.reset { fonts.measure(Face::UiMedium, m.small, look.show(machines::reset()).text()) + 20.0 } else { 0.0 };
    let gap = if m.choose && m.reset { 8.0 } else { 0.0 } + if m.choose || m.reset { 10.0 } else { 0.0 };
    let beside = (m.choose || m.reset) && (m.value_w - choose_w - reset_w - gap) >= MIN_FOLDER_FIELD;
    (choose_w, reset_w, beside)
}

fn under_folder(look: &Look, card: &CardState, typing: Option<&Typing>) -> Vec<Line> {
    let ui = &look.theme.ui;
    if typing.is_some() {
        let mut lines = vec![(look.show(machines::default_folder_hint()), ui.label, false)];
        lines.extend(said_line(&card.default_folder, look));
        return lines;
    }
    said_line(&card.default_folder, look).into_iter().collect()
}

fn measured_height(narrow: bool, offers_reset: bool, reset_beside: bool, lines: usize) -> f32 {
    let mut height = if narrow { LINE } else { 0.0 };
    height += FIELD + 4.0;
    if offers_reset && !reset_beside {
        height += 6.0 + BUTTON;
    }
    height += lines as f32 * LINE + 6.0;
    height
}

/// Horizontal bounds and starting vertical position for a machine card row.
pub(super) struct RowBand {
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

/// Draw `plan` for `m` across `band`: returns the new `y`.
pub(super) fn draw_default_folder(
    mut ink: Ink,
    plan: Option<&DefaultFolderPlan>,
    m: &MachineView,
    band: RowBand,
) -> f32 {
    let Some(plan) = plan else { return band.y };
    let ui = &ink.look.theme.ui;
    let small = ink.look.ui_size * 12.0 / 13.0;
    let narrow = band.right - band.left < WIDE;
    let value_x = if narrow { band.left } else { band.left + LABEL };
    let mut y = band.y;
    text(
        ink.s,
        ink.fonts,
        Face::Ui,
        small,
        band.left,
        y,
        if narrow { LINE } else { ROW },
        ui.label,
        ink.look.show(machines::default_folder()),
    );
    if narrow {
        y += LINE;
    }
    y = draw_value_row(&mut ink, plan, m, RowBand { left: value_x, right: band.right, y });
    for (line, colour, dot) in &plan.lines {
        let mut lx = value_x;
        if *dot {
            ink.s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
            lx += 12.0;
        }
        let fitted = ink.fonts.fit_shown(Face::Ui, small, line.clone(), (band.right - lx).max(0.0));
        text(ink.s, ink.fonts, Face::Ui, small, lx, y, LINE, *colour, fitted);
        y += LINE;
    }
    y + 6.0
}

fn draw_value_row(ink: &mut Ink, plan: &DefaultFolderPlan, m: &MachineView, band: RowBand) -> f32 {
    let actions_gap = if plan.actions_beside {
        plan.choose_w + plan.reset_w + if plan.offers_choose && plan.offers_reset { 8.0 } else { 0.0 } + 10.0
    } else {
        0.0
    };
    let field_w = (band.right - band.left - actions_gap).clamp(0.0, MAX_FOLDER_FIELD);
    let mut y = band.y;
    let rect = Rect::new(band.left, y + 2.0, field_w, FIELD);
    let target = if plan.offers_choose {
        Target::CardFolderPick(m.id.clone())
    } else {
        Target::CardField(m.id.clone(), CardField::DefaultFolder)
    };
    let name = ink.look.show(machines::default_folder_for(Theirs::name(&m.name)));
    field(
        ink.s,
        ink.look,
        ink.fonts,
        rect,
        Face::Mono,
        &plan.shown,
        plan.placeholder.clone(),
        plan.typing,
        target,
        name,
    );
    if plan.actions_beside {
        draw_folder_actions(ink, plan, m, rect.right() + 10.0, rect.y + 2.0);
    }
    y += FIELD + 4.0;
    if (plan.offers_choose || plan.offers_reset) && !plan.actions_beside {
        y += 6.0;
        draw_folder_actions(ink, plan, m, band.left, y);
        y += BUTTON;
    }
    y
}

fn draw_folder_actions(ink: &mut Ink, plan: &DefaultFolderPlan, m: &MachineView, mut x: f32, y: f32) {
    if plan.offers_choose {
        let target = Target::CardFolderPick(m.id.clone());
        let name = ink.look.show(machines::choose_default_folder());
        let label = ink.look.show(machines::choose_folder());
        let r = button(ink.s, ink.look, ink.fonts, x + plan.choose_w, y, label, target, name, false);
        x = r.right() + 8.0;
    }
    if plan.offers_reset {
        draw_reset_button(ink, m, x + plan.reset_w, y);
    }
}

fn draw_reset_button(ink: &mut Ink, m: &MachineView, right: f32, y: f32) {
    let target = Target::CardFolderReset(m.id.clone());
    let name = ink.look.show(machines::reset_default_folder(Theirs::name(&m.name)));
    let label = ink.look.show(machines::reset());
    button(ink.s, ink.look, ink.fonts, right, y, label, target, name, false);
}
