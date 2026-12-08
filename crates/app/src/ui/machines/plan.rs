//! A machine's card measured before it is drawn: its fields' lines, its
//! foot and its height, so only the cards in view are drawn. Its own module
//! as the measuring, apart from the drawing.

use super::version::{VersionPlan, version_plan};
use super::{BUTTON, CHIP, FIELD, LABEL, LINE, PAD, ROW, WIDE, wrap};
use crate::model::machines::MachineView;
use crate::model::theme::Rgba;
use crate::model::workspace::{CardField, CardState, Foot, Question, Said, Workspace, foot};
use crate::ui::scene::Look;
use crate::ui::text::{Face, Fonts};

/// What a card's foot holds: its question's lines, or its buttons.
pub(super) enum FootPlan {
    /// The buttons it offers, and how the last try went.
    Buttons(Foot, Option<Said>, bool),
    /// The question, its lines.
    Asking(Question, Vec<String>),
}

/// Everything a card draws, measured: its height, before it is drawn.
pub(super) struct Plan<'a> {
    pub(super) m: &'a MachineView,
    pub(super) card: CardState,
    /// Labels above values.
    pub(super) narrow: bool,
    /// Lines under the name field: (text, colour, a done dot).
    pub(super) name_lines: Vec<(String, Rgba, bool)>,
    /// Lines under the SSH address field.
    pub(super) ssh_lines: Vec<(String, Rgba, bool)>,
    /// Suggestions shown under the SSH address field.
    pub(super) suggest: bool,
    pub(super) foot: FootPlan,
    pub(super) version: VersionPlan,
    /// Its "Reach from anywhere": none on this machine.
    pub(super) relay: super::relay::RelayPlan,
    /// Its height: what it holds, or more to be as tall as the tallest
    /// card in its row.
    pub(super) height: f32,
}

pub(super) fn said_line(said: &Option<Said>, look: &Look) -> Option<(String, Rgba, bool)> {
    let ui = &look.theme.ui;
    said.as_ref().map(|s| {
        if s.refused { (s.text.clone(), ui.needs_you_text, false) } else { (s.text.clone(), ui.running, true) }
    })
}

/// Measure `m`'s card at `width`.
pub(super) fn plan<'a>(w: &Workspace, look: &Look, fonts: &mut Fonts, m: &'a MachineView, width: f32) -> Plan<'a> {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let inner = width - 2.0 * PAD;
    let narrow = inner < WIDE;
    let card = w.machine_settings.cards.get(&m.id).cloned().unwrap_or_default();
    let typing = w.machine_settings.typing.as_ref().filter(|t| t.machine == m.id);

    let mut name_lines =
        vec![("Only this machine calls it that; it's reached by its key.".to_string(), ui.label, false)];
    if let Some(t) = typing.filter(|t| t.field == CardField::Name) {
        if let Some(now) = &t.elsewhere {
            name_lines.push((format!("renamed to {now} elsewhere"), ui.accent, false));
        }
        if t.saving {
            name_lines.push(("Renaming…".into(), ui.label, false));
        }
    }
    name_lines.extend(said_line(&card.name, look));

    let mut ssh_lines = Vec::new();
    let ssh_typing = typing.filter(|t| t.field == CardField::Ssh);
    if let Some(t) = ssh_typing {
        if let Some(h) = &t.had_ssh
            && let Some(p) = h.port
        {
            let line = if t.text.trim() == h.address {
                format!("Port {p} is kept with this address.")
            } else {
                format!("Port {p} goes with a new address.")
            };
            ssh_lines.push((line, ui.label, false));
        }
        if t.saving {
            ssh_lines.push(("Saving…".into(), ui.label, false));
        }
    }
    ssh_lines.extend(said_line(&card.ssh, look));
    let suggest = ssh_typing.is_some() && !w.ssh_suggestions().is_empty();
    // Each line wrapped to where it's drawn: under the name field, and
    // under the SSH address's value (a done dot takes 12 px).
    let small = base * 12.0 / 13.0;
    let value_w = if narrow { inner } else { inner - LABEL };
    let wrapped = |fonts: &mut Fonts, lines: Vec<(String, Rgba, bool)>, width: f32| -> Vec<(String, Rgba, bool)> {
        lines
            .into_iter()
            .flat_map(|(t, c, dot)| {
                let room = if dot { width - 12.0 } else { width };
                let lines = wrap(fonts, Face::Ui, small, &t, room.max(0.0));
                lines.into_iter().enumerate().map(move |(i, l)| (l, c, dot && i == 0)).collect::<Vec<_>>()
            })
            .collect()
    };
    let name_lines = wrapped(fonts, name_lines, inner - 16.0);
    let ssh_lines = wrapped(fonts, ssh_lines, value_w);

    let foot = match card.asking {
        Some(q) => FootPlan::Asking(q, wrap(fonts, Face::Ui, base, &w.card_question(&m.id, q), inner)),
        None => FootPlan::Buttons(foot(m), card.foot.clone(), card.removing),
    };

    // Each detail row: one line wide, a label line and the value narrow.
    let row = |value: f32| if narrow { LINE + value } else { value.max(ROW) };
    let addresses = (m.addresses.len().max(1) as f32) * LINE + 6.0;
    let mut height = PAD + FIELD;
    if narrow {
        height += LINE;
    }
    height += 4.0 + super::relay::path_line(m) + name_lines.len() as f32 * LINE + 10.0 + 1.0 + 8.0;
    let version = version_plan(w, look, fonts, m, inner);
    height += row(ROW) + row(addresses) + row(ROW) + version.height + row(FIELD + 4.0);
    if suggest {
        height += CHIP + 6.0;
    }
    height += ssh_lines.len() as f32 * LINE;
    let relay = super::relay::plan(look, fonts, m, &card, inner);
    height += relay.height;
    height += 8.0 + 1.0;
    height += match &foot {
        FootPlan::Buttons(..) => 12.0 + BUTTON + PAD,
        FootPlan::Asking(_, lines) => 12.0 + lines.len() as f32 * 20.0 + 10.0 + BUTTON + PAD,
    };
    Plan { m, card, narrow, name_lines, ssh_lines, suggest, foot, version, relay, height }
}
