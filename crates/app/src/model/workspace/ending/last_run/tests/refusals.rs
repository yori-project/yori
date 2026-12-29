//! A close whose terminal can't be ended at the next launch.

use super::*;

#[test]
fn someone_on_it_at_the_next_launch_brings_it_back_and_nothing_is_asked() {
    let Closing { w, kept, closed, .. } = closing(false);
    let mut w = relaunched(&w);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(drawn(&w), [kept, closed]);
    assert!(w.win().prompt.is_none());
    let effects = w.take_effects();
    assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
    assert!(w.saved().closing.is_empty(), "it isn't tried again");
}

#[test]
fn an_end_that_fails_at_the_next_launch_brings_it_back_saying_why() {
    let Closing { w, closed, .. } = closing(false);
    let mut w = relaunched(&w);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Failed("you can't end it".into()));
    let pane = w.panes.values().find(|p| p.terminal.as_ref() == Some(&closed)).expect("it is back");
    assert_eq!(pane.refused.as_ref().unwrap().0, "you can't end it".into());
}

#[test]
fn a_daemon_that_cant_check_an_end_is_sent_none() {
    let Closing { w, kept, closed, .. } = closing(false);
    let (saved, sessions) = left(&w);
    let mut w = not_listed(Some(saved));
    w.on_sessions(sessions);
    assert!(ends(&w.take_effects()).is_empty());
    assert_eq!(drawn(&w), [kept, closed]);
}

#[test]
fn a_close_saved_without_what_a_refusal_does_brings_its_pane_back() {
    let Closing { w, kept, closed, .. } = window_closing(false);
    let (saved, sessions) = left(&w);
    let mut text = serde_json::to_value(&saved).unwrap();
    assert_eq!(text["closing"][0].as_object_mut().unwrap().remove("keeps_running"), Some(true.into()));
    let mut w = next_launch(serde_json::from_value(text).unwrap());
    w.on_sessions(sessions);
    let ending = ends(&w.take_effects())[0].0;
    w.on_end_checked(ending, EndOutcome::Watched(vec![named(&kai())]));
    assert_eq!(drawn(&w), [kept, closed]);
}

#[test]
fn a_running_terminal_others_can_use_is_never_ended_at_a_later_launch() {
    let sent_none = |w: &mut T| {
        let effects = w.take_effects();
        assert!(ends(&effects).is_empty() && removes(&effects).is_empty(), "{effects:?}");
        assert!(w.win().prompt.is_none() && w.saved().closing.is_empty());
    };
    let Closing { w, kept, closed, .. } = closing(true);
    let mut w = relaunched(&w);
    sent_none(&mut w);
    assert_eq!(drawn(&w), [kept, closed], "a pane's close brings it back");
    let Closing { w, kept, .. } = window_closing(true);
    let mut w = relaunched(&w);
    sent_none(&mut w);
    assert_eq!(drawn(&w), [kept], "a window's leaves it running");
}
