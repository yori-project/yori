//! The same sizes sent to terminals: what each change of the window asks
//! of every pane's terminal, in two windows at once.

use super::app::{Drawer, windows};
use super::{fixture, kept};
use crate::model::commands::Command;
use crate::model::theme::Theme;
use crate::model::workspace::Effect;
use crate::model::workspace::tests::T;
use std::fmt::Write as _;

/// Something that may change a terminal's size.
type Change = (&'static str, fn(&mut T));

const CHANGES: [Change; 20] = [
    ("the chat opens", fixture::chat),
    ("the chat takes the room", |w| w.run(Command::ExpandChat, &[]).unwrap()),
    ("the extension opens beside the chat", fixture::extension),
    ("the sidebar folds", |w| w.close_sidebar()),
    ("the extension closes", |w| w.win_mut().panel = Default::default()),
    ("the chat closes", |w| w.run(Command::CollapseChat, &[]).unwrap()),
    ("the helper's log opens", fixture::shells),
    ("the sidebar opens", |w| w.open_sidebar()),
    ("the sidebar is dragged", |w| w.size_node(&"sidebar".into(), 333.0)),
    ("the window narrows", |w| w.set_window((960.0, 640.0), None)),
    ("the log has closed for want of room", |_| {}),
    ("the window narrows past the sidebar", |w| w.set_window((560.0, 640.0), None)),
    ("the sidebar is asked open", |w| w.open_sidebar()),
    ("the extension covers the panes", fixture::extension),
    ("the window widens", |w| w.set_window((1700.0, 1000.0), None)),
    ("the pane fills its tab", |w| drop(w.toggle_zoom(None))),
    ("the agents fill their share", |w| fixture::more_agents(w, 60)),
    ("the note shows", fixture::note),
    ("the chat opens beside the extension", |w| w.run(Command::Chat, &[]).unwrap()),
    ("the pane goes back", |w| drop(w.toggle_zoom(None))),
];

/// The resizes asked for since last looked, a line each.
fn asked(w: &mut T) -> String {
    let resizes = w.take_effects().into_iter().filter_map(|e| match e {
        Effect::Resize { pane, size, .. } => Some(format!("  {pane} {}x{}\n", size.cols, size.rows)),
        _ => None,
    });
    resizes.collect()
}

#[test]
#[ignore = "compares with the T5x.3 baseline in YORI_RECORDED"]
fn every_change_sizes_terminals_as_was_recorded() {
    let mut w = fixture::window();
    let mut drawer = Drawer::new(Theme::dark(), &mut w);
    let first = w.layout.current();
    w.run(Command::NewWindow, &[]).unwrap();
    fixture::driven(&mut w);
    w.set_window((800.0, 700.0), None);
    w.enter(first);
    let mut out = format!("{} windows\n", windows(&w).len());
    let mut step = |w: &mut T, drawer: &Drawer, what: &str| {
        drawer.measure(w);
        write!(out, "{what}\n{}", asked(w)).unwrap();
    };
    step(&mut w, &drawer, "first measured");
    for (what, change) in CHANGES {
        change(&mut w);
        step(&mut w, &drawer, what);
    }
    let text = "name = \"Roomy\"\n[pane]\ngap = 5\npadding_x = 9\npadding_y = 6\n[chrome]\ninset = 17\n";
    drawer = Drawer::new(Theme::from_file(text).0, &mut w);
    step(&mut w, &drawer, "another theme");
    kept::none_differ(kept::same_as_recorded("resizes", &out).err().into_iter().collect());
}
