use super::*;
use crate::model::keymap::{Keymap, Platform};
use crate::model::theme::Theme;
use crate::ui::scene::Item;
use crate::ui::terminal::Terminals;

/// The window the scenarios' apps open in.
const WINDOW: (f32, f32) = (960.0, 640.0);

/// The warning about this machine, drawn.
fn drawn() -> Scene {
    let mut w = Workspace::new(Keymap::defaults(Platform::Other), None, "laptop".into(), None);
    w.machine_settings.relay_warning = Some(w.machines.local_id().clone());
    let theme = Theme::dark();
    let terminals = Terminals::default();
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Other,
        focused: true,
        hover: None,
        hover_in: None,
        pointer: (-1.0, -1.0),
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    let mut s = Scene { size: WINDOW, ..Scene::default() };
    draw(&mut s, &w, &look, &mut Fonts::bundled());
    s
}

#[test]
fn every_word_of_the_warning_is_from_the_language_file() {
    let s = drawn();
    let texts: Vec<_> =
        s.items.iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text) } else { None }).collect();
    assert!(texts.iter().any(|t| t.message() == Some("machines.only_relay")), "{texts:?}");
    let marks = ["!", "✕", "on this device"];
    assert!(texts.iter().all(|t| t.message().is_some() || marks.contains(&t.text())), "{texts:?}");
}
