//! A machine's home relay address in the Machines section: editable on this
//! machine and every owned online machine, with a "Reset to default" button
//! whenever a custom relay or `"off"` is configured.

use super::plan::{Line, said_line, wrapped};
use super::{BUTTON, FIELD, Ink, LABEL, LINE, ROW, WIDE, button, field, text};
use crate::language::messages::{machines, settings};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::MachineView;
use crate::model::workspace::{CardField, CardState, Typing, Workspace};
use crate::ui::scene::{Look, Target};
use crate::ui::text::{Face, Fonts};
use yori_client::NoRelay;

/// Minimum room reserved for the relay address field before placing "Reset to
/// default" on the row below.
const MIN_RELAY_FIELD: f32 = 160.0;
/// Widest the relay address field stretches on wide cards.
const MAX_RELAY_FIELD: f32 = 340.0;

/// A card's relay address row, measured before it is drawn.
pub(super) struct HomeRelayPlan {
    hidden: bool,
    editable: bool,
    typing: bool,
    shown: String,
    placeholder: Option<Shown>,
    offers_reset: bool,
    reset_beside: bool,
    reset_w: f32,
    lines: Vec<Line>,
    pub(super) height: f32,
}

pub(super) fn home_relay_plan(
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    m: &MachineView,
    width: f32,
) -> HomeRelayPlan {
    if m.is_shared() {
        return HomeRelayPlan::hidden();
    }
    let small = look.ui_size * 12.0 / 13.0;
    let narrow = width < WIDE;
    let value_w = if narrow { width } else { width - LABEL };
    let card = w.machine_settings.cards.get(&m.id).cloned().unwrap_or_default();
    let typing = w.machine_settings.typing.as_ref().filter(|t| t.machine == m.id && t.field == CardField::RelayAddress);
    let editable = w.can_edit_home_relay(m).is_ok();
    let offers_reset = editable && w.home_relay_is_custom(m) && !card.home_relay_sending;
    let reset_w = fonts.measure(Face::UiMedium, small, look.show(machines::reset()).text()) + 20.0;
    let reset_beside = offers_reset && (value_w - reset_w - 10.0) >= MIN_RELAY_FIELD;
    let shown = shown_value(m, typing);
    let placeholder = if typing.is_some() {
        machines::relay_example(Theirs::address("relay.example.org"), Theirs::code("off"))
    } else {
        machines::relay_default()
    };
    let lines = wrapped(fonts, small, under_relay(look, m, &card, typing, editable), value_w);
    let height = measured_height(narrow, editable, offers_reset, reset_beside, lines.len());
    HomeRelayPlan {
        hidden: false,
        editable,
        typing: typing.is_some(),
        shown,
        placeholder: Some(look.show(placeholder)),
        offers_reset,
        reset_beside,
        reset_w,
        lines,
        height,
    }
}

impl HomeRelayPlan {
    fn hidden() -> Self {
        Self {
            hidden: true,
            editable: false,
            typing: false,
            shown: String::new(),
            placeholder: None,
            offers_reset: false,
            reset_beside: false,
            reset_w: 0.0,
            lines: Vec::new(),
            height: 0.0,
        }
    }
}

fn shown_value(m: &MachineView, typing: Option<&Typing>) -> String {
    if let Some(t) = typing {
        return t.text.clone();
    }
    match &m.home_relay {
        Some(Ok(home)) => home.relay.clone(),
        Some(Err(NoRelay::Off)) => "off".into(),
        Some(Err(NoRelay::Unnamed)) => String::new(),
        None => m.relay_at().map(|r| r.shown.clone()).unwrap_or_default(),
    }
}

fn under_relay(look: &Look, m: &MachineView, card: &CardState, typing: Option<&Typing>, editable: bool) -> Vec<Line> {
    let ui = &look.theme.ui;
    if card.home_relay_sending || typing.is_some_and(|t| t.saving) {
        return vec![(look.show(settings::saving()), ui.label, false)];
    }
    if typing.is_some() {
        let mut lines = vec![(look.show(machines::relay_hint(Theirs::code("off"))), ui.label, false)];
        lines.extend(said_line(&card.home_relay, look));
        return lines;
    }
    if let Some(said) = said_line(&card.home_relay, look) {
        return vec![said];
    }
    if !editable {
        return vec![(look.show(machines::relay_needs_connection()), ui.label, false)];
    }
    match &m.home_relay {
        Some(Ok(home)) if !home.custom => {
            vec![(look.show(machines::relay_hosted()), ui.label, false)]
        }
        Some(Err(NoRelay::Off)) => vec![(look.show(machines::relays_off()), ui.label, false)],
        _ => Vec::new(),
    }
}

fn measured_height(narrow: bool, editable: bool, offers_reset: bool, reset_beside: bool, lines: usize) -> f32 {
    let mut height = if narrow { LINE } else { 0.0 };
    height += if editable { FIELD + 4.0 } else { ROW };
    if offers_reset && !reset_beside {
        height += 6.0 + BUTTON;
    }
    height += lines as f32 * LINE + 6.0;
    height
}

/// Draw `plan` for `m` from `y` across `(left, right)`: returns the new `y`.
pub(super) fn draw_home_relay(
    mut ink: Ink,
    plan: &HomeRelayPlan,
    m: &MachineView,
    (left, right): (f32, f32),
    mut y: f32,
) -> f32 {
    if plan.hidden {
        return y;
    }
    let ui = &ink.look.theme.ui;
    let small = ink.look.ui_size * 12.0 / 13.0;
    let narrow = right - left < WIDE;
    let value_x = if narrow { left } else { left + LABEL };
    text(
        ink.s,
        ink.fonts,
        Face::Ui,
        small,
        left,
        y,
        if narrow { LINE } else { ROW },
        ui.label,
        ink.look.show(machines::relay()),
    );
    if narrow {
        y += LINE;
    }
    y = draw_value_row(&mut ink, plan, m, (value_x, right), y);
    for (line, colour, dot) in &plan.lines {
        let mut lx = value_x;
        if *dot {
            ink.s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
            lx += 12.0;
        }
        let fitted = ink.fonts.fit_shown(Face::Ui, small, line.clone(), (right - lx).max(0.0));
        text(ink.s, ink.fonts, Face::Ui, small, lx, y, LINE, *colour, fitted);
        y += LINE;
    }
    y + 6.0
}

fn draw_value_row(
    ink: &mut Ink,
    plan: &HomeRelayPlan,
    m: &MachineView,
    (value_x, right): (f32, f32),
    mut y: f32,
) -> f32 {
    let small = ink.look.ui_size * 12.0 / 13.0;
    let hint = plan.placeholder.clone().unwrap_or_else(|| Shown::from(""));
    if !plan.editable {
        let shown = if plan.shown.is_empty() { hint } else { ink.look.show(Theirs::address(&plan.shown)) };
        let colour = if plan.shown.is_empty() { ink.look.theme.ui.label } else { ink.look.theme.ui.secondary };
        let fitted = ink.fonts.fit_shown(Face::Mono, small, shown, (right - value_x).max(0.0));
        text(ink.s, ink.fonts, Face::Mono, small, value_x, y, ROW, colour, fitted);
        return y + ROW;
    }
    let reset_gap = if plan.reset_beside { plan.reset_w + 10.0 } else { 0.0 };
    let field_w = (right - value_x - reset_gap).clamp(0.0, MAX_RELAY_FIELD);
    let rect = Rect::new(value_x, y + 2.0, field_w, FIELD);
    let target = Target::CardField(m.id.clone(), CardField::RelayAddress);
    let name = ink.look.show(machines::relay_address_for(Theirs::name(&m.name)));
    field(ink.s, ink.look, ink.fonts, rect, Face::Mono, &plan.shown, hint, plan.typing, target, name);
    if plan.reset_beside {
        let reset_right = rect.right() + 10.0 + plan.reset_w;
        draw_reset_button(ink, m, reset_right, rect.y + 2.0);
    }
    y += FIELD + 4.0;
    if plan.offers_reset && !plan.reset_beside {
        y += 6.0;
        draw_reset_button(ink, m, value_x + plan.reset_w, y);
        y += BUTTON;
    }
    y
}

fn draw_reset_button(ink: &mut Ink, m: &MachineView, right: f32, y: f32) {
    let target = Target::CardRelayReset(m.id.clone());
    let name = ink.look.show(machines::reset_relay(Theirs::name(&m.name)));
    let label = ink.look.show(machines::reset());
    button(ink.s, ink.look, ink.fonts, right, y, label, target, name, false);
}
