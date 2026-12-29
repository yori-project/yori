//! The settings tab's sections' rows: each section a card of rows
//! (`card`), a row a setting's name and what it does, its control beside
//! them or under them. Machines is drawn by `ui::machines`.

use super::card::{Card, Ctx, Row};
use super::controls::{self, CONTROL, Choices, Extent, Place, Shows, Size, Wrap, text, words};
use super::{Choice, Form};
use crate::language::messages::{commands, settings};
use crate::language::{Message, Said, Shown, Theirs};
use crate::model::commands::Command;
use crate::model::layout::Rect;
use crate::model::settings::{TERMINAL_FONT_SIZES, UI_FONT_SIZES};
use crate::model::settings_width::SettingsWidth;
use crate::model::theme::Rgba;
use crate::model::ui_font::UiFont;
use crate::model::workspace::{Compared, DropdownRow, Section, SoundRow, Workspace, app_version, version_shown};
use crate::ui::scene::{Look, Scene, Target, globe, over};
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
        Section::Machines | Section::Extensions | Section::Snippets | Section::QuickActions => {
            unreachable!("drawn by the section itself")
        }
    }
    card.end(s, page)
}

/// A row of `label`, `help` and the setting `key`, its words in the
/// label colour.
fn row(label: impl Into<Said>, help: impl Into<Said>, key: &'static str) -> Row {
    Row { label: label.into(), help: help.into(), key, tone: None, icon: None }
}

fn word(w: &str) -> Choice {
    Choice::Word(w.to_string())
}

/// The language, first so that someone who can't read the rest finds it,
/// this app's version and Update all, then what stays when a terminal is closed, and what is reported.
fn general(c: &mut Ctx, card: &mut Card) {
    language_row(c, card);
    language_file_row(c, card);
    yori_row(c, card);
    command_setup_row(c, card);
    let settings = c.page.form.settings;
    let help = settings::keep_terminals_help();
    let at = card.row(c, row(settings::keep_terminals(), help, "keep_terminals"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.keep_terminals);
    let help = settings::programs_copy_help();
    let at = card.row(c, row(settings::programs_copy(), help, "clipboard_writes"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.clipboard_writes);
    let options = words([("yori", settings::open_links_yori()), ("system", settings::choice_system())]);
    let chosen = word(settings.open_links_in.as_str());
    choose(
        c,
        card,
        row(settings::open_links_in(), settings::open_links_in_help(), "open_links_in"),
        Choices { options: &options, chosen: &chosen },
    );
    let mode_options = words([("tree", settings::folder_mode_tree()), ("browse", settings::folder_mode_browse())]);
    let mode_chosen = word(settings.folder_mode.as_str());
    choose(
        c,
        card,
        row(settings::folder_mode(), settings::folder_mode_help(), "folder_mode"),
        Choices { options: &mode_options, chosen: &mode_chosen },
    );
    usage_row(c, card);
}

/// Settings → General: the `command` step (`yori` in other terminal apps),
/// offered only when this machine's daemon lists it (`asks = false`).
fn command_setup_row(c: &mut Ctx, card: &mut Card) {
    use crate::language::messages::setup;
    use crate::model::setup::{Hit, StepAction};
    use yori_client::setup::{Reason, Standing};

    let w = c.page.w;
    let local = w.machines.local_id().clone();
    let Some(step) = w.machine_settings.setup.steps(&local).iter().find(|s| s.id == "command") else {
        return;
    };
    let look = c.page.look;
    let path_hint = step.items.iter().flat_map(|i| &i.problems).find_map(|p| match &p.reason {
        Reason::AddToPath(line) => Some(setup::add_to_path(Theirs::code(line))),
        _ => None,
    });
    let help: Said = path_hint.map_or_else(|| setup::command_help().into(), Into::into);
    let (btn_label, action) = match step.standing {
        Standing::SetUp { .. } => (look.show(setup::remove()), Some(StepAction::Remove)),
        Standing::Failed => (look.show(setup::retry()), Some(StepAction::Retry)),
        Standing::Working => (look.show(setup::working()), None),
        _ => (look.show(setup::set_up()), Some(StepAction::SetUp)),
    };
    let Some(action) = action else {
        card.row(c, row(setup::command_title(), help, ""), Extent::wide(0.0));
        return;
    };
    let hit = Hit::StepAction { machine: local, step: step.id.clone(), action };
    let button = Button { label: btn_label.clone(), target: Target::Setup(hit), tip: btn_label };
    let extent = Extent::wide(pill_width(c, &button));
    let at = card.row(c, row(setup::command_title(), help, ""), extent);
    pill_button(c, at, button);
}

/// The language Yori's words are in, with a globe: the one chosen stays
/// chosen while it waits for a font.
fn language_row(c: &mut Ctx, card: &mut Card) {
    let w = c.page.w;
    let options: Vec<_> =
        w.languages.offers().iter().map(|offer| (offer.label().into(), word(&offer.tag.to_string()))).collect();
    let chosen = word(&w.language_chosen().to_string());
    let language = Row { icon: Some(globe), ..row(settings::language(), settings::language_help(), "language") };
    wrapped(c, card, language, Choices { options: &options, chosen: &chosen });
}

/// The file that changes the chosen language's words, opened to be edited.
fn language_file_row(c: &mut Ctx, card: &mut Card) {
    let look = c.page.look;
    let edit = Button {
        label: look.show(settings::edit()),
        target: Target::EditLanguageFile,
        tip: look.show(Command::EditLanguageFile.title()),
    };
    let extent = Extent::wide(pill_width(c, &edit));
    let at = card.row(c, row(settings::language_file(), settings::language_file_help(), ""), extent);
    pill_button(c, at, edit);
}

/// Anonymous usage reports: exactly what one holds as its words, the
/// privacy policy and the switch as its controls. It shows off while the
/// setting can't be read, as none is sent then.
fn usage_row(c: &mut Ctx, card: &mut Card) {
    let look = c.page.look;
    let policy = Button {
        label: look.show(settings::privacy_policy()),
        target: Target::PrivacyPolicy,
        tip: look.show(settings::privacy_policy_tip()),
    };
    let extent = controls::button_and_switch_extent(pill_width(c, &policy));
    let at = card.row(c, row(settings::usage_reports(), settings::usage_reports_help(), "usage_reports"), extent);
    pill_button(c, controls::beside_switch(at.clone()), policy);
    controls::switch(c.s, look, at, c.page.form.settings.usage_reports.shown_on());
}

/// Yori: this app's version as its words, and "Update all": this machine
/// to the latest release, then every server, as its control.
fn yori_row(c: &mut Ctx, card: &mut Card) {
    let (w, look) = (c.page.w, c.page.look);
    let (line, colour) = version_line(w, look);
    let update = Button {
        label: look.show(settings::update_all()),
        target: Target::UpdateAll,
        tip: look.show(Command::UpdateAll.title()),
    };
    let shows = !w.updating_this_machine_for_all();
    let width = if shows { pill_width(c, &update) } else { 0.0 };
    let at = card.row(c, Row { tone: Some(colour), ..row(Theirs::app_name(), line, "") }, Extent::wide(width));
    if shows {
        pill_button(c, at, update);
    }
}

/// What the Yori row says under its name, and in what colour: how the
/// last Update all went, that this machine runs another build, or what
/// Update all does.
fn version_line(w: &Workspace, look: &Look) -> (Said, Rgba) {
    let ui = &look.theme.ui;
    let app = Theirs::release(version_shown(app_version()));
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
        Some(build) => (settings::runs_another(app, Theirs::release(build.shown())).into(), ui.accent),
        None => (settings::this_app(app).into(), ui.label),
    }
}

/// A pill button: its words, what a click does, and its tooltip.
struct Button {
    label: Shown,
    target: Target,
    tip: Shown,
}

/// The size a pill button's words are.
fn pill_size(look: &Look) -> f32 {
    look.ui_size * 12.5 / 13.0
}

/// How wide `button` is.
fn pill_width(c: &mut Ctx, button: &Button) -> f32 {
    c.fonts.measure(Face::UiSemibold, pill_size(c.page.look), button.label.text()) + 28.0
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
    text(c.s, c.fonts, Rect::new(r.x + 14.0, r.y, w, r.h), style, button.label);
    c.s.hit_area(r, button.target, button.tip);
}

/// The theme (Yori's own, the system's, then the person's) and the
/// interface's font and size.
fn appearance(c: &mut Ctx, card: &mut Card) {
    let settings = c.page.form.settings;
    let help = settings::theme_help();
    let mut options = words([
        ("dark", settings::theme_dark()),
        ("light", settings::theme_light()),
        ("system", settings::choice_system()),
    ]);
    let theirs = c.page.form.themes.iter().filter(|(id, _)| id != "dark" && id != "light");
    options.extend(theirs.map(|(id, name)| (Theirs::name(name).into(), word(id))));
    let chosen = word(&settings.theme.id());
    wrapped(c, card, row(settings::theme(), help, "theme"), Choices { options: &options, chosen: &chosen });
    let help = settings::ui_font_help();
    let options: Vec<_> = UiFont::ALL.iter().map(|f| (Theirs::name(f.name()).into(), word(f.id()))).collect();
    let chosen = word(settings.ui_font.id());
    choose(c, card, row(settings::ui_font(), help, "ui_font"), Choices { options: &options, chosen: &chosen });
    let help = settings::ui_font_size_help();
    let at = card.row(c, row(settings::ui_font_size(), help, "ui_font_size"), controls::stepper_extent());
    let (least, most) = UI_FONT_SIZES;
    controls::stepper(c.s, c.page.look, c.fonts, at, Size { value: settings.ui_font_size, least, most });
}

/// How terminals look and take keys.
fn terminal(c: &mut Ctx, card: &mut Card) {
    let (settings, form) = (c.page.form.settings, c.page.form);
    let help = settings::terminal_font_help();
    let at = card.row(c, row(settings::terminal_font(), help, ""), controls::field_extent());
    let family = match form.editing {
        Some(typed) => Theirs::typed(typed),
        None => Theirs::name(&settings.terminal_font),
    };
    let typed = Shows { words: &family.into(), open: form.editing.is_some() };
    controls::field(c.s, c.page.look, c.fonts, at, typed);
    let at = card.row(
        c,
        row(settings::terminal_font_size(), settings::terminal_font_size_help(), "terminal_font_size"),
        controls::stepper_extent(),
    );
    let (least, most) = TERMINAL_FONT_SIZES;
    controls::stepper(c.s, c.page.look, c.fonts, at, Size { value: settings.terminal_font_size, least, most });
    let options = words([
        ("block", settings::cursor_block()),
        ("bar", settings::cursor_bar()),
        ("underline", settings::cursor_underline()),
    ]);
    let chosen = word(settings.cursor_style.as_str());
    let cursor = row(settings::cursor(), settings::cursor_help(), "cursor_style");
    choose(c, card, cursor, Choices { options: &options, chosen: &chosen });
    let at = card.row(
        c,
        row(settings::cursor_blinks(), settings::cursor_blinks_help(), "cursor_blink"),
        controls::switch_extent(),
    );
    controls::switch(c.s, c.page.look, at, settings.cursor_blink);
    let help = settings::option_as_alt_help();
    let options = words([
        ("off", settings::choice_off()),
        ("left", settings::option_left()),
        ("right", settings::option_right()),
        ("both", settings::option_both()),
    ]);
    let chosen = word(settings.option_as_alt.as_str());
    choose(
        c,
        card,
        row(settings::option_as_alt(), help, "option_as_alt"),
        Choices { options: &options, chosen: &chosen },
    );
    let help = settings::local_echo_help();
    let options = words([
        ("remote", settings::echo_remote()),
        ("always", settings::echo_always()),
        ("off", settings::choice_off()),
    ]);
    let chosen = word(settings.local_echo.as_str());
    choose(c, card, row(settings::local_echo(), help, "local_echo"), Choices { options: &options, chosen: &chosen });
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
    let help = settings::favourite_agent_help();
    let mut options = vec![(settings::most_used().into(), word(""))];
    options.extend(form.agents.iter().map(|(id, name)| (Theirs::name(name).into(), word(id))));
    let chosen = word(settings.agent.as_deref().unwrap_or(""));
    wrapped(c, card, row(commands::favourite_agent(), help, "agent"), Choices { options: &options, chosen: &chosen });
    let help = settings::notifications_help();
    let options =
        words([("mine", settings::notify_mine()), ("all", settings::notify_all()), ("off", settings::choice_off())]);
    let chosen = word(settings.notify.as_str());
    choose(c, card, row(settings::notifications(), help, "notify"), Choices { options: &options, chosen: &chosen });
    let help = settings::sounds_help();
    let at = card.row(c, row(settings::sounds(), help, "sounds"), controls::switch_extent());
    controls::switch(c.s, c.page.look, at, settings.sounds);
    for sound in SoundRow::ALL {
        dropdown(c, card, DropdownRow::Sound(sound), sound_help(sound));
    }
    let help = settings::repeat_sounds_help();
    let options = words([("until_seen", settings::repeat_until_seen()), ("every", settings::repeat_every())]);
    let chosen = word(settings.agent_sound_repeat.as_str());
    let repeat = row(settings::repeat_sounds(), help, "agent_sound_repeat");
    choose(c, card, repeat, Choices { options: &options, chosen: &chosen });
    if !form.voices.is_empty() {
        dropdown(c, card, DropdownRow::Voice, settings::voice_help());
    }
    mic_settings_rows(c, card);
}

/// Microphone input device selector, opt-in local level meter test, and OS
/// permission guidance (M10i T10i.6).
fn mic_settings_rows(c: &mut Ctx, card: &mut Card) {
    dropdown(c, card, DropdownRow::MicDevice, settings::mic_device_help());
    let (w, look) = (c.page.w, c.page.look);
    let testing = w.mic.testing_meter;
    let label = look.show(if testing { settings::mic_test_stop() } else { settings::mic_test() });
    let btn = Button { tip: label.clone(), label, target: Target::Mic(crate::model::mic::MicHit::SettingsTest) };
    let meter_w = if testing { 72.0 } else { 0.0 };
    let btn_w = pill_width(c, &btn);
    let help: Said = if matches!(w.mic.error, Some(crate::model::mic::MicError::PermissionNeeded)) {
        settings::mic_permission_help().into()
    } else {
        settings::mic_test_help().into()
    };
    let at = card.row(c, row(settings::mic_test(), help, ""), Extent::wide(btn_w + meter_w));
    if testing {
        let bar_x = at.right - btn_w - meter_w + 6.0;
        let bar_w = meter_w - 16.0;
        let bar_y = at.y + (CONTROL - 8.0) / 2.0;
        let ui = &look.theme.ui;
        c.s.rect(Rect::new(bar_x, bar_y, bar_w, 8.0), over(ui.text.with_alpha(0.12), ui.pane), 4.0);
        let fill_w = (bar_w * (w.mic.level * 2.5).clamp(0.0, 1.0)).max(2.0);
        c.s.rect(Rect::new(bar_x, bar_y, fill_w, 8.0), ui.accent, 4.0);
    }
    pill_button(c, at, btn);
}

/// What sound row `row` says it is for.
fn sound_help(row: SoundRow) -> Message {
    match row {
        SoundRow::Bell => settings::bell_sound_help(),
        SoundRow::NeedsYou => settings::needs_you_sound_help(),
        SoundRow::Finished => settings::finished_sound_help(),
    }
}

/// `which` row's drop-down: its name and `help`, and its button showing
/// the value set, lit while its list is open.
fn dropdown(c: &mut Ctx, card: &mut Card, which: DropdownRow, help: Message) {
    let w = c.page.w;
    let open = w.win().dropdown.as_ref().is_some_and(|list| list.row == which);
    let at = card.row(c, row(which.name(), help, which.key()), controls::field_extent());
    let of = controls::Dropdown { row: which, shows: Shows { words: &w.dropdown_shows(which), open } };
    controls::dropdown(c.s, c.page.look, c.fonts, at, of);
}
