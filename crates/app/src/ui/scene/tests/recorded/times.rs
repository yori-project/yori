//! How long a frame takes to build, printed and never judged here: with
//! one window, and with four and 200 sessions. Run by hand, before the
//! change and after it, in a release build.

use super::app::{Drawer, Pointed};
use super::fixture;
use crate::model::commands::Command;
use crate::model::theme::Theme;
use crate::model::workspace::tests::{T, started};
use std::time::{Duration, Instant};
use yori_client::AgentState;

const FRAMES: usize = 400;

/// The middle and the 95th hundredth of [`FRAMES`] frames of `w`, each
/// measuring every window and drawing one.
fn timed(what: &str, mut w: T) {
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    drawer.frame(&mut w, Pointed::default());
    let mut measuring: Vec<Duration> = Vec::new();
    let mut whole: Vec<Duration> = Vec::new();
    for _ in 0..FRAMES {
        let start = Instant::now();
        drawer.measure(&mut w);
        measuring.push(start.elapsed());
        let start = Instant::now();
        let scene = drawer.frame(&mut w, Pointed::default());
        whole.push(start.elapsed());
        assert!(!scene.items.is_empty());
    }
    for (part, mut took) in [("measure", measuring), ("frame", whole)] {
        took.sort();
        println!("{what}: {part} p50 {:?} p95 {:?}", took[FRAMES / 2], took[FRAMES * 95 / 100]);
    }
}

#[test]
#[ignore = "prints times, for a release build on a quiet machine"]
fn a_frames_time() {
    timed("one window", fixture::window());
    let mut w = fixture::window();
    let sessions = (0..200).map(|i| fixture::agent(&format!("s{i}"), AgentState::Idle)).collect();
    w.on_machine_sessions(&fixture::build(), sessions);
    for _ in 0..3 {
        w.run(Command::NewWindow, &[]).unwrap();
        started(&mut w);
    }
    timed("four windows, 200 sessions", w);
}
