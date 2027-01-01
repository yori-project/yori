use super::super::tests::{T, connected_one};
use super::*;
use crate::model::commands::Command;
use crate::model::workspace::Section;

const BELL: DropdownRow = DropdownRow::Sound(SoundRow::Bell);
const NEEDS_YOU: DropdownRow = DropdownRow::Sound(SoundRow::NeedsYou);

/// One terminal, then the settings tab shown on Agents & sounds, the
/// system sounds `sounds` and each sound row's setting from `settings`.
fn agents_and_sounds(sounds: &[&str], settings: &str) -> T {
    let (mut w, _) = connected_one();
    w.set_system_sounds(sounds.iter().map(|s| s.to_string()).collect());
    w.sounds.choices.follow(&Settings::parse(settings).0);
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(Section::Agents);
    w
}

fn names(choices: &Choices<'_>) -> Vec<String> {
    choices.iter().map(|(_, name)| name.in_english()).collect()
}

fn open(w: &T) -> Option<(DropdownRow, usize, usize)> {
    w.win().dropdown.as_ref().map(|list| (list.row, list.selected, list.top))
}

#[test]
fn a_sound_list_offers_off_then_the_system_sounds_sorted_once_then_the_one_set() {
    let found = ["Ping", "glass", "Blow", "Ping", "off", "Glass", "Basso", "glass"];
    let w = agents_and_sounds(&found, "bell_sound = \"Ping\"\n");
    let listed = ["Basso", "Blow", "Glass", "glass", "Ping"];
    assert_eq!(w.system_sounds(), listed, "sorted by letter, each once, never off");
    for row in SoundRow::ALL {
        let choices = w.dropdown_choices(DropdownRow::Sound(row));
        assert_eq!(names(&choices)[..6], ["Off", "Basso", "Blow", "Glass", "glass", "Ping"], "{row:?}");
        assert_eq!(choices.get(0).map(|(id, name)| (id, name.in_english())), Some(("off", "Off".to_string())));
        assert_eq!(choices.get(choices.count()), None);
    }
    assert_eq!(w.dropdown_choices(BELL).count(), 6, "the one set is among them");
    assert_eq!(w.dropdown_shows(BELL).in_english(), "Ping");
    // A name set by hand that isn't installed shows last, picked; off shows Off.
    let w = agents_and_sounds(&["Ping"], "needs_you_sound = \"Gone\"\nfinished_sound = \"off\"\n");
    assert_eq!(names(&w.dropdown_choices(NEEDS_YOU)), ["Off", "Ping", "Gone"]);
    assert_eq!(w.dropdown_shows(NEEDS_YOU).in_english(), "Gone");
    assert_eq!(w.dropdown_set(DropdownRow::Sound(SoundRow::Finished)), "off");
    assert_eq!(w.dropdown_shows(DropdownRow::Sound(SoundRow::Finished)).in_english(), "Off");
    // Whatever the Sounds switch says, the row shows what it has set.
    let w = agents_and_sounds(&[], "sounds = false\nbell_sound = \"Glass\"\n");
    assert_eq!(names(&w.dropdown_choices(BELL)), ["Off", "Glass"]);
    assert_eq!(w.dropdown_shows(BELL).in_english(), "Glass");
}

#[test]
fn one_list_is_open_at_a_time_and_its_own_button_closes_it() {
    let mut w = agents_and_sounds(&["Blow", "Glass"], "bell_sound = \"Glass\"\nneeds_you_sound = \"Blow\"\n");
    let pane = w.layout.tabs()[0].stored_focus();
    w.open_pane_menu(pane, (10.0, 10.0), None);
    w.toggle_dropdown(BELL);
    assert_eq!(open(&w), Some((BELL, 2, 0)), "on the sound set");
    assert!(w.win().pane_menu.is_none(), "the pane menu closes");
    // Another row's button: its list in place of the open one, in one click.
    w.toggle_dropdown(NEEDS_YOU);
    assert_eq!(open(&w), Some((NEEDS_YOU, 1, 0)));
    w.toggle_dropdown(NEEDS_YOU);
    assert_eq!(open(&w), None);
}

#[test]
fn a_sound_list_steps_scrolls_and_picks() {
    let sounds: Vec<String> = (0..30).map(|i| format!("Sound {i:02}")).collect();
    let refs: Vec<&str> = sounds.iter().map(String::as_str).collect();
    let mut w = agents_and_sounds(&refs, "needs_you_sound = \"Sound 25\"\n");
    w.toggle_dropdown(NEEDS_YOU);
    let (_, selected, top) = open(&w).unwrap();
    assert_eq!(selected, 26, "Off is the first row");
    assert!(top <= 26 && 26 < top + DROPDOWN_ROWS, "scrolled so it shows: {top}");
    for _ in 0..40 {
        w.dropdown_step(1);
    }
    assert_eq!(open(&w), Some((NEEDS_YOU, 30, 31 - DROPDOWN_ROWS)), "held at the end, in view");
    for _ in 0..40 {
        w.dropdown_step(-1);
    }
    assert_eq!(open(&w), Some((NEEDS_YOU, 0, 0)));
    w.dropdown_scroll(100);
    assert_eq!(open(&w).unwrap().2, 31 - DROPDOWN_ROWS);
    w.dropdown_scroll(-100);
    assert_eq!(open(&w).unwrap().2, 0);
    assert_eq!(w.dropdown_json()["rows"], DROPDOWN_ROWS);
    assert_eq!(w.dropdown_json()["row"], "needs_you_sound");
    // Enter picks the selected row (Off); a click picks the row clicked.
    assert_eq!(w.dropdown_pick(None), Some((NEEDS_YOU, "off".into())));
    assert_eq!(open(&w), None);
    w.toggle_dropdown(NEEDS_YOU);
    assert_eq!(w.dropdown_pick(Some(4)), Some((NEEDS_YOU, "Sound 03".into())));
    assert!(w.dropdown_json().is_null());
}

#[test]
fn a_sound_picked_plays_once_and_off_plays_nothing() {
    let mut w = agents_and_sounds(&["Blow", "Glass"], "sounds = false\nbell_sound = \"Glass\"\n");
    for (index, played) in [(2, 1), (2, 2), (1, 3), (0, 3)] {
        w.toggle_dropdown(BELL);
        let (row, value) = w.dropdown_pick(Some(index)).unwrap();
        w.preview_choice(row.key(), &value);
        assert_eq!(w.sounds.played, played, "picking {value}, picked already or not, the switch off");
    }
    assert_eq!(w.sounds.last.as_deref(), Some("Blow"));
}

#[test]
fn a_list_closes_once_its_window_shows_another_tab_and_stays_open_on_another_section() {
    let mut w = agents_and_sounds(&["Glass"], "");
    w.toggle_dropdown(BELL);
    w.close_hidden_dropdowns();
    assert!(open(&w).is_some(), "shown: it stays");
    // Another section shown: it stays open, its row out of view (the
    // owner: "Keep it open").
    w.show_section(Section::General);
    w.close_hidden_dropdowns();
    assert_eq!(open(&w).map(|(row, _, _)| row), Some(BELL), "kept open on another section");
    // Another tab shown.
    w.run(Command::SelectTab(1), &[]).unwrap();
    w.close_hidden_dropdowns();
    assert_eq!(open(&w), None);
    // The settings tab closed.
    w.run(Command::Settings, &[]).unwrap();
    w.toggle_dropdown(BELL);
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.settings_tab.is_none());
    w.close_hidden_dropdowns();
    assert_eq!(open(&w), None);
}

#[test]
fn opening_a_list_closes_the_new_tab_menu() {
    let mut w = agents_and_sounds(&["Glass"], "");
    w.run(Command::NewTabMenu, &[]).unwrap();
    assert!(w.win().new_tab_menu.is_some());
    w.toggle_dropdown(BELL);
    assert!(w.win().new_tab_menu.is_none());
    assert!(open(&w).is_some());
}

#[test]
fn enter_on_a_scrolled_list_picks_the_sound_the_keys_are_on() {
    let sounds: Vec<String> = (0..30).map(|i| format!("Sound {i:02}")).collect();
    let refs: Vec<&str> = sounds.iter().map(String::as_str).collect();
    let mut w = agents_and_sounds(&refs, "bell_sound = \"off\"\n");
    w.toggle_dropdown(BELL);
    for _ in 0..17 {
        w.dropdown_step(1);
    }
    assert_eq!(open(&w), Some((BELL, 17, 17 + 1 - DROPDOWN_ROWS)), "scrolled to keep it in view");
    assert_eq!(w.dropdown_pick(None), Some((BELL, "Sound 16".into())));
    // A click on a row of a list scrolled by the wheel: rows go by their
    // place in the whole list.
    w.toggle_dropdown(BELL);
    w.dropdown_scroll(12);
    assert_eq!(open(&w).map(|(_, _, top)| top), Some(12));
    assert_eq!(w.dropdown_pick(Some(12 + 3)), Some((BELL, "Sound 14".into())));
}

#[test]
fn appearance_lists_layouts_and_picks_only_for_this_window() {
    use crate::model::workspace::layouts::tests::hear;
    let (mut w, _) = connected_one();
    let first = w.layout.current();
    w.run(Command::NewWindow, &[]).unwrap();
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(Section::Appearance);
    let files = [("vapor", r#"{"format":1,"root":{"type":"panes"}}"#)];
    hear(&mut w, &files);
    let row = DropdownRow::Layout;
    assert_eq!(row.name().in_english(), "Layout");
    assert_eq!(
        names(&w.dropdown_choices(row)),
        ["Yori", "Focus", "Agents", "Scene", "Zen Cockpit", "Command Deck", "Glass", "vapor"]
    );
    assert_eq!(w.dropdown_shows(row).in_english(), "Yori");
    w.toggle_dropdown(row);
    assert_eq!(w.dropdown_json()["row"], "layout");
    let custom = w.layout_names().position(|name| name == "vapor").unwrap();
    let (picked, name) = w.dropdown_pick(Some(custom)).unwrap();
    assert_eq!((picked, name.as_str()), (row, "vapor"));
    w.switch_layout(&name).unwrap();
    hear(&mut w, &files);
    assert_eq!(w.dropdown_set(row), "vapor");
    w.toggle_dropdown(row);
    assert_eq!(open(&w), Some((row, custom, 0)));
    w.enter(first);
    assert_eq!(w.dropdown_set(row), "yori");
}

#[test]
fn changing_the_layout_folders_invalidates_both_click_and_enter() {
    use crate::model::workspace::layouts::tests::hear;
    let (mut w, _) = connected_one();
    w.run(Command::Settings, &[]).unwrap();
    w.show_section(Section::Appearance);
    let custom = w.layout_names().count();
    for index in [Some(custom), None] {
        hear(&mut w, &[("vapor", "")]);
        w.toggle_dropdown(DropdownRow::Layout);
        w.dropdown_step(custom as isize);
        hear(&mut w, &[("other", "")]);
        assert_eq!(w.dropdown_pick(index), None);
        assert_eq!(open(&w), None);
        assert_eq!(w.win().layout.showing(), "yori");
    }
}

#[test]
fn the_layout_list_closes_when_a_terminal_replaces_settings() {
    let mut w = agents_and_sounds(&[], "");
    w.show_section(Section::Layouts);
    w.toggle_dropdown(DropdownRow::Layout);
    w.run(Command::SelectTab(1), &[]).unwrap();
    assert!(w.has_settings(w.layout.current()));
    w.close_hidden_dropdowns();
    assert_eq!(open(&w), None);
}

#[test]
fn layout_list_survives_another_group_taking_focus() {
    let mut w = agents_and_sounds(&[], "");
    w.show_section(Section::Layouts);
    crate::model::workspace::layouts::tests::show(
        &mut w,
        r#"{"format":1,"root":{"type":"row","children":[{"type":"panes"},{"type":"panes","id":"other"}]}}"#,
    );
    w.toggle_dropdown(DropdownRow::Layout);
    w.focus_group(&"other".into());
    w.run(Command::NewTab, &[]).unwrap();
    assert_ne!(w.layout.stored_focus(), w.settings_tab);
    assert!(w.placement().shown(w.settings_tab.unwrap()).is_some());
    w.close_hidden_dropdowns();
    assert_eq!(w.dropdown_json()["row"], "layout");
}

#[test]
fn the_browsing_bar_keeps_its_list_in_its_own_window() {
    let mut w = agents_and_sounds(&[], "");
    let owner = w.layout.current();
    let other = w.new_window().unwrap();
    w.enter(owner);
    w.show_section(Section::Layouts);
    w.switch_layout("agents").unwrap();
    assert!(w.layout_overlay());
    w.toggle_dropdown(DropdownRow::Layout);
    w.enter(other);
    w.close_hidden_dropdowns();
    w.enter(owner);
    assert_eq!(w.dropdown_json()["row"], "layout");
}

#[test]
fn switching_outside_layouts_never_opens_an_editor() {
    let mut w = agents_and_sounds(&[], "");
    w.show_section(Section::Appearance);
    for (name, _) in crate::model::layouts::built_ins() {
        w.run(Command::SwitchLayout, &[name.into()]).unwrap();
        assert!(!w.layout_overlay() && !w.layouts.copies.editor.live);
    }
}
