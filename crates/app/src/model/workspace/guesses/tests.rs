//! Workspace-level local echo tests: PTY `NoEcho` blocking, alt-screen &
//! mouse-tracking TUI safety, and adaptive echo-latency activation on LAN under load.

use crate::model::layout::PaneId;
use crate::model::predict;
use crate::model::settings::LocalEcho;
use crate::model::workspace::tests::{T, far_shell};
use bytes::Bytes;
use yori_client::{Event, InputMode};

fn types_echoed(w: &mut T, pane: PaneId, text: &str) {
    for c in text.chars() {
        let key = c.to_string().into_bytes();
        w.type_bytes(key.clone());
        w.on_pane_event(pane, Event::Output(Bytes::from(key)));
    }
}

fn type_text(w: &mut T, text: &str) {
    for c in text.chars() {
        w.type_bytes(c.to_string().into_bytes());
    }
}

#[test]
fn pty_no_echo_blocks_prediction_and_drops_active_guesses() {
    let (mut w, _, pane) = far_shell(150);
    types_echoed(&mut w, pane, "a");
    type_text(&mut w, "bc");
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some("bc"));
    w.on_pane_event(pane, Event::InputMode(InputMode::NoEcho));
    assert_eq!(w.panes[&pane].predict.text(), None, "NoEcho immediately clears drawn guesses");
    types_echoed(&mut w, pane, "x");
    type_text(&mut w, "yz");
    assert_eq!(w.panes[&pane].predict.text(), None, "nothing predicted while NoEcho holds");
}

#[test]
fn alt_screen_and_mouse_tui_stay_silent_in_command_mode_and_predict_when_echoing() {
    let (mut w, _, pane) = far_shell(150);
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b[?1049h\x1b[?1000h")));
    // Non-echoing command keys (e.g. vim normal mode `jk` moving cursor): never drawn, 0 rollbacks.
    type_text(&mut w, "j");
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b[B")));
    type_text(&mut w, "k");
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b[A")));
    assert_eq!((w.panes[&pane].predict.text(), w.panes[&pane].predict.rollbacks), (None, 0));
    // Entering insert mode (`i` updates status line, doesn't echo at cursor) then typing predicts cleanly.
    type_text(&mut w, "i");
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b[2;1H-- INSERT --\x1b[1;1H")));
    types_echoed(&mut w, pane, "h");
    type_text(&mut w, "ello");
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some("ello"));
}

#[test]
fn low_rtt_lan_activates_prediction_when_observed_echo_latency_rises_under_load() {
    let (mut w, _, pane) = far_shell(2);
    assert_eq!(w.local_echo, LocalEcho::Remote);
    types_echoed(&mut w, pane, "a");
    type_text(&mut w, "b");
    assert_eq!(w.panes[&pane].predict.text(), None, "fast idle LAN does not predict");
    // Remote CPU load pushes observed echo latency past REMOTE_ECHO_LATENCY (with hysteresis).
    w.panes.get_mut(&pane).unwrap().echo_latency = Some(predict::REMOTE_ECHO_LATENCY * 2);
    types_echoed(&mut w, pane, "c");
    type_text(&mut w, "de");
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some("de"));
}
