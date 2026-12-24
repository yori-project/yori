//! The settings tab's sections' rows: each section a card of rows
//! (`card`), a row a setting's name and what it does, its control beside
//! them or under them. Machines is drawn by `ui::machines`.

use super::card::{Card, Ctx, Row};
use super::controls::{self, CONTROL, Choices, Extent, Place, Shows, Size, Wrap, text, words};
use super::{Choice, Form};
use crate::model::layout::Rect;
use crate::model::settings::{TERMINAL_FONT_SIZES, UI_FONT_SIZES};
use crate::model::settings_width::SettingsWidth;
use crate::model::theme::Rgba;
use crate::model::ui_font::UiFont;
use crate::model::workspace::{Compared, DropdownRow, Section, SoundRow, Workspace, app_version, version_shown};
use crate::ui::scene::{Look, Scene, Target, over};
use crate::ui::text::{Face, Fonts};

/// What the settings page draws from.
#[derive(Clone, Copy)]
pub(super) struct Page<'a> {
    pub w: &'a Workspace,
    pub form: &'a Form<'a>,
    pub look: &'a Look<'a>,
    /// The pane's layout: the card's padding follows it.
    pub width: SettingsWidth,
}

/// The chosen section's rows (not Machines) in a card in `column`, from
/// its top down: where it ends.
pub(super) fn draw(s: &mut Scene, fonts: &mut Fonts, page: Page, column: Rect) -> f32 {
    let mut card = Card::begin(s, column, page.width);
    let mut c = Ctx { s: &mut *s, fonts, page };
    match page.w.settings_section {
        Section::General => general(&mut c, &mut card),
        Section::Appearance => appearance(&mut c, &mut card),
        Section::Terminal => terminal(&mut c, &mut card),
        Section::Agents => agents(&mut c, &mut card),
        Section::QuickActions => quick_actions_placeholder(&mut c, &mut card),
        Section::Machines | Section::Extensions | Section::Snippets => {
            unreachable!("drawn by the section itself")
        }
    }
    card.end(s, page)
}

fn quick_actions_placeholder(c: &mut Ctx, card: &mut Card) {
    let help = "Edit actions.toml in the config folder; the full editor lands in T5v.4.";
    card.row(c, row("Quick actions", help, ""), controls::Extent::wide(0.0));
}

/// A row of `label`, `help` and the setting `key`, its words in the
/// label colour.
fn row<'a>(label: &'a str, help: &'a str, key: &'static str) -> Row<'a> {
    Row { label, help, key, tone: None }
}

fn word(w: &str) -> Choice {
    Choice::Word(w.to_string())
}

/// This app's version and Update all,
/// then what stays when a terminal is closed, and what is reported.
fn general(c: &mut Ctx, card: &mut Card) {
    yori_row(c, card);
    let settings = c.page.form.settings;
    let help = "Comes back as a shell after a reboot. Closing it still ends it.";
    let at = card.row(c, row("Keep terminals", help, "keep_terminals"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.keep_terminals);
    let help = "To your clipboard (OSC 52). They can never read it.";
    let at = card.row(c, row("Programs may copy", help, "clipboard_writes"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.clipboard_writes);
    usage_row(c, card);
}

/// Anonymous usage reports: exactly what one holds as its words, the
/// privacy policy and the switch as its controls. It shows off while the
/// setting can't be read, as none is sent then.
fn usage_row(c: &mut Ctx, card: &mut Card) {
    let help = "Once on each day you use Yori: a random ID for this app, one for each machine you own, how many \
                sessions each machine has, and which system (macOS, Linux or Windows) and Yori version the app and \
                each machine run. Nothing else.";
    let policy = Button {
        label: "Privacy policy",
        target: Target::PrivacyPolicy,
        tip: "What is sent, why, and how long it's kept",
    };
    let extent = controls::button_and_switch_extent(pill_width(c, &policy));
    let at = card.row(c, row("Anonymous usage reports", help, "usage_reports"), extent);
    pill_button(c, controls::beside_switch(at), policy);
    controls::switch(c.s, c.page.look, at, c.page.form.settings.usage_reports.shown_on());
}

/// Yori: this app's version as its words, and "Update all": this machine
/// to the latest release, then every server, as its control.
fn yori_row(c: &mut Ctx, card: &mut Card) {
    let (w, look) = (c.page.w, c.page.look);
    let (line, colour) = version_line(w, look);
    let update = Button { label: "Update all", target: Target::UpdateAll, tip: "Update this machine and every server" };
    let shows = !w.updating_this_machine_for_all();
    let width = if shows { pill_width(c, &update) } else { 0.0 };
    let at = card.row(c, Row { tone: Some(colour), ..row("Yori", &line, "") }, Extent::wide(width));
    if shows {
        pill_button(c, at, update);
    }
}

/// What the Yori row says under its name, and in what colour: how the
/// last Update all went, that this machine runs another build, or what
/// Update all does.
fn version_line(w: &Workspace, look: &Look) -> (String, Rgba) {
    let ui = &look.theme.ui;
    let app = version_shown(app_version());
    if let Some(said) = &w.machine_settings.all_said {
        let colour = match (said.refused, w.updating_this_machine_for_all()) {
            (true, _) => ui.needs_you_text,
            (false, true) => ui.label,
            (false, false) => ui.running,
        };
        return (said.text.clone(), colour);
    }
    let runs = w.machines.local().build().filter(|_| w.compared(w.machines.local()) != Compared::Same);
    match runs {
        Some(build) => {
            (format!("This app is {app}; this machine runs {}: reopen Yori to match.", build.shown()), ui.accent)
        }
        None => (format!("This app is {app}. Update all updates this machine, then every server."), ui.label),
    }
}

/// A pill button: its words, what a click does, and its tooltip.
struct Button<'a> {
    label: &'a str,
    target: Target,
    tip: &'a str,
}

/// The size a pill button's words are.
fn pill_size(look: &Look) -> f32 {
    look.ui_size * 12.5 / 13.0
}

/// How wide `button` is.
fn pill_width(c: &mut Ctx, button: &Button) -> f32 {
    c.fonts.measure(Face::UiSemibold, pill_size(c.page.look), button.label) + 28.0
}

/// `button` right-aligned at `at`.
fn pill_button(c: &mut Ctx, at: Place, button: Button) {
    let ui = &c.page.look.theme.ui;
    let size = pill_size(c.page.look);
    let w = pill_width(c, &button);
    let r = Rect::new(at.right - w, at.y, w, CONTROL);
    let hovered = c.page.look.hover.as_ref() == Some(&button.target);
    c.s.rect(r, if hovered { ui.selected } else { over(ui.text.with_alpha(0.1), ui.pane) }, r.h / 2.0);
    let style = controls::Style { face: Face::UiSemibold, size, colour: ui.text };
    text(c.s, c.fonts, Rect::new(r.x + 14.0, r.y, w, r.h), style, button.label.into());
    c.s.hit_area(r, button.target, button.tip.to_string());
}

/// The theme (Yori's own, the system's, then the person's) and the
/// interface's font and size.
fn appearance(c: &mut Ctx, card: &mut Card) {
    let settings = c.page.form.settings;
    let help = "The window's colours. Add yours in the themes folder.";
    let mut options = words(&[("dark", "Dark"), ("light", "Light"), ("system", "System")]);
    let theirs = c.page.form.themes.iter().filter(|(id, _)| id != "dark" && id != "light");
    options.extend(theirs.map(|(id, name)| (id.clone(), name.clone(), word(id))));
    let chosen = word(&settings.theme.id());
    wrapped(c, card, row("Theme", help, "theme"), Choices { options: &options, chosen: &chosen });
    let help = "The sidebar, tabs and pane bars. Terminals keep theirs.";
    let ids: Vec<_> = UiFont::ALL.iter().map(|f| (f.id(), f.name())).collect();
    let (options, chosen) = (words(&ids), word(settings.ui_font.id()));
    choose(c, card, row("Interface font", help, "ui_font"), Choices { options: &options, chosen: &chosen });
    let help = "The sidebar, tabs and pane bars.";
    let at = card.row(c, row("Interface font size", help, "ui_font_size"), controls::stepper_extent());
    let (least, most) = UI_FONT_SIZES;
    controls::stepper(c.s, c.page.look, c.fonts, at, Size { value: settings.ui_font_size, least, most });
}

/// How terminals look and take keys.
fn terminal(c: &mut Ctx, card: &mut Card) {
    let (settings, form) = (c.page.form.settings, c.page.form);
    let help = "An installed monospace family. Enter applies it.";
    let at = card.row(c, row("Terminal font", help, ""), controls::field_extent());
    let typed = Shows { words: form.editing.unwrap_or(&settings.terminal_font), open: form.editing.is_some() };
    controls::field(c.s, c.page.look, c.fonts, at, typed);
    let at = card.row(c, row("Terminal font size", "In points.", "terminal_font_size"), controls::stepper_extent());
    let (least, most) = TERMINAL_FONT_SIZES;
    controls::stepper(c.s, c.page.look, c.fonts, at, Size { value: settings.terminal_font_size, least, most });
    let options = words(&[("block", "Block"), ("bar", "Bar"), ("underline", "Underline")]);
    let chosen = word(settings.cursor_style.as_str());
    let cursor = row("Cursor", "Until a program sets its own.", "cursor_style");
    choose(c, card, cursor, Choices { options: &options, chosen: &chosen });
    let at =
        card.row(c, row("Cursor blinks", "While you type, then it rests.", "cursor_blink"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.cursor_blink);
    let help = "On a Mac: which Option keys send Alt.";
    let options = words(&[("off", "Off"), ("left", "Left"), ("right", "Right"), ("both", "Both")]);
    let chosen = word(settings.option_as_alt.as_str());
    choose(c, card, row("Option as Alt", help, "option_as_alt"), Choices { options: &options, chosen: &chosen });
    let help = "Typing shows before its echo, on far machines or on every one.";
    let options = words(&[("remote", "Remote"), ("always", "Always"), ("off", "Off")]);
    let chosen = word(settings.local_echo.as_str());
    choose(c, card, row("Local echo", help, "local_echo"), Choices { options: &options, chosen: &chosen });
}

/// A row choosing one of `choices`, the chosen one lifted.
fn choose(c: &mut Ctx, card: &mut Card, row: Row, choices: Choices) {
    let extent = controls::segments_extent(c.page.look, c.fonts, choices.options);
    let at = card.row(c, row, extent);
    controls::segments(c.s, c.page.look, c.fonts, at, choices);
}

/// A row choosing one of `choices` over as many lines as they need: in
/// the room beside its words, or the card's width under them.
fn wrapped(c: &mut Ctx, card: &mut Card, row: Row, choices: Choices) {
    let beside = controls::wrapped_extent(c.page.look, c.fonts, choices.options, card.room());
    let room = if card.fits_beside(beside.w) { card.room() } else { card.inner() };
    let extent = controls::wrapped_extent(c.page.look, c.fonts, choices.options, room);
    let at = card.row(c, row, extent);
    controls::wrapped_segments(c.s, c.page.look, c.fonts, at, Wrap { choices, room });
}

/// The agent a pin starts, notifications,
/// sounds on or off and each sound, how
/// agents' sounds repeat, and the voice Echo reads in.
fn agents(c: &mut Ctx, card: &mut Card) {
    let (settings, form) = (c.page.form.settings, c.page.form);
    let help = "A pin's agent button, where it's installed.";
    let mut options = vec![(String::new(), "Most used".to_string(), word(""))];
    options.extend(form.agents.iter().map(|(id, name)| (id.clone(), name.clone(), word(id))));
    let chosen = word(settings.agent.as_deref().unwrap_or(""));
    wrapped(c, card, row("Favourite agent", help, "agent"), Choices { options: &options, chosen: &chosen });
    let help = "Which agents notify you and sound. Mine: those you started or drive.";
    let options = words(&[("mine", "Mine"), ("all", "All"), ("off", "Off")]);
    let chosen = word(settings.notify.as_str());
    choose(c, card, row("Notifications", help, "notify"), Choices { options: &options, chosen: &chosen });
    let help = "The bell's, and an agent's when it needs you or finishes.";
    let at = card.row(c, row("Sounds", help, "sounds"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.sounds);
    for (sound, help) in SOUND_HELP {
        dropdown(c, card, DropdownRow::Sound(sound), help);
    }
    let help = "Before you've looked at the agent again.";
    let options = words(&[("until_seen", "Once until seen"), ("every", "Every time")]);
    let chosen = word(settings.agent_sound_repeat.as_str());
    let repeat = row("Repeat agent sounds", help, "agent_sound_repeat");
    choose(c, card, repeat, Choices { options: &options, chosen: &chosen });
    if !form.voices.is_empty() {
        dropdown(c, card, DropdownRow::Voice, "The voice that reads your selection aloud.");
    }
}

/// What each sound row says it is for.
const SOUND_HELP: [(SoundRow, &str); 3] = [
    (SoundRow::Bell, "When a program rings the bell."),
    (SoundRow::NeedsYou, "When an agent asks for something, or fails."),
    (SoundRow::Finished, "When an agent's turn ends."),
];

/// `which` row's drop-down: its name and `help`, and its button showing
/// the value set, lit while its list is open.
fn dropdown(c: &mut Ctx, card: &mut Card, which: DropdownRow, help: &str) {
    let w = c.page.w;
    let open = w.win().dropdown.as_ref().is_some_and(|list| list.row == which);
    let at = card.row(c, row(which.name(), help, which.key()), controls::field_extent());
    let of = controls::Dropdown { row: which, shows: Shows { words: w.dropdown_shows(which), open } };
    controls::dropdown(c.s, c.page.look, c.fonts, at, of);
}
