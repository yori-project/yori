//! One card of a machine this home dials, drawn from its plan: its row,
//! name and SSH address fields, version line and foot. Its own module as
//! the card, apart from this machine's read-only one.

use super::plan::{FootPlan, Plan};
use super::version::draw_version;
use super::{BUTTON, CHIP, FIELD, LABEL, LINE, NAME_FIELD, PAD, ROW, SSH_FIELD, button, field, text};
use crate::model::layout::Rect;
use crate::model::machines::Reach;
use crate::model::workspace::{CardField, Foot, Question, Workspace, gives, grouped};
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};
use std::time::SystemTime;

/// Draw `p`'s card with its top-left at `(x, y)`, `width` wide.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)] // one card, top to bottom
pub(super) fn card(s: &mut Scene, w: &Workspace, look: &Look, fonts: &mut Fonts, p: &Plan, x: f32, y: f32, width: f32) {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small = base * 12.0 / 13.0;
    let m = p.m;
    let now = SystemTime::now();
    let rect = Rect::new(x, y, width, p.height);
    s.rect(rect, over(ui.text.with_alpha(0.035), ui.pane), 14.0);
    let left = x + PAD;
    let right = x + width - PAD;
    let inner = right - left;
    let typing = w.machine_settings.typing.as_ref().filter(|t| t.machine == m.id);
    let mut y = y + PAD;

    // The name: the state dot, the field, the star, and the state in words.
    crate::ui::sidebar::state_dot(s, look, left + 3.5, y + FIELD / 2.0, &m.shown_reach());
    let words = m.meta(now);
    let words_colour = if matches!(m.reach, Reach::NotTrusted { .. }) { ui.needs_you_text } else { ui.label };
    let starred = w.machines.starred().id == m.id;
    let star_room = if starred { 22.0 } else { 0.0 };
    let field_x = left + 16.0;
    let (field_w, words_w) = if p.narrow {
        ((right - field_x - star_room).max(0.0), 0.0)
    } else {
        let words_w = fonts.measure(Face::Ui, small, &words).min(inner * 0.4);
        ((right - field_x - star_room - words_w - 16.0).clamp(0.0, NAME_FIELD), words_w)
    };
    let name_field = Rect::new(field_x, y, field_w, FIELD);
    let name_typing = typing.filter(|t| t.field == CardField::Name);
    let shown = name_typing.map_or(m.name.as_str(), |t| t.text.as_str());
    let target = Target::CardField(m.id.clone(), CardField::Name);
    field(
        s,
        look,
        fonts,
        name_field,
        Face::UiMedium,
        shown,
        "a name",
        name_typing.is_some(),
        target,
        format!("Name of {}", m.name),
    );
    if starred {
        let label = format!("{} is starred: new sessions start here", m.name);
        crate::ui::sidebar::star(s, name_field.right() + 6.0, y + 8.0, 13.0, true, ui.accent);
        s.hit_area(Rect::new(name_field.right() + 4.0, y + 4.0, 18.0, 22.0), Target::SettingsPage, label);
    }
    if p.narrow {
        y += FIELD;
        let fitted = fonts.fit(Face::Ui, small, &words, inner - 16.0);
        text(s, fonts, Face::Ui, small, field_x, y, LINE, words_colour, fitted);
    } else {
        let fitted = fonts.fit(Face::Ui, small, &words, words_w);
        let fw = fonts.measure(Face::Ui, small, &fitted);
        text(s, fonts, Face::Ui, small, right - fw, y, FIELD, words_colour, fitted);
        y += FIELD - LINE;
    }
    y += LINE + 4.0;
    y = super::relay::draw_path_line(s, look, fonts, m, [field_x, y]);
    for (line, colour, dot) in &p.name_lines {
        let mut lx = field_x;
        if *dot {
            s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
            lx += 12.0;
        }
        let fitted = fonts.fit(Face::Ui, small, line, (right - lx).max(0.0));
        text(s, fonts, Face::Ui, small, lx, y, LINE, *colour, fitted);
        y += LINE;
    }
    y += 10.0;
    s.rect(Rect::new(left, y, inner, 1.0), ui.divider, 0.0);
    y += 1.0 + 8.0;

    // The details: a label, then its value beside it (or under it, narrow).
    let value_x = if p.narrow { left } else { left + LABEL };
    let value_w = right - value_x;
    let label = |s: &mut Scene, fonts: &mut Fonts, y: &mut f32, t: &str| -> f32 {
        text(s, fonts, Face::Ui, small, left, *y, if p.narrow { LINE } else { ROW }, ui.label, t.to_string());
        if p.narrow {
            *y += LINE;
        }
        *y
    };

    // Fingerprint, and Copy.
    let vy = label(s, fonts, &mut y, "Fingerprint");
    let fp = grouped(&m.id);
    let copy = button(
        s,
        look,
        fonts,
        right,
        vy + 1.0,
        "Copy",
        Target::CardCopy(m.id.clone()),
        format!("Copy {}'s fingerprint", m.name),
        false,
    );
    let fp_shown = fonts.fit(Face::Mono, small, &fp, (copy.x - value_x - 8.0).max(0.0));
    text(s, fonts, Face::Mono, small, value_x, vy, ROW, ui.text, fp_shown);
    if p.card.copied {
        let cw = fonts.measure(Face::Ui, small, "Copied");
        text(s, fonts, Face::Ui, small, copy.x - cw - 8.0, vy, ROW, ui.running, "Copied".into());
    }
    y = vy + ROW;

    // Addresses, each on a line, in the order they are dialed.
    let vy = label(s, fonts, &mut y, "Addresses");
    let lines = (m.addresses.len().max(1) as f32) * LINE + 6.0;
    if m.addresses.is_empty() {
        text(s, fonts, Face::Ui, small, value_x, vy + 3.0, LINE, ui.label, "none".into());
    }
    for (i, a) in m.addresses.iter().enumerate() {
        let a = fonts.fit(Face::Mono, small, a, value_w);
        text(s, fonts, Face::Mono, small, value_x, vy + 3.0 + i as f32 * LINE, LINE, ui.secondary, a);
    }
    y = vy + if p.narrow { lines } else { lines.max(ROW) };

    // What it gives this home.
    let vy = label(s, fonts, &mut y, "Gives this home");
    let given = fonts.fit(Face::Ui, small, &gives(m), value_w);
    text(s, fonts, Face::Ui, small, value_x, vy, ROW, ui.secondary, given);
    y = vy + ROW;

    // The version it runs, and updating it.
    y = draw_version(s, w, look, fonts, &p.version, m, left, right, y);

    // The SSH address: a field, its port (shown, not edited here), Clear.
    let vy = label(s, fonts, &mut y, "SSH address");
    let ssh_typing = typing.filter(|t| t.field == CardField::Ssh);
    // The field, then its port (shown, not edited here) and Clear after it.
    let port = m.ssh.as_ref().and_then(|s| s.port).map(|p| format!("port {p}"));
    let port_w = port.as_ref().map_or(0.0, |p| fonts.measure(Face::Ui, small, p) + 10.0);
    let clears = m.ssh.is_some() && ssh_typing.is_none();
    let clear_w = if clears { fonts.measure(Face::UiMedium, small, "Clear") + 20.0 + 10.0 } else { 0.0 };
    let ssh_field = Rect::new(value_x, vy + 2.0, (value_w - port_w - clear_w).clamp(0.0, SSH_FIELD), FIELD);
    let mut after = ssh_field.right() + 10.0;
    if let Some(port) = port {
        text(s, fonts, Face::Ui, small, after, vy + 2.0, FIELD, ui.label, port);
        after += port_w;
    }
    if clears {
        let clear_right = after + clear_w - 10.0;
        button(
            s,
            look,
            fonts,
            clear_right,
            vy + 4.0,
            "Clear",
            Target::CardClear(m.id.clone()),
            format!("Clear {}'s SSH address", m.name),
            false,
        );
    }
    let shown = match ssh_typing {
        Some(t) => t.text.clone(),
        None => m.ssh.as_ref().map(|s| s.address.clone()).unwrap_or_default(),
    };
    let target = Target::CardField(m.id.clone(), CardField::Ssh);
    field(
        s,
        look,
        fonts,
        ssh_field,
        Face::Mono,
        &shown,
        "user@host",
        ssh_typing.is_some(),
        target,
        format!("SSH address for {}", m.name),
    );
    y = vy + FIELD + 4.0;
    if !p.narrow {
        y = y.max(vy + ROW);
    }
    if p.suggest {
        let hosts = w.ssh_suggestions();
        y += 4.0;
        let lead = "From your ssh config:";
        let lw = fonts.measure(Face::Ui, small, lead);
        let mut cx = value_x;
        if value_w - lw > 80.0 {
            text(s, fonts, Face::Ui, small, cx, y, CHIP, ui.label, lead.into());
            cx += lw + 8.0;
        }
        for host in hosts {
            let hw = fonts.measure(Face::Mono, small, host) + 16.0;
            if cx + hw > right {
                break;
            }
            let chip = Rect::new(cx, y, hw, CHIP);
            let target = Target::CardSuggest(host.clone());
            let fill = if look.hover.as_ref() == Some(&target) { ui.selected } else { ui.field };
            s.boxed(chip, fill, ui.divider, 1.0, 7.0);
            text(s, fonts, Face::Mono, small, chip.x + 8.0, chip.y, chip.h, ui.secondary, host.clone());
            s.hit_area(chip, target, format!("Use {host}"));
            cx += hw + 6.0;
        }
        y += CHIP + 2.0;
    }
    for (line, colour, dot) in &p.ssh_lines {
        let mut lx = value_x;
        if *dot {
            s.dot(lx + 3.0, y + LINE / 2.0, 6.0, *colour);
            lx += 12.0;
        }
        let fitted = fonts.fit(Face::Ui, small, line, (right - lx).max(0.0));
        text(s, fonts, Face::Ui, small, lx, y, LINE, *colour, fitted);
        y += LINE;
    }
    y = super::relay::draw(s, look, fonts, &p.relay, super::relay::Place { span: (left, right), card: rect, top: y });
    y += 8.0;

    // The foot: Remove… (or Leave…), or the question.
    match &p.foot {
        FootPlan::Buttons(offers, said, removing) => {
            s.rect(Rect::new(left, y, inner, 1.0), ui.divider, 0.0);
            y += 1.0 + 12.0;
            let mut end = right;
            let asks: &[(&str, Question)] = match offers {
                Foot::Remove => &[("Remove…", Question::Remove)],
                Foot::Leave => &[("Leave…", Question::Leave)],
                Foot::LeaveOrRemoveAnyway => &[("Leave…", Question::Leave), ("Remove anyway…", Question::RemoveAnyway)],
            };
            // While removing, nothing more to ask.
            let asks = if *removing { &[][..] } else { asks };
            for (label, q) in asks.iter().rev() {
                let name = match q {
                    Question::Remove => format!("Remove {}…", m.name),
                    Question::Leave => format!("Leave {}…", m.name),
                    Question::RemoveAnyway => format!("Remove {} anyway…", m.name),
                };
                let b = button(s, look, fonts, end, y, label, Target::CardAsk(m.id.clone(), *q), name, false);
                end = b.x - 8.0;
            }
            let note = match (said, removing) {
                (_, true) => Some(("Removing…".to_string(), ui.label)),
                (Some(said), false) => {
                    Some((said.text.clone(), if said.refused { ui.needs_you_text } else { ui.label }))
                }
                (None, false) => None,
            };
            if let Some((note, colour)) = note {
                let fitted = fonts.fit(Face::Ui, small, &note, (end - left - 8.0).max(0.0));
                text(s, fonts, Face::Ui, small, left, y, BUTTON, colour, fitted);
            }
        }
        FootPlan::Asking(q, lines) => {
            // The card's foot turns into the question, in the needs-you colour.
            let band = Rect::new(x + 1.0, y, width - 2.0, rect.bottom() - y - 1.0);
            s.rect(band, ui.needs_you.with_alpha(0.07), 11.0);
            s.rect(Rect::new(x + 1.0, y, width - 2.0, 1.0), ui.needs_you.with_alpha(0.35), 0.0);
            y += 12.0;
            for line in lines {
                text(s, fonts, Face::Ui, base, left, y, 20.0, ui.text, line.clone());
                y += 20.0;
            }
            y += 10.0;
            let confirm = q.confirm();
            let b =
                button(s, look, fonts, right, y, confirm, Target::CardConfirm, format!("{confirm} {}", m.name), true);
            button(s, look, fonts, b.x - 8.0, y, "Cancel", Target::CardCancel, "Cancel".into(), false);
        }
    }
}
