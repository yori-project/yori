//! A machine's card measured before it is drawn: its fields' lines, its
//! foot and its height, so only the cards in view are drawn. Its own module
//! as the measuring, apart from the drawing.

use super::default_folder::{default_folder_plan, DefaultFolderPlan};
use super::home_relay::{home_relay_plan, HomeRelayPlan};
use super::setup::{setup_plan, SetupPlan};
use super::version::{version_plan, VersionPlan};
use super::{BUTTON, CHIP, FIELD, LABEL, LINE, PAD, ROW, WIDE};
use crate::language::messages::{machines, settings};
use crate::language::{Message, Shown, Theirs};
use crate::model::machines::MachineView;
use crate::model::theme::Rgba;
use crate::model::workspace::{foot, CardField, CardLine, CardState, Foot, Question, Typing, Workspace};
use crate::ui::scene::Look;
use crate::ui::text::{Face, Fonts};

/// A line a card says: its words, their colour, and whether a done dot
/// goes before them.
pub(super) type Line = (Shown, Rgba, bool);

/// What a card's foot holds: its question's lines, or its buttons.
pub(super) enum FootPlan {
    /// The buttons it offers, and how the last try went.
    Buttons(Foot, Option<CardLine>, bool),
    /// The question, its lines.
    Asking(Question, Vec<Shown>),
}

/// Everything a card draws, measured: its height, before it is drawn.
pub(super) struct Plan<'a> {
    pub(super) m: &'a MachineView,
    pub(super) card: CardState,
    /// Labels above values.
    pub(super) narrow: bool,
    /// Lines under the name field: (text, colour, a done dot).
    pub(super) name_lines: Vec<Line>,
    /// Lines under the SSH address field.
    pub(super) ssh_lines: Vec<Line>,
    /// Suggestions shown under the SSH address field.
    pub(super) suggest: bool,
    pub(super) foot: FootPlan,
    pub(super) version: VersionPlan,
    /// Its home relay address row (editable for owned online machines).
    pub(super) home_relay: Option<HomeRelayPlan>,
    /// Its default starting folder row (editable for owned machines).
    pub(super) default_folder: Option<DefaultFolderPlan>,
    /// Its "Reach from anywhere": none on this machine.
    pub(super) relay: super::relay::RelayPlan,
    /// Its forwards: none on a machine shared with this home.
    pub(super) forwards: super::forwards::ForwardsPlan,
    /// Its setup steps (Settings → Machines).
    pub(super) setup: SetupPlan,
    /// Its height: what it holds, or more to be as tall as the tallest
    /// card in its row.
    pub(super) height: f32,
}

pub(super) fn said_line(said: &Option<CardLine>, look: &Look) -> Option<Line> {
    let ui = &look.theme.ui;
    said.as_ref().map(|s| {
        let words = look.show(s.text.clone());
        if s.refused {
            (words, ui.needs_you_text, false)
        } else {
            (words, ui.running, true)
        }
    })
}

/// Measure `m`'s card at `width`.
pub(super) fn plan<'a>(w: &Workspace, look: &Look, fonts: &mut Fonts, m: &'a MachineView, width: f32) -> Plan<'a> {
    let inner = width - 2.0 * PAD;
    let narrow = inner < WIDE;
    let card = w.machine_settings.cards.get(&m.id).cloned().unwrap_or_default();
    let typing = |field| w.machine_settings.typing.as_ref().filter(|t| t.machine == m.id && t.field == field);
    let ssh_typing = typing(CardField::Ssh);
    // Each line wrapped to where it's drawn: under the name field, and
    // under the SSH address's value.
    let small = look.ui_size * 12.0 / 13.0;
    let value_w = if narrow { inner } else { inner - LABEL };
    let name_lines = wrapped(fonts, small, name_lines(look, typing(CardField::Name), &card), inner - 16.0);
    let ssh_lines = wrapped(fonts, small, ssh_lines(look, ssh_typing, &card), value_w);
    let suggest = ssh_typing.is_some() && !w.ssh_suggestions().is_empty();
    let foot = match card.asking {
        Some(q) => {
            let words = w.card_question(&m.id, q).map(|asked| look.show(asked));
            let lines = words.map(|words| fonts.wrap(Face::Ui, look.ui_size, &words, inner));
            FootPlan::Asking(q, lines.unwrap_or_default())
        }
        None => FootPlan::Buttons(foot(m), card.foot.clone(), card.removing),
    };
    let version = version_plan(w, look, fonts, m, inner);
    let home_relay = home_relay_plan(w, look, fonts, m, inner);
    let default_folder = default_folder_plan(w, look, fonts, m, inner);
    let relay = super::relay::plan(look, fonts, m, &card, inner);
    let forwards = super::forwards::plan(w, look, fonts, m, inner);
    let setup = setup_plan(w, look, m, inner);
    let mut plan = Plan {
        m,
        card,
        narrow,
        name_lines,
        ssh_lines,
        suggest,
        foot,
        version,
        home_relay,
        default_folder,
        relay,
        forwards,
        setup,
        height: 0.0,
    };
    plan.height = plan.measured();
    plan
}

impl Plan<'_> {
    /// Its height, from what it holds.
    fn measured(&self) -> f32 {
        // Each detail row: one line wide, a label line and the value narrow.
        let row = |value: f32| if self.narrow { LINE + value } else { value.max(ROW) };
        let addresses = (self.m.addresses.len().max(1) as f32) * LINE + 6.0;
        let mut height = PAD + FIELD;
        if self.narrow {
            height += LINE;
        }
        height += 4.0 + super::relay::path_line(self.m) + self.name_lines.len() as f32 * LINE + 10.0 + 1.0 + 8.0;
        height += row(ROW) + row(addresses) + row(ROW) + self.version.height + row(FIELD + 4.0);
        if self.suggest {
            height += CHIP + 6.0;
        }
        height += self.ssh_lines.len() as f32 * LINE;
        height += self.home_relay.as_ref().map_or(0.0, |relay| relay.height)
            + self.default_folder.as_ref().map_or(0.0, |folder| folder.height)
            + self.relay.height
            + self.forwards.height
            + self.setup.height;
        height += 8.0 + 1.0;
        height += match &self.foot {
            FootPlan::Buttons(..) => 12.0 + BUTTON + PAD,
            FootPlan::Asking(_, lines) => 12.0 + lines.len() as f32 * 20.0 + 10.0 + BUTTON + PAD,
        };
        height
    }
}

/// The lines under the name field: what the name is, a rename elsewhere
/// or under way while it's typed in, and how the last went.
fn name_lines(look: &Look, typing: Option<&Typing>, card: &CardState) -> Vec<Line> {
    let ui = &look.theme.ui;
    let mut lines = vec![(look.show(machines::only_here()), ui.label, false)];
    if let Some(t) = typing {
        if let Some(now) = &t.elsewhere {
            lines.push((look.show(machines::renamed_elsewhere(Theirs::name(now))), ui.accent, false));
        }
        if t.saving {
            lines.push((look.show(machines::renaming()), ui.label, false));
        }
    }
    lines.extend(said_line(&card.name, look));
    lines
}

/// The lines under the SSH address: what becomes of its port and that
/// it's saving while it's typed in, and how the last change went.
fn ssh_lines(look: &Look, typing: Option<&Typing>, card: &CardState) -> Vec<Line> {
    let ui = &look.theme.ui;
    let mut lines = Vec::new();
    if let Some(t) = typing {
        lines.extend(port_line(t).map(|line| (look.show(line), ui.label, false)));
        if t.saving {
            lines.push((look.show(settings::saving()), ui.label, false));
        }
    }
    lines.extend(said_line(&card.ssh, look));
    lines
}

/// What becomes of the SSH address's port with what's typed: kept with
/// the same address, gone with a new one.
fn port_line(t: &Typing) -> Option<Message> {
    let had = t.had_ssh.as_ref()?;
    Some(port_stays(had.port?, t.text.trim() == had.address))
}

/// What becomes of an SSH address's `port` with what's typed: kept with the
/// `same` address, gone with a new one.
pub(in crate::ui) fn port_stays(port: u16, same: bool) -> Message {
    let port = Theirs::number(port);
    if same {
        machines::port_kept(port)
    } else {
        machines::port_goes(port)
    }
}

/// `lines` wrapped to `width` at `size` (a done dot takes 12 px), the dot
/// on each one's first line.
pub(super) fn wrapped(fonts: &mut Fonts, size: f32, lines: Vec<Line>, width: f32) -> Vec<Line> {
    lines
        .into_iter()
        .flat_map(|(t, c, dot)| {
            let room = if dot { width - 12.0 } else { width };
            let lines = fonts.wrap(Face::Ui, size, &t, room.max(0.0));
            lines.into_iter().enumerate().map(move |(i, l)| (l, c, dot && i == 0)).collect::<Vec<_>>()
        })
        .collect()
}
