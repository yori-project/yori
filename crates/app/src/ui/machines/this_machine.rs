//! This machine's own card in the Machines section: read-only, its name and
//! its fingerprint, then the version it runs and its relay.

use super::default_folder::{default_folder_plan, draw_default_folder, RowBand};
use super::home_relay::{draw_home_relay, home_relay_plan};
use super::sandbox::{draw_sandbox_section, sandbox_section_height};
use super::setup::{draw_setup, setup_plan, SetupArea};
use super::version::{draw_version, version_plan};
use super::{button, text, Ink, LABEL, LINE, PAD, ROW, WIDE};
use crate::language::messages::words;
use crate::language::messages::{commands, machines, sharing};
use crate::language::{Shown, Theirs};
use crate::model::layout::Rect;
use crate::model::machines::Reach;
use crate::model::workspace::{grouped, Workspace};
use crate::ui::scene::{over, Look, Scene, Target};
use crate::ui::text::{Face, Fonts};

/// This machine's card's height at `width`.
pub(super) fn this_height(w: &Workspace, look: &Look, fonts: &mut Fonts, width: f32) -> f32 {
    let inner = width - 2.0 * PAD;
    let narrow = inner < WIDE;
    if w.machines.remote_only {
        return PAD + LINE + 26.0 + 8.0 + if narrow { LINE } else { 0.0 } + ROW + 4.0 + LINE + PAD;
    }
    let m = w.machines.local();
    let version = version_plan(w, look, fonts, m, inner);
    let home_relay = home_relay_plan(w, look, fonts, m, inner);
    let default_folder = default_folder_plan(w, look, fonts, m, inner);
    let setup = setup_plan(w, look, m, inner);
    let sandbox_h = sandbox_section_height(w, look, fonts, inner);
    PAD + LINE
        + 26.0
        + 8.0
        + if narrow { LINE } else { 0.0 }
        + ROW
        + 4.0
        + 2.0 * LINE
        + 10.0
        + 1.0
        + 8.0
        + version.height
        + home_relay.map_or(0.0, |relay| relay.height)
        + default_folder.map_or(0.0, |folder| folder.height)
        + setup.height
        + sandbox_h
        + PAD
        - 8.0
}

/// This machine's card: read-only, its name and fingerprint; and the
/// version it runs, which it can be updated from.
pub(super) fn this_machine(
    s: &mut Scene,
    w: &Workspace,
    look: &Look,
    fonts: &mut Fonts,
    x: f32,
    y: f32,
    width: f32,
) -> f32 {
    let ui = &look.theme.ui;
    let base = look.ui_size;
    let small = base * 12.0 / 13.0;
    let m = w.machines.local();
    let inner = width - 2.0 * PAD;
    let narrow = inner < WIDE;
    let height = this_height(w, look, fonts, width);
    let rect = Rect::new(x, y, width, height);
    s.rect(rect, over(ui.text.with_alpha(0.035), ui.pane), 14.0);
    let left = x + PAD;
    let right = x + width - PAD;
    let mut y = y + PAD;
    let heading = if w.machines.remote_only { machines::this_device() } else { machines::this() };
    text(s, fonts, Face::UiMedium, small, left, y, LINE, ui.label, look.show(heading));
    y += LINE;
    crate::ui::sidebar::state_dot(s, look, left + 3.5, y + 13.0, &Reach::Local);
    let name = fonts.fit(Face::UiSemibold, base * 15.0 / 13.0, &m.name, (inner - 96.0).max(0.0));
    text(s, fonts, Face::UiSemibold, base * 15.0 / 13.0, left + 16.0, y, 26.0, ui.text, look.show(Theirs::name(name)));
    let words = look.show(if w.machines.remote_only { machines::remote_only() } else { machines::local() });
    let ww = fonts.measure(Face::Ui, small, words.text());
    text(s, fonts, Face::Ui, small, right - ww, y, 26.0, ui.label, words);
    y += 26.0 + 8.0;
    let value_x = if narrow { left } else { left + LABEL };
    let label = look.show(machines::fingerprint());
    text(s, fonts, Face::Ui, small, left, y, if narrow { LINE } else { ROW }, ui.label, label);
    if narrow {
        y += LINE;
    }
    let copy = button(
        s,
        look,
        fonts,
        right,
        y + 1.0,
        look.show(commands::copy()),
        Target::CardCopy(m.id.clone()),
        look.show(machines::copy_fingerprint(words::this_machine())),
        false,
    );
    let fp = fonts.fit(Face::Mono, small, &grouped(&m.id), (copy.x - value_x - 8.0).max(0.0));
    text(s, fonts, Face::Mono, small, value_x, y, ROW, ui.text, look.show(Theirs::id(fp)));
    if w.machine_settings.cards.get(&m.id).is_some_and(|c| c.copied) {
        let copied = look.show(sharing::copied());
        let cw = fonts.measure(Face::Ui, small, copied.text());
        text(s, fonts, Face::Ui, small, copy.x - cw - 8.0, y, ROW, ui.running, copied);
    }
    y += ROW + 4.0;
    this_machine_footer(Ink { s, w, look, fonts }, left, right, y);
    height
}

/// The note and settings rows at the foot of this machine's card (remote-only
/// devices show a brief description instead of local daemon settings).
fn this_machine_footer(ink: Ink, left: f32, right: f32, mut y: f32) {
    let Ink { s, w, look, fonts } = ink;
    let ui = &look.theme.ui;
    let small = look.ui_size * 12.0 / 13.0;
    if w.machines.remote_only {
        let words = look.show(machines::connects_directly());
        text(s, fonts, Face::Ui, small, left, y, LINE, ui.muted, words);
        return;
    }
    text(s, fonts, Face::Ui, small, left, y, LINE, ui.muted, look.show(machines::called_this()));
    y += LINE;
    // The setting and the file in the terminal's face, wherever the
    // language puts them.
    let (setting, file) = ("name", "config.toml");
    let words = look.show(machines::name_in_file(Theirs::code(setting), Theirs::path(file)));
    let mut lx = left;
    for (part, code) in code_apart(&words) {
        let (face, size, colour) =
            if code { (Face::Mono, small * 0.95, ui.secondary) } else { (Face::Ui, small, ui.muted) };
        let width = fonts.measure(face, size, part.text());
        text(s, fonts, face, size, lx, y, LINE, colour, part);
        lx += width;
    }
    y += LINE + 10.0;
    this_settings(Ink { s, w, look, fonts }, (left, right), y);
}

/// `words` in parts, each with whether it is one of the values in them.
fn code_apart(words: &Shown) -> Vec<(Shown, bool)> {
    let mut parts: Vec<(String, bool)> = Vec::new();
    let mut from = 0;
    for value in words.values() {
        parts.push((words.text()[from..value.start].to_string(), false));
        from = value.end;
        parts.push((words.text()[value].to_string(), true));
    }
    parts.push((words.text()[from..].to_string(), false));
    let shown = words.split(parts.iter().map(|(part, _)| part.clone()).collect());
    shown.into_iter().zip(parts).map(|(part, (_, code))| (part, code)).collect()
}

/// The version and relay rows at the foot of this machine's card.
fn this_settings(ink: Ink, (left, right): (f32, f32), mut y: f32) {
    let Ink { s, w, look, fonts } = ink;
    let inner = right - left;
    let m = w.machines.local();
    let version = version_plan(w, look, fonts, m, inner);
    let home_relay = home_relay_plan(w, look, fonts, m, inner);
    let default_folder = default_folder_plan(w, look, fonts, m, inner);
    let setup = setup_plan(w, look, m, inner);
    s.rect(Rect::new(left, y, inner, 1.0), look.theme.ui.divider, 0.0);
    y += 1.0 + 8.0;
    let y = draw_version(s, w, look, fonts, &version, m, left, right, y);
    let y = draw_home_relay(Ink { s, w, look, fonts }, home_relay.as_ref(), m, (left, right), y);
    let y = draw_default_folder(Ink { s, w, look, fonts }, default_folder.as_ref(), m, RowBand { left, right, y });
    let y = draw_setup(Ink { s, w, look, fonts }, &setup, SetupArea { left, right, y });
    draw_sandbox_section(Ink { s, w, look, fonts }, (left, right), y);
}
