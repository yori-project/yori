//! A card's "Forwards" (client.md, Settings → Machines): on a machine this
//! home owns, before the foot, a section of its own with the title and
//! "Forward a port…" at the right, the port's field while one is typed,
//! each forward this device's daemon holds of the machine's ports (where
//! it listens here, whether anything listens there, Open and Stop), and
//! what the last one asked for came to, in the daemon's words.

use super::{BUTTON, FIELD, Ink, LINE, ROW, button, field, text, wrap_shown};
use crate::language::messages::{jump, machines, words};
use crate::language::{Shown, Theirs};
use crate::model::forwards::{Hit, forward_text};
use crate::model::layout::Rect;
use crate::model::machines::{MachineId, MachineView};
use crate::model::workspace::{CardField, Workspace};
use crate::ui::scene::{Look, Target};
use crate::ui::text::{Face, Fonts};
use yori_client::forwards::Forward;

/// The title's line.
const TITLE: f32 = 20.0;
/// Above the section's rule, and between it and the title.
const ABOVE: f32 = 10.0;
/// Under the title, and under the field.
const BELOW: f32 = 6.0;
/// The port field's width.
const PORT_FIELD: f32 = 120.0;

/// The card's forwards section, measured; none on a machine shared with
/// this home, whose ports aren't its to open.
pub(super) struct ForwardsPlan {
    section: Option<Section>,
    pub(super) height: f32,
}

/// What the section shows.
struct Section {
    machine: MachineId,
    name: String,
    forwards: Vec<Forward>,
    /// What's typed in the port's field, and whether it is asked already.
    typing: Option<(String, bool)>,
    /// What the last one came to, its lines, and whether it was refused.
    note: Vec<Shown>,
    refused: bool,
}

/// Measure `m`'s forwards section across `inner`.
pub(super) fn plan(w: &Workspace, look: &Look, fonts: &mut Fonts, m: &MachineView, inner: f32) -> ForwardsPlan {
    if m.is_shared() {
        return ForwardsPlan { section: None, height: 0.0 };
    }
    let typing = w.machine_settings.typing.as_ref().filter(|t| t.machine == m.id && t.field == CardField::Forward);
    let size = look.ui_size * 12.0 / 13.0;
    let said = w.machine_settings.cards.get(&m.id).and_then(|c| c.forward.as_ref());
    let note = said.map(|s| wrap_shown(fonts, Face::Ui, size, &look.show(s.text.clone()), inner)).unwrap_or_default();
    let section = Section {
        machine: m.id.clone(),
        name: m.name.clone(),
        forwards: w.machines.forwards.of_machine(&m.id).cloned().collect(),
        typing: typing.map(|t| (t.text.clone(), t.saving)),
        note,
        refused: said.is_some_and(|s| s.refused),
    };
    let height = section.height();
    ForwardsPlan { section: Some(section), height }
}

impl Section {
    fn height(&self) -> f32 {
        let field = if self.typing.is_some() { FIELD + BELOW } else { 0.0 };
        let rows = if self.forwards.is_empty() { LINE } else { self.forwards.len() as f32 * ROW };
        ABOVE + 1.0 + ABOVE + TITLE + BELOW + field + rows + self.note.len() as f32 * LINE
    }
}

/// Draw the section planned in `p` across `span` (its left and right),
/// from `top`: where it ends.
pub(super) fn draw(ink: Ink, p: &ForwardsPlan, span: (f32, f32), top: f32) -> f32 {
    let Some(section) = &p.section else { return top };
    let mut pen = Pen { ink, section, left: span.0, right: span.1 };
    let y = pen.title(top);
    let y = pen.field(y);
    let y = pen.forwards(y);
    pen.note(y)
}

/// The section being drawn.
struct Pen<'a> {
    ink: Ink<'a>,
    section: &'a Section,
    left: f32,
    right: f32,
}

impl Pen<'_> {
    fn small(&self) -> f32 {
        self.ink.look.ui_size * 12.0 / 13.0
    }

    /// The rule, the title, and "Forward a port…" while no port is typed.
    fn title(&mut self, y: f32) -> f32 {
        let Ink { s, look, fonts, .. } = &mut self.ink;
        let ui = &look.theme.ui;
        let y = y + ABOVE;
        s.rect(Rect::new(self.left, y, self.right - self.left, 1.0), ui.divider, 0.0);
        let y = y + 1.0 + ABOVE;
        let size = look.ui_size * 14.0 / 13.0;
        text(s, fonts, Face::UiSemibold, size, self.left, y, TITLE, ui.text, look.show(machines::forwards()));
        if self.section.typing.is_none() {
            let target = Target::Forwards(Hit::ForwardAPort(self.section.machine.clone()));
            let name = look.show(machines::forward_a_port_of(Theirs::name(&self.section.name)));
            let label = look.show(machines::forward_a_port());
            button(s, look, fonts, self.right, y + (TITLE - BUTTON) / 2.0, label, target, name, false);
        }
        y + TITLE + BELOW
    }

    /// The port's field while one is typed, and "Forwarding…" once asked.
    fn field(&mut self, y: f32) -> f32 {
        let Some((typed, asked)) = &self.section.typing else { return y };
        let small = self.small();
        let Ink { s, look, fonts, .. } = &mut self.ink;
        let r = Rect::new(self.left, y, PORT_FIELD.min(self.right - self.left), FIELD);
        let target = Target::CardField(self.section.machine.clone(), CardField::Forward);
        let name = look.show(machines::port_of(Theirs::name(&self.section.name)));
        field(s, look, fonts, r, Face::Mono, typed, look.show(machines::port()), true, target, name);
        if *asked {
            text(
                s,
                fonts,
                Face::Ui,
                small,
                r.right() + 10.0,
                y,
                FIELD,
                look.theme.ui.label,
                look.show(machines::forwarding()),
            );
        }
        y + FIELD + BELOW
    }

    /// Each forward on a row of its own; a line saying there are none.
    fn forwards(&mut self, y: f32) -> f32 {
        if self.section.forwards.is_empty() {
            let (small, ui) = (self.small(), &self.ink.look.theme.ui);
            let words = self.ink.look.show(machines::no_ports(Theirs::name(&self.section.name)));
            text(self.ink.s, self.ink.fonts, Face::Ui, small, self.left, y, LINE, ui.label, words);
            return y + LINE;
        }
        let mut y = y;
        for f in &self.section.forwards {
            self.forward(f, y);
            y += ROW;
        }
        y
    }

    /// One forward: where it listens here, whether anything listens
    /// there, then Open and Stop at the right.
    fn forward(&mut self, f: &Forward, y: f32) {
        let small = self.small();
        let Ink { s, look, fonts, .. } = &mut self.ink;
        let ui = &look.theme.ui;
        let (machine, name) = (&self.section.machine, &self.section.name);
        let by = y + (ROW - BUTTON) / 2.0;
        let stop = Target::Forwards(Hit::Stop(machine.clone(), f.port));
        let port = || (Theirs::name(name), Theirs::number(f.port));
        let (label, name) = (machines::stop(), jump::stop_forwarding(port().0, port().1));
        let stop = button(s, look, fonts, self.right, by, look.show(label), stop, look.show(name), false);
        let open = Target::Forwards(Hit::Open(machine.clone(), f.port));
        let (label, name) = (machines::open_page(), machines::open_forward(port().0, port().1));
        let open = button(s, look, fonts, stop.x - 8.0, by, look.show(label), open, look.show(name), false);
        let state = if f.listening { machines::listening() } else { machines::nothing_listens() };
        let words = look.show(words::joined(Theirs::address(forward_text(f)), state));
        let fitted = fonts.fit_shown(Face::Ui, small, words, (open.x - 10.0 - self.left).max(0.0));
        text(s, fonts, Face::Ui, small, self.left, y, ROW, if f.listening { ui.secondary } else { ui.label }, fitted);
    }

    /// What the last one came to: the daemon's words for a refusal.
    fn note(&mut self, y: f32) -> f32 {
        let small = self.small();
        let Ink { s, look, fonts, .. } = &mut self.ink;
        let colour = if self.section.refused { look.theme.ui.needs_you_text } else { look.theme.ui.secondary };
        let mut y = y;
        for line in &self.section.note {
            text(s, fonts, Face::Ui, small, self.left, y, LINE, colour, line.clone());
            y += LINE;
        }
        y
    }
}
