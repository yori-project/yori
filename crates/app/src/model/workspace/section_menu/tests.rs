use super::super::tests::{T, connected};
use super::*;
use crate::model::commands::Command;

/// Connected, the settings tab shown in a pane `width` wide.
fn settings_at(width: f32) -> T {
    let mut w = connected(None, vec![]);
    widen(&mut w, width);
    w.run(Command::Settings, &[]).unwrap();
    w
}

/// The panes' area made `width` wide.
fn widen(w: &mut T, width: f32) {
    let mut g = w.win().geometry.unwrap();
    g.pane_area.as_mut().unwrap().w = width;
    w.set_geometry(g);
}

/// The menu open, the keys on `active`.
fn open(active: Section) -> SectionMenu {
    SectionMenu::Open { active }
}

#[test]
fn the_section_list_is_a_menu_in_a_settings_pane_under_656_px() {
    assert!(!settings_at(656.0).settings_narrow());
    assert!(settings_at(655.5).settings_narrow());
    let mut w = settings_at(655.5);
    w.section_button_clicked();
    assert_eq!(w.section_menu(), open(Section::General));
    // Widened, the list is back: its menu is gone, and stays closed when
    // narrowed again; its keys scroll the section again.
    widen(&mut w, 900.0);
    assert_eq!(w.section_menu(), SectionMenu::Idle);
    assert!(!w.section_menu_key(Some("down")));
    widen(&mut w, 600.0);
    assert_eq!(w.section_menu(), SectionMenu::Idle);
}

#[test]
fn the_button_opens_its_menu_whose_keys_move_pick_and_close_it() {
    let mut w = settings_at(400.0);
    assert!(!w.section_menu_key(Some("down")), "the button hasn't the keys until it is clicked");
    w.section_button_clicked();
    assert_eq!(w.section_menu(), open(Section::General), "a click opens it on the section shown");
    w.section_button_clicked();
    assert_eq!(w.section_menu(), SectionMenu::Button, "another closes it, the button keeping the keys");
    assert!(!w.section_menu_key(Some("pagedown")), "a key the button doesn't take goes on");
    assert!(w.section_menu_key(Some("down")));
    assert_eq!(w.section_menu(), open(Section::General), "↓ opens it");
    let last = *Section::ALL.last().unwrap();
    let moves = [
        ("down", Section::Appearance),
        ("up", Section::General),
        ("up", Section::General),
        ("end", last),
        ("down", last),
        ("home", Section::General),
        ("down", Section::Appearance),
        ("down", Section::Layouts),
        ("down", Section::Terminal),
    ];
    for (key, to) in moves {
        assert!(w.section_menu_key(Some(key)), "{key}");
        assert_eq!(w.section_menu(), open(to), "{key}: held at the ends");
    }
    assert!(w.section_menu_key(Some("x")), "open, every key is the menu's");
    assert!(w.section_menu_key(Some("enter")));
    assert_eq!((w.settings_section, w.section_menu()), (Section::Terminal, SectionMenu::Button), "Enter picks");
    assert!(w.section_menu_key(Some("space")));
    assert_eq!(w.section_menu(), open(Section::Terminal), "Space opens it");
    assert!(w.section_menu_key(Some("escape")));
    assert_eq!((w.settings_section, w.section_menu()), (Section::Terminal, SectionMenu::Button), "Escape");
    for key in ["up", "down"] {
        assert!(w.section_menu_key(Some(key)));
    }
    assert_eq!(w.section_menu(), open(Section::Agents), "↑ opens it too");
    assert!(w.section_menu_key(Some("space")));
    assert_eq!((w.settings_section, w.section_menu()), (Section::Agents, SectionMenu::Button), "Space picks");
    assert!(w.section_menu_key(Some("tab")));
    assert_eq!(w.section_menu(), SectionMenu::Idle, "Tab closes it and lets the keys go");
    assert!(!w.section_menu_key(Some("down")), "↓ scrolls the section again");
    w.section_button_clicked();
    assert!(w.section_menu_key(Some("tab")));
    assert_eq!(w.section_menu(), SectionMenu::Idle);
    w.section_button_clicked();
    w.section_picked(Section::Machines);
    assert_eq!((w.settings_section, w.section_menu()), (Section::Machines, SectionMenu::Button), "a click on a row");
    w.section_menu_left();
    assert_eq!(w.section_menu(), SectionMenu::Idle, "a click elsewhere lets the keys go");
}

#[test]
fn state_says_whether_the_menu_is_expanded_and_which_section_is_selected() {
    let mut w = settings_at(400.0);
    let menu = w.section_menu_json();
    assert_eq!(
        (menu["narrow"].clone(), menu["focused"].clone(), menu["expanded"].clone()),
        (true.into(), false.into(), false.into())
    );
    w.section_button_clicked();
    w.section_menu_key(Some("down"));
    let menu = w.section_menu_json();
    assert_eq!((menu["focused"].clone(), menu["expanded"].clone()), (false.into(), true.into()));
    let flags: Vec<(bool, bool)> = menu["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (o["selected"].as_bool().unwrap(), o["active"].as_bool().unwrap()))
        .collect();
    assert_eq!(flags.len(), Section::ALL.len());
    assert_eq!(flags[..2], [(true, false), (false, true)]);
    assert!(flags[2..].iter().all(|f| *f == (false, false)));
    assert_eq!(menu["options"][1]["name"], "Appearance");
    w.section_menu_key(Some("escape"));
    assert_eq!(w.section_menu_json()["focused"], true, "the button has the keys");
    assert_eq!(settings_at(900.0).section_menu_json()["narrow"], false);
}

#[test]
fn extensions_uses_the_available_sections_and_the_same_settings_pane() {
    let mut w = settings_at(400.);
    let pane = w.settings_tab;
    w.section_button_clicked();
    w.section_menu_key(Some("end"));
    w.section_menu_key(Some("enter"));
    if !crate::panel::SUPPORTED {
        assert_eq!(w.settings_section, Section::Machines);
        assert!(w.run(Command::Extensions, &[]).is_err());
        return;
    }
    assert_eq!(w.settings_section, Section::Extensions);
    w.run(Command::SettingsMachines, &[]).unwrap();
    w.run(Command::Extensions, &[]).unwrap();
    assert_eq!(w.settings_tab, pane);
    assert_eq!(w.settings_section, Section::Extensions);
}

#[test]
fn closing_or_moving_settings_preserves_the_windows_private_panel() {
    use super::super::tests::started;
    for move_tab in [true, false] {
        let mut w = connected(None, vec![]);
        started(&mut w);
        let first = w.layout.current();
        w.run(Command::Settings, &[]).unwrap();
        let tab = w.layout.active().unwrap().id;
        let second = w.tab_to_new_window(None).unwrap();
        w.win_mut().panel.run_sample();
        if move_tab {
            w.move_tab_to(tab, first).unwrap();
        } else {
            w.close_tab(tab).unwrap();
        }
        w.rebuild();
        assert!(w.view_of(second).unwrap().panel.side_visible());
        assert!(!w.view_of(first).unwrap().panel.visible);
        w.close_window(Some(second)).unwrap();
        assert_eq!(w.layout.windows(), [first]);
    }
}

#[test]
fn installed_extensions_are_found_by_name_and_open_where_they_can_run() {
    if !crate::panel::SUPPORTED {
        return;
    }
    let mut w = connected(None, vec![]);
    let titles = |w: &Workspace| w.jump_items().into_iter().map(|item| item.title.in_english()).collect::<Vec<_>>();
    assert!(!titles(&w).contains(&"Private panel".to_string()));
    w.win_mut().panel.run_sample();
    let package = w.win().panel.package().unwrap().clone();
    w.extensions = vec![crate::panel::Extension { name: package.name.clone(), repository: package.repository.clone() }];
    let item = w.jump_items().into_iter().find(|item| item.title.in_english() == package.name).expect("listed by name");
    let (command, args) = item.target.as_command().unwrap();

    w.win_mut().panel.visible = false;
    w.run(command, &args).unwrap();
    assert!(w.win().panel.side_visible() && w.settings_tab.is_none(), "a running one comes back beside the panes");

    w.win_mut().panel = Default::default();
    w.run(command, &args).unwrap();
    assert_eq!(w.settings_section, Section::Extensions);
    assert_eq!(w.win().panel.browser.wanted.as_ref(), Some(&package.repository));
    assert!(!w.win().panel.side_visible());
}
