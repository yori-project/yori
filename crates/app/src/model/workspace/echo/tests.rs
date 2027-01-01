use super::*;
use crate::model::commands::Command;
use crate::model::workspace::PaneMenuAction;
use crate::model::workspace::tests::{connected_one, started};
use bytes::Bytes;
use yori_client::Event;

#[test]
fn spoken_text_joins_rows_parts_at_blank_rows_and_leaves_marks_out() {
    let text = "⏺ Sunlight contains all colors, but as it passes\n  through the atmosphere.\n\n│ a box │\n────\n❯ done";
    assert_eq!(
        spoken_text(text),
        "Sunlight contains all colors, but as it passes through the atmosphere.\n\na box\n\ndone"
    );
    assert_eq!(spoken_text("  \n\n"), "");
    assert_eq!(spoken_text("─────\n│   │"), "");
    // Code, paths and numbers are as they are.
    assert_eq!(spoken_text("let x = a[0] -> 3.5; // ~/src"), "let x = a[0] -> 3.5; // ~/src");
}

#[test]
fn spoken_text_is_at_most_the_first_twenty_thousand_characters() {
    let long = "é".repeat(MAX_SPOKEN + 50);
    assert_eq!(spoken_text(&long).chars().count(), MAX_SPOKEN);
}

/// `text` is on `pane`'s screen, all of it selected.
fn selected(w: &mut crate::model::workspace::tests::T, pane: PaneId, text: &str) {
    w.panes.get_mut(&pane).unwrap().screen.feed(text.as_bytes());
    w.focus(pane);
    w.run(Command::SelectAll, &[]).unwrap();
}

#[test]
fn reading_speaks_the_selection_a_new_read_takes_its_place_and_nothing_selected_stops_it() {
    let (mut w, pane) = connected_one();
    // Nothing selected, nothing being read: nothing.
    w.run(Command::EchoSelection, &[]).unwrap();
    assert!(w.echo.take().is_empty());
    assert_eq!(w.echo.echoes, 0);

    selected(&mut w, pane, "one two\r\nthree");
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("one two three".into())]);
    assert_eq!(w.echo.echoing().and_then(|r| r.pane), Some(pane));
    assert_eq!(w.echo.echoes, 1);

    // Again while it reads the same: it stops; and again: read anew.
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Stop]);
    assert!(w.echo.echoing().is_none());
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("one two three".into())]);
    assert_eq!(w.echo.echoes, 2);
    // Another selection while it reads takes its place.
    selected(&mut w, pane, "\r\nfour");
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("one two three four".into())]);
    assert_eq!(w.echo.echoes, 3);

    // With nothing selected the key stops it, once.
    w.panes.get_mut(&pane).unwrap().screen.clear_selection();
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Stop]);
    assert!(w.echo.echoing().is_none());
    assert!(!w.stop_echo());
    assert!(w.echo.take().is_empty());
}

#[test]
fn the_reading_mark_is_on_the_tab_read_from_whatever_is_shown_and_goes_with_its_pane() {
    let (mut w, a) = connected_one();
    selected(&mut w, a, "read me");
    w.run(Command::EchoSelection, &[]).unwrap();
    let first = w.layout.active().unwrap().id;
    assert!(w.tab_echo(first));
    // Another tab shown: the voice goes on, the mark stays where it was.
    w.run(Command::NewTab, &[]).unwrap();
    started(&mut w);
    let second = w.layout.active().unwrap().id;
    assert!(w.tab_echo(first) && !w.tab_echo(second));
    assert!(w.echo.take().iter().all(|s| matches!(s, Say::Echo(_))));
    // Its pane closes: no mark, and the voice still speaks.
    w.close_pane(a).unwrap();
    assert!(w.echo.echoing().is_some());
    assert!(w.layout.tabs().iter().all(|t| !w.tab_echo(t.id)));
    assert!(w.echo.take().is_empty());
    // Finished: nothing is being read.
    w.echo_finished();
    assert!(w.echo.echoing().is_none());
}

#[test]
fn with_no_selection_echo_reads_what_the_panes_program_last_copied_each_time_it_is_asked() {
    let (mut w, pane) = connected_one();
    // A pane that drives, its program's clipboard writes taken (the default setting).
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    let setup = crate::model::pane::ScreenSetup { clipboard_writes: true, ..w.win().screen_setup.clone() };
    w.set_screen_setup(setup);
    // The program copies what it selected by itself (OSC 52).
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b]52;c;Y29waWVkIHdvcmRz\x07")));
    assert_eq!(w.panes[&pane].echo_copy.as_deref(), Some("copied words"));
    w.open_pane_menu(pane, (10.0, 10.0), None);
    let echo = w.pane_menu_items().into_iter().find(|i| i.action == PaneMenuAction::Echo).unwrap();
    assert!(!echo.dimmed);
    w.win_mut().pane_menu = None;
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("copied words".into())]);
    // Asked again while it reads the same, it stops; stopped or
    // finished, it reads again.
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Stop]);
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("copied words".into())]);
    w.echo_finished();
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("copied words".into())]);
    assert_eq!(w.echo.echoes, 3);
    w.echo_finished();
    // A newer copy while it speaks takes its place.
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b]52;c;b25l\x07")));
    w.run(Command::EchoSelection, &[]).unwrap();
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b]52;c;dHdv\x07")));
    w.run(Command::EchoSelection, &[]).unwrap();
    assert_eq!(w.echo.take(), vec![Say::Echo("one".into()), Say::Echo("two".into())]);
    // The app's own selection comes first.
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b]52;c;dHdv\x07")));
    selected(&mut w, pane, "on screen");
    w.run(Command::EchoSelection, &[]).unwrap();
    assert!(matches!(w.echo.take().as_slice(), [Say::Echo(t)] if t.contains("on screen")));
}

#[test]
fn a_voice_picked_is_heard_once_with_no_tab_marked() {
    let (mut w, _) = connected_one();
    w.echo_preview(Some("a.voice".into()));
    assert_eq!(w.echo.take(), vec![Say::Preview(PREVIEW.into(), Some("a.voice".into()))]);
    assert_eq!(w.echo.echoes, 1);
    assert!(w.echo.echoing().is_some_and(|e| e.pane.is_none()));
    assert!(w.layout.tabs().iter().all(|t| !w.tab_echo(t.id)));
    // Escape stops it as it stops any echo.
    assert!(w.stop_echo());
    assert_eq!(w.echo.take(), vec![Say::Stop]);
}

#[test]
fn the_voice_list_opens_on_the_voice_set_scrolls_and_picks() {
    use crate::model::workspace::{DROPDOWN_ROWS, DropdownRow};
    let voice = DropdownRow::Voice;
    let (mut w, _) = connected_one();
    let voices: Vec<(String, String)> = (0..25).map(|i| (format!("v.{i}"), format!("Voice {i}"))).collect();
    w.echo.set_voices(voices);
    // The system's voice by default; one set in the file and not listed is one more.
    assert_eq!(w.dropdown_shows(voice).in_english(), "System");
    assert_eq!(w.dropdown_choices(voice).count(), 26);
    assert_eq!(
        w.dropdown_choices(voice).get(0).map(|(id, name)| (id, name.in_english())),
        Some(("system", "System".to_string()))
    );
    w.echo.voice = Some("v.gone".into());
    assert_eq!(
        w.dropdown_choices(voice).get(26).map(|(id, name)| (id, name.in_english())),
        Some(("v.gone", "v.gone".to_string()))
    );
    assert_eq!(w.dropdown_shows(voice).in_english(), "v.gone");
    w.echo.voice = Some("v.19".into());
    assert_eq!(w.dropdown_shows(voice).in_english(), "Voice 19");
    assert_eq!(
        w.dropdown_choices(voice).get(20).map(|(id, name)| (id, name.in_english())),
        Some(("v.19", "Voice 19".to_string()))
    );
    assert_eq!(w.dropdown_choices(voice).count(), 26, "the voice set is listed once");

    // It opens on the voice set, scrolled so that shows.
    w.toggle_dropdown(voice);
    let list = w.win().dropdown.clone().unwrap();
    assert_eq!((list.row, list.selected), (voice, 20));
    assert!(list.top <= 20 && 20 < list.top + DROPDOWN_ROWS);
    // The arrows stop at the ends and keep the selection in view.
    for _ in 0..40 {
        w.dropdown_step(-1);
    }
    assert_eq!(w.win().dropdown.as_ref().map(|m| (m.selected, m.top)), Some((0, 0)));
    for _ in 0..40 {
        w.dropdown_step(1);
    }
    assert_eq!(w.win().dropdown.as_ref().map(|m| (m.selected, m.top)), Some((25, 26 - DROPDOWN_ROWS)));
    // The wheel scrolls within what there is.
    w.dropdown_scroll(-100);
    assert_eq!(w.win().dropdown.as_ref().unwrap().top, 0);
    w.dropdown_scroll(100);
    assert_eq!(w.win().dropdown.as_ref().unwrap().top, 26 - DROPDOWN_ROWS);
    // A pick closes it and names the voice; again closes it.
    assert_eq!(w.dropdown_pick(Some(3)), Some((voice, "v.2".into())));
    assert!(w.win().dropdown.is_none());
    w.toggle_dropdown(voice);
    w.toggle_dropdown(voice);
    assert!(w.win().dropdown.is_none());
}

#[test]
fn the_app_has_no_voice_off_the_mac() {
    let (mut w, pane) = connected_one();
    w.keymap = crate::model::keymap::Keymap::defaults(Platform::Other);
    selected(&mut w, pane, "read me");
    w.run(Command::EchoSelection, &[]).unwrap();
    assert!(w.echo.take().is_empty() && w.echo.echoing().is_none());
    w.open_pane_menu(pane, (10.0, 10.0), None);
    let actions: Vec<_> = w.pane_menu_items().iter().map(|i| i.action.clone()).collect();
    assert_eq!(
        actions,
        [
            PaneMenuAction::Copy,
            PaneMenuAction::Paste,
            PaneMenuAction::CreateSnippet,
            PaneMenuAction::SplitRight,
            PaneMenuAction::SplitDown,
            PaneMenuAction::ForkConversation,
            PaneMenuAction::Keep,
            PaneMenuAction::Handover,
        ]
    );
}
