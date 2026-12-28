//! The same input: over a grid of points in each window, what a press
//! starts, what the wheel scrolls and how far, and where files let go
//! land; and what dragging the sidebar's edge to each place leaves.

use super::app::{Drawer, Pointed, dropped_on_sidebar, edge_dragged, named, wheel};
use super::cases::{self, Case};
use super::kept;
use crate::model::workspace::tests::T;
use crate::ui::scene::{Scene, Target};
use std::fmt::Write as _;

/// Down the window, a point each this many pixels.
const DOWN: usize = 3;
/// Further than any list here is long.
const FAR: f32 = 100_000.0;

/// Either side of where the edge folds the sidebar and of its least and
/// most, and well past each.
const DRAGGED_TO: [f32; 14] =
    [-20.0, 0.0, 100.0, 159.0, 160.0, 161.0, 199.0, 200.0, 201.0, 260.0, 399.0, 400.0, 401.0, 700.0];

/// The windows whose places differ: a theme only colours them, but for the
/// one with insets of its own.
fn windows() -> impl Iterator<Item = Case> {
    cases::all().into_iter().filter(|c| c.theme.name != "Yori Light")
}

/// Across the window: every few pixels over the sidebar, each pixel round
/// where its edge may be, then further apart.
fn across(width: f32, edge: f32) -> Vec<f32> {
    let near = (-5..=5).map(|by| edge + by as f32);
    let beside = (0..=(edge as usize) / 9).map(|i| i as f32 * 9.0);
    let beyond = (0..=(width as usize) / 61).map(|i| i as f32 * 61.0).filter(|x| *x > edge);
    let end = [width - 1.0, width + 3.0];
    let mut xs: Vec<f32> = near.chain(beside).chain(beyond).chain(end).collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    xs
}

/// What `(x, y)` answers to.
fn at(w: &mut T, scene: &Scene, at: (f32, f32)) -> String {
    let target = scene.hit(at.0, at.1).map(|h| h.target.clone());
    let pressed = target.as_ref().map(named);
    let drop = match &target {
        Some(Target::Machine(_) | Target::Shared { .. } | Target::Pin { .. } | Target::Entry { .. }) => "row",
        _ if dropped_on_sidebar(scene, at) => "sidebar",
        _ => "window",
    };
    let before = (w.win().scroll_of("machines"), w.win().scroll_of("agents"));
    let scrolled = wheel(w, scene, at, FAR).then(|| (w.win().scroll_of("machines"), w.win().scroll_of("agents")));
    w.win_mut().scroll_to("machines", before.0);
    w.win_mut().scroll_to("agents", before.1);
    format!("press {} drop {drop} wheel {scrolled:?}", pressed.map_or("None".into(), |t| format!("Some({t})")))
}

/// Every column's answers, one line for each run of the same.
fn written(w: &mut T, scene: &Scene) -> String {
    let edge =
        scene.hits.iter().find(|h| matches!(h.target, Target::Edge { .. })).expect("the sidebar has an edge").rect;
    let (width, height) = scene.size;
    let mut out = String::new();
    for x in across(width, edge.x + 3.0) {
        let mut last = String::new();
        for y in (0..height as usize + DOWN).step_by(DOWN) {
            let now = at(w, scene, (x, y as f32));
            if now != last {
                writeln!(out, "{x} from {y}: {now}").unwrap();
                last = now;
            }
        }
    }
    out
}

#[test]
fn every_point_answers_as_it_was_recorded() {
    let mut differences = Vec::new();
    for case in windows() {
        let mut w = case.window();
        let mut drawer = Drawer::new(case.theme.clone(), &mut w);
        drawer.frame(&mut w, Pointed::default());
        let scene = drawer.frame(&mut w, Pointed::default());
        let text = written(&mut w, &scene);
        differences.extend(kept::same_as_recorded(&format!("input/{}", case.name), &text).err());
    }
    kept::none_differ(differences);
}

#[test]
fn the_sidebars_edge_dragged_anywhere_leaves_what_was_recorded() {
    let mut out = String::new();
    for case in windows().filter(|c| c.name.contains("-alone-") || c.name.starts_with("too-narrow")) {
        for x in DRAGGED_TO {
            let mut w = case.window();
            let mut drawer = Drawer::new(case.theme.clone(), &mut w);
            let scene = drawer.frame(&mut w, Pointed::default());
            edge_dragged(&mut w, &scene, x);
            let win = w.win();
            let choice = (win.sidebar_visible, win.sidebar_width, win.sidebar_asked_open);
            writeln!(out, "{} to {x}: {:?} chosen {choice:?}", case.name, w.sidebar_shown()).unwrap();
        }
    }
    kept::none_differ(kept::same_as_recorded("edge", &out).err().into_iter().collect());
}
