//! One card of a machine this home dials, drawn from its plan: its row,
//! name and SSH address fields, version line, relay, forwards and foot. Its own module as
//! the card, apart from this machine's read-only one.

use super::home_relay::draw_home_relay;
use super::plan::{FootPlan, Plan};
use super::version::draw_version;
use super::{BUTTON, CHIP, FIELD, Ink, LABEL, LINE, NAME_FIELD, PAD, ROW, SSH_FIELD, button, field, text};
use crate::language::Shown;
use crate::model::layout::Rect;
use crate::model::machines::Reach;
use crate::model::theme::Rgba;
use crate::model::workspace::{CardField, CardLine, Foot, Question, Typing, Workspace, gives, grouped};
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};
use std::time::SystemTime;

/// Draw `p`'s card in `rect`, top to bottom: its name, details, version,
/// SSH address, relay, forwards and foot.
pub(super) fn card(ink: Ink, p: &Plan, rect: Rect) {
    let Ink { s, w, look, fonts } = ink;
    s.rect(rect, over(look.theme.ui.text.with_alpha(0.035), look.theme.ui.pane), 14.0);
    let left = rect.x + PAD;
    let right = rect.right() - PAD;
    let value_x = if p.narrow { left } else { left + LABEL };
    let mut pen = Pen { s, w, look, fonts, p, rect, left, right, value_x, small: look.ui_size * 12.0 / 13.0 };
    let y = pen.name(rect.y + PAD);
    let y = pen.fingerprint(y);
    let y = pen.addresses(y);
    let y = pen.gives(y);
    let y = draw_version(pen.s, w, look, pen.fonts, &p.version, p.m, left, right, y);
    let y = pen.ssh(y);
    let y = pen.suggestions(y);
    let y = pen.lines(&p.ssh_lines, value_x, y);
    let ink = Ink { s: pen.s, w, look, fonts: pen.fonts };
    let y = draw_home_relay(ink, &p.home_relay, p.m, (left, right), y);
    let place = super::relay::Place { span: (left, right), card: rect, top: y };
    let y = super::relay::draw(pen.s, look, pen.fonts, &p.relay, place);
    let ink = Ink { s: pen.s, w, look, fonts: pen.fonts };
    let y = super::forwards::draw(ink, &p.forwards, (left, right), y);
    pen.foot(y + 8.0);
}

/// A card being drawn: on what and with what, from its plan, and where
/// its columns are.
struct Pen<'a, 'm> {
    s: &'a mut Scene,
    w: &'a Workspace,
    look: &'a Look<'a>,
    fonts: &'a mut Fonts,
    p: &'a Plan<'m>,
    rect: Rect,
    left: f32,
    right: f32,
    /// Where a detail's value starts: under its label narrow, beside it
    /// wide.
    value_x: f32,
    /// The card's small text.
    small: f32,
}

impl<'a> Pen<'a, '_> {
    /// The name: the state dot, the field, the star, and the state in
    /// words; then how it's reached and the name's lines, and a divider.
    /// Where it ends.
    fn name(&mut self, y: f32) -> f32 {
        let p = self.p;
        let field_x = self.left + 16.0;
        let y = self.name_row(y, field_x);
        let y = super::relay::draw_path_line(self.s, self.look, self.fonts, p.m, [field_x, y]);
        let y = self.lines(&p.name_lines, field_x, y) + 10.0;
        self.s.rect(Rect::new(self.left, y, self.right - self.left, 1.0), self.look.theme.ui.divider, 0.0);
        y + 1.0 + 8.0
    }

    /// The name's row: the state dot, the field, the star, and the state
    /// in words (beside them wide, under them narrow). Where it ends.
    fn name_row(&mut self, y: f32, field_x: f32) -> f32 {
        let m = self.p.m;
        crate::ui::sidebar::state_dot(self.s, self.look, self.left + 3.5, y + FIELD / 2.0, &m.shown_reach());
        let words = m.meta(SystemTime::now()).map_or_else(|| Shown::from(""), |words| self.look.show(words));
        let starred = self.w.machines.starred().id == m.id;
        let star_room = if starred { 22.0 } else { 0.0 };
        let (field_w, words_w) = if self.p.narrow {
            ((self.right - field_x - star_room).max(0.0), 0.0)
        } else {
            let words_w = self.fonts.measure(Face::Ui, self.small, words.text()).min((self.right - self.left) * 0.4);
            ((self.right - field_x - star_room - words_w - 16.0).clamp(0.0, NAME_FIELD), words_w)
        };
        let name_field = Rect::new(field_x, y, field_w, FIELD);
        self.name_field(name_field);
        if starred {
            self.star(name_field);
        }
        self.state_words(y, words, words_w, field_x)
    }

    /// The name field, with what's typed in it while it is.
    fn name_field(&mut self, r: Rect) {
        let m = self.p.m;
        let typing = self.typing(CardField::Name);
        let shown = typing.map_or(m.name.as_str(), |t| t.text.as_str());
        let target = Target::CardField(m.id.clone(), CardField::Name);
        let name = format!("Name of {}", m.name);
        field(self.s, self.look, self.fonts, r, Face::UiMedium, shown, "a name", typing.is_some(), target, name);
    }

    /// The star after the name field: new sessions start on this machine.
    fn star(&mut self, name_field: Rect) {
        let label = format!("{} is starred: new sessions start here", self.p.m.name);
        let (x, y) = (name_field.right(), name_field.y);
        crate::ui::sidebar::star(self.s, x + 6.0, y + 8.0, 13.0, true, self.look.theme.ui.accent);
        self.s.hit_area(Rect::new(x + 4.0, y + 4.0, 18.0, 22.0), Target::SettingsPage, label);
    }

    /// The state in words: under the name field narrow, at the card's
    /// right beside it wide. Where the name's row ends.
    fn state_words(&mut self, y: f32, words: Shown, words_w: f32, field_x: f32) -> f32 {
        let ui = &self.look.theme.ui;
        let colour = if matches!(self.p.m.reach, Reach::NotTrusted { .. }) { ui.needs_you_text } else { ui.label };
        if self.p.narrow {
            let y = y + FIELD;
            let fitted = self.fonts.fit_shown(Face::Ui, self.small, words, self.right - self.left - 16.0);
            text(self.s, self.fonts, Face::Ui, self.small, field_x, y, LINE, colour, fitted);
            return y + LINE + 4.0;
        }
        let fitted = self.fonts.fit_shown(Face::Ui, self.small, words, words_w);
        let fw = self.fonts.measure(Face::Ui, self.small, fitted.text());
        text(self.s, self.fonts, Face::Ui, self.small, self.right - fw, y, FIELD, colour, fitted);
        y + FIELD + 4.0
    }

    /// The card's `field` while it has the keyboard.
    fn typing(&self, field: CardField) -> Option<&'a Typing> {
        let w: &'a Workspace = self.w;
        w.machine_settings.typing.as_ref().filter(|t| t.machine == self.p.m.id && t.field == field)
    }

    /// `lines` from `x`, each fitted to the card, a done dot before those
    /// that have one. Where they end.
    fn lines(&mut self, lines: &[(String, Rgba, bool)], x: f32, mut y: f32) -> f32 {
        for (line, colour, dot) in lines {
            let mut lx = x;
            if *dot {
                self.s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
                lx += 12.0;
            }
            let fitted = self.fonts.fit(Face::Ui, self.small, line, (self.right - lx).max(0.0));
            text(self.s, self.fonts, Face::Ui, self.small, lx, y, LINE, *colour, fitted);
            y += LINE;
        }
        y
    }

    /// A detail's label: where its value goes (under it narrow, beside it
    /// wide).
    fn label(&mut self, y: f32, label: &str) -> f32 {
        let h = if self.p.narrow { LINE } else { ROW };
        text(self.s, self.fonts, Face::Ui, self.small, self.left, y, h, self.look.theme.ui.label, label.to_string());
        if self.p.narrow { y + LINE } else { y }
    }

    /// The fingerprint, and Copy (and "Copied", once it has).
    fn fingerprint(&mut self, y: f32) -> f32 {
        let (m, ui) = (self.p.m, &self.look.theme.ui);
        let vy = self.label(y, "Fingerprint");
        let target = Target::CardCopy(m.id.clone());
        let name = format!("Copy {}'s fingerprint", m.name);
        let copy = button(self.s, self.look, self.fonts, self.right, vy + 1.0, "Copy", target, name, false);
        let fp = self.fonts.fit(Face::Mono, self.small, &grouped(&m.id), (copy.x - self.value_x - 8.0).max(0.0));
        text(self.s, self.fonts, Face::Mono, self.small, self.value_x, vy, ROW, ui.text, fp);
        if self.p.card.copied {
            let cw = self.fonts.measure(Face::Ui, self.small, "Copied");
            text(self.s, self.fonts, Face::Ui, self.small, copy.x - cw - 8.0, vy, ROW, ui.running, "Copied");
        }
        vy + ROW
    }

    /// The addresses, each on a line, in the order they are dialed.
    fn addresses(&mut self, y: f32) -> f32 {
        let (addresses, ui) = (&self.p.m.addresses, &self.look.theme.ui);
        let vy = self.label(y, "Addresses");
        let lines = (addresses.len().max(1) as f32) * LINE + 6.0;
        if addresses.is_empty() {
            text(self.s, self.fonts, Face::Ui, self.small, self.value_x, vy + 3.0, LINE, ui.label, "none");
        }
        for (i, a) in addresses.iter().enumerate() {
            let a = self.fonts.fit(Face::Mono, self.small, a, self.right - self.value_x);
            let ay = vy + 3.0 + i as f32 * LINE;
            text(self.s, self.fonts, Face::Mono, self.small, self.value_x, ay, LINE, ui.secondary, a);
        }
        vy + if self.p.narrow { lines } else { lines.max(ROW) }
    }

    /// What it gives this home.
    fn gives(&mut self, y: f32) -> f32 {
        let vy = self.label(y, "Gives this home");
        let given = self.fonts.fit(Face::Ui, self.small, &gives(self.p.m), self.right - self.value_x);
        text(self.s, self.fonts, Face::Ui, self.small, self.value_x, vy, ROW, self.look.theme.ui.secondary, given);
        vy + ROW
    }

    /// The SSH address: a field, then its port (shown, not edited here)
    /// and Clear after it.
    fn ssh(&mut self, y: f32) -> f32 {
        let m = self.p.m;
        let vy = self.label(y, "SSH address");
        let typing = self.typing(CardField::Ssh);
        let port = m.ssh.as_ref().and_then(|s| s.port).map(|p| format!("port {p}"));
        let port_w = port.as_ref().map_or(0.0, |p| self.fonts.measure(Face::Ui, self.small, p) + 10.0);
        let clears = m.ssh.is_some() && typing.is_none();
        let clear_w = if clears { self.fonts.measure(Face::UiMedium, self.small, "Clear") + 20.0 + 10.0 } else { 0.0 };
        let field_w = (self.right - self.value_x - port_w - clear_w).clamp(0.0, SSH_FIELD);
        let r = Rect::new(self.value_x, vy + 2.0, field_w, FIELD);
        self.after_ssh(r, port, clears.then_some(clear_w));
        self.ssh_field(r, typing);
        let y = vy + FIELD + 4.0;
        if self.p.narrow { y } else { y.max(vy + ROW) }
    }

    /// After the SSH address's field: its port, and Clear (`clear_w`
    /// wide, with the gap before it) when it clears.
    fn after_ssh(&mut self, field: Rect, port: Option<String>, clear_w: Option<f32>) {
        let mut after = field.right() + 10.0;
        if let Some(port) = port {
            let port_w = self.fonts.measure(Face::Ui, self.small, &port) + 10.0;
            text(self.s, self.fonts, Face::Ui, self.small, after, field.y, FIELD, self.look.theme.ui.label, port);
            after += port_w;
        }
        let Some(clear_w) = clear_w else { return };
        let m = self.p.m;
        let (target, name) = (Target::CardClear(m.id.clone()), format!("Clear {}'s SSH address", m.name));
        button(self.s, self.look, self.fonts, after + clear_w - 10.0, field.y + 2.0, "Clear", target, name, false);
    }

    /// The SSH address's field: what's typed while it is, else the address.
    fn ssh_field(&mut self, r: Rect, typing: Option<&Typing>) {
        let m = self.p.m;
        let shown = match typing {
            Some(t) => t.text.clone(),
            None => m.ssh.as_ref().map(|s| s.address.clone()).unwrap_or_default(),
        };
        let target = Target::CardField(m.id.clone(), CardField::Ssh);
        let name = format!("SSH address for {}", m.name);
        field(self.s, self.look, self.fonts, r, Face::Mono, &shown, "user@host", typing.is_some(), target, name);
    }

    /// The hosts in the person's ssh config, under the SSH address while
    /// it's typed in: as many as fit. Where they end.
    fn suggestions(&mut self, y: f32) -> f32 {
        if !self.p.suggest {
            return y;
        }
        let (w, ui) = (self.w, &self.look.theme.ui);
        let y = y + 4.0;
        let lead = "From your ssh config:";
        let lw = self.fonts.measure(Face::Ui, self.small, lead);
        let mut cx = self.value_x;
        if self.right - self.value_x - lw > 80.0 {
            text(self.s, self.fonts, Face::Ui, self.small, cx, y, CHIP, ui.label, lead);
            cx += lw + 8.0;
        }
        for host in w.ssh_suggestions() {
            let hw = self.fonts.measure(Face::Mono, self.small, host) + 16.0;
            if cx + hw > self.right {
                break;
            }
            self.suggestion(host, Rect::new(cx, y, hw, CHIP));
            cx += hw + 6.0;
        }
        y + CHIP + 2.0
    }

    /// One host suggested, in `chip`.
    fn suggestion(&mut self, host: &str, chip: Rect) {
        let ui = &self.look.theme.ui;
        let target = Target::CardSuggest(host.to_string());
        let fill = if self.look.hover.as_ref() == Some(&target) { ui.selected } else { ui.field };
        self.s.boxed(chip, fill, ui.divider, 1.0, 7.0);
        text(self.s, self.fonts, Face::Mono, self.small, chip.x + 8.0, chip.y, chip.h, ui.secondary, host.to_string());
        self.s.hit_area(chip, target, format!("Use {host}"));
    }

    /// The foot: Remove… (or Leave…), or the question.
    fn foot(&mut self, y: f32) {
        let p = self.p;
        match &p.foot {
            FootPlan::Buttons(offers, said, removing) => self.foot_buttons(y, *offers, said.as_ref(), *removing),
            FootPlan::Asking(q, lines) => self.question(y, *q, lines),
        }
    }

    /// The foot's buttons at the right (none while removing), and how the
    /// last try went, or "Removing…", at the left.
    fn foot_buttons(&mut self, y: f32, offers: Foot, said: Option<&CardLine>, removing: bool) {
        let ui = &self.look.theme.ui;
        self.s.rect(Rect::new(self.left, y, self.right - self.left, 1.0), ui.divider, 0.0);
        let y = y + 1.0 + 12.0;
        let end = if removing { self.right } else { self.asks(y, offers) };
        let note = match (said, removing) {
            (_, true) => Some(("Removing…".to_string(), ui.label)),
            (Some(said), false) => Some((
                self.look.languages.show(&said.text).text().to_string(),
                if said.refused { ui.needs_you_text } else { ui.label },
            )),
            (None, false) => None,
        };
        let Some((note, colour)) = note else { return };
        let fitted = self.fonts.fit(Face::Ui, self.small, &note, (end - self.left - 8.0).max(0.0));
        text(self.s, self.fonts, Face::Ui, self.small, self.left, y, BUTTON, colour, fitted);
    }

    /// The questions the foot offers, right to left from the card's right:
    /// where the leftmost starts.
    fn asks(&mut self, y: f32, offers: Foot) -> f32 {
        let m = self.p.m;
        let asks: &[(&str, Question)] = match offers {
            Foot::Remove => &[("Remove…", Question::Remove)],
            Foot::Leave => &[("Leave…", Question::Leave)],
            Foot::LeaveOrRemoveAnyway => &[("Leave…", Question::Leave), ("Remove anyway…", Question::RemoveAnyway)],
        };
        let mut end = self.right;
        for (label, q) in asks.iter().rev() {
            let target = Target::CardAsk(m.id.clone(), *q);
            let b = button(self.s, self.look, self.fonts, end, y, label, target, ask_name(*q, &m.name), false);
            end = b.x - 8.0;
        }
        end
    }

    /// The card's foot turned into the question `q`, in the needs-you
    /// colour: its `lines`, then its answer and Cancel.
    fn question(&mut self, y: f32, q: Question, lines: &[String]) {
        let (look, rect) = (self.look, self.rect);
        let ui = &look.theme.ui;
        let band = Rect::new(rect.x + 1.0, y, rect.w - 2.0, rect.bottom() - y - 1.0);
        self.s.rect(band, ui.needs_you.with_alpha(0.07), 11.0);
        self.s.rect(Rect::new(rect.x + 1.0, y, rect.w - 2.0, 1.0), ui.needs_you.with_alpha(0.35), 0.0);
        let mut y = y + 12.0;
        for line in lines {
            text(self.s, self.fonts, Face::Ui, look.ui_size, self.left, y, 20.0, ui.text, line.clone());
            y += 20.0;
        }
        y += 10.0;
        let confirm = q.confirm();
        let name = format!("{confirm} {}", self.p.m.name);
        let b = button(self.s, look, self.fonts, self.right, y, confirm, Target::CardConfirm, name, true);
        button(self.s, look, self.fonts, b.x - 8.0, y, "Cancel", Target::CardCancel, "Cancel".into(), false);
    }
}

/// What a foot's button that asks `q` is called, for the machine `name`.
fn ask_name(q: Question, name: &str) -> String {
    match q {
        Question::Remove => format!("Remove {name}…"),
        Question::Leave => format!("Leave {name}…"),
        Question::RemoveAnyway => format!("Remove {name} anyway…"),
    }
}
