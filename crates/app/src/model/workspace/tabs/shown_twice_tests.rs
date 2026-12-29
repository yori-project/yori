//! One terminal in two panes: attached once, one screen and one size.

use super::super::tests::{T, connected, geometry, inputs, structured};
use super::*;
use crate::model::commands::Command;
use bytes::Bytes;
use yori_client::Event;

/// A session of one terminal, in both panes of a tab: them, the left first, and
/// what connecting did.
fn in_two_panes() -> (T, PaneId, PaneId, Vec<Effect>) {
    let mut w = connected(None, vec![structured("pair", &["t1"], &[&["t1", "t1"]])]);
    let effects = w.take_effects();
    let [left, right] = w.layout.all_panes()[..] else { panic!("two panes") };
    (w, left, right, effects)
}

/// The first line `pane` draws.
fn first_line(w: &mut T, pane: PaneId) -> String {
    let p = w.panes.get_mut(&pane).unwrap();
    p.frame.update(&mut p.screen);
    p.frame.rows[0].plain(0, 10).trim_end().to_string()
}

/// This device drives the terminal of `pane`, whose attachment was answered.
fn drives(w: &mut T, pane: PaneId) {
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
}

fn resizes(effects: &[Effect]) -> Vec<yori_client::Size> {
    effects.iter().filter_map(|e| if let Effect::Resize { size, .. } = e { Some(*size) } else { None }).collect()
}

#[test]
fn it_is_attached_once_and_both_draw_its_screen() {
    let (mut w, left, right, effects) = in_two_panes();
    let attached: Vec<_> = effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).collect();
    let [Effect::Attach { pane: name, .. }] = attached[..] else { panic!("attached once: {attached:?}") };
    w.on_pane_event(*name, Event::Redraw(Bytes::from_static(b"hello")));
    for pane in [left, right] {
        assert_eq!(first_line(&mut w, pane), "hello");
    }
}

#[test]
fn it_is_detached_with_the_last_of_them() {
    let (mut w, left, right, _) = in_two_panes();
    let is_detach = |e: &Effect| matches!(e, Effect::Detach { .. });
    drives(&mut w, left);
    w.focus(left);
    w.run(Command::ClosePane, &[]).unwrap();
    let effects = w.take_effects();
    assert!(w.layout.tab_of(left).is_none() && !effects.iter().any(is_detach), "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::EndChecked { .. })), "the other shows it");
    // Still heard by the name it was attached under, and typed into.
    w.on_pane_event(left, Event::Output(Bytes::from_static(b"on")));
    assert_eq!(first_line(&mut w, right), "on");
    assert!(w.keys_to(right, b"x".to_vec()));
    assert_eq!(inputs(&w.take_effects(), left), [b"x".to_vec()]);
    Workspace::on_sessions(&mut w, Vec::new());
    let effects = w.take_effects();
    assert_eq!(effects.iter().filter(|e| is_detach(e)).collect::<Vec<_>>(), [&Effect::Detach { pane: left }]);
}

#[test]
fn it_has_the_size_of_the_pane_used_last_and_the_other_crops() {
    let (mut w, left, right, _) = in_two_panes();
    w.focus(left);
    drives(&mut w, left);
    let area = geometry().pane_area.unwrap();
    w.drag_divider(&[], area.x + 0.7 * area.w);
    w.take_effects();
    let (wide, narrow) = (w.seen_pane(left).unwrap().cells, w.seen_pane(right).unwrap().cells);
    assert!(wide.cols > narrow.cols);
    assert_eq!(w.panes[&left].terminal_size, wide);
    assert!(w.seen_pane(right).unwrap().is_cropped() && !w.seen_pane(left).unwrap().is_cropped());
    w.focus(right);
    assert_eq!(resizes(&w.take_effects()), [narrow], "sized once");
    assert_eq!(resizes(&w.take_effects()), []);
    assert!(!w.seen_pane(right).unwrap().is_cropped() && !w.seen_pane(left).unwrap().is_cropped());
}

#[test]
fn s253_revalidate_after_sizing_copy_changes_and_control_moves() {
    let (mut w, left, right, _) = in_two_panes();
    drives(&mut w, left);
    w.focus(left);
    let area = geometry().pane_area.unwrap();
    w.drag_divider(&[], area.x + 0.7 * area.w);
    let latest = |w: &mut T| {
        w.take_effects()
            .into_iter()
            .rev()
            .find_map(|e| match e {
                Effect::Resize { pane, size, source } => Some((pane, size, source)),
                _ => None,
            })
            .unwrap()
    };
    let (pane, size, source) = latest(&mut w);
    assert!(w.current_resize(pane, size, source));
    w.focus(right);
    assert!(!w.current_resize(pane, size, source));
    let (other, size, source) = latest(&mut w);
    assert_eq!(pane, other);
    assert!(w.current_resize(pane, size, source));
    w.on_pane_event(pane, Event::Driver(None));
    assert!(!w.current_resize(pane, size, source));
}

#[test]
fn s253_same_cells_still_reach_the_daemon_after_a_pending_switch() {
    let (mut w, left, _, _) = in_two_panes();
    drives(&mut w, left);
    w.focus(left);
    w.size_where_used();
    let area = geometry().pane_area.unwrap();
    w.drag_divider(&[], area.x + 0.7 * area.w);
    let (pane, size, source) = w
        .take_effects()
        .into_iter()
        .rev()
        .find_map(|e| match e {
            Effect::Resize { pane, size, source } => Some((pane, size, source)),
            _ => None,
        })
        .unwrap();
    w.win_mut().layout.awaiting_fonts = true;
    w.win_mut().layout.presentation += 1;
    assert!(!w.current_resize(pane, size, source));
    w.win_mut().layout.awaiting_fonts = false;
    w.relayout();
    assert_eq!(resizes(&w.take_effects()), [size]);
}
