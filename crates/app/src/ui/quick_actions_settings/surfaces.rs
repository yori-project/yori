//! Which surface is shown, and what Settings says of each.

use super::Hit;
use super::controls::{Choice, Track, segments};
use crate::model::layout::Rect;
use crate::model::quick_actions::Surface;
use crate::model::workspace::Workspace;
use crate::ui::canvas::Canvas;

/// The seven surfaces on one track, over `column`'s top: where it ends.
pub(super) fn switcher(c: &mut Canvas, w: &Workspace, column: Rect) -> f32 {
    let choice = |surface: Surface| Choice {
        words: surface.label().into(),
        label: format!("Surface: {}", surface.label()),
        hit: Some(Hit::Surface(surface)),
        on: w.quick_actions.surface == surface,
    };
    let track = Track { height: 38.0, radius: 12.0, fill: c.ui().field };
    segments(c, column, track, Surface::UI_ORDER.map(choice).into())
}

/// The heading of `surface`'s list.
pub(super) fn heading(surface: Surface) -> &'static str {
    match surface {
        Surface::TopBar => "On the top bar",
        Surface::PaneBar => "On the pane bar",
        Surface::NewTabMenu => "In the + menu",
        Surface::Machine => "On machines",
        Surface::Pin => "On pins",
        Surface::Folder => "On folders",
        Surface::File => "On files",
    }
}

/// Where `surface` is, and when its buttons show.
pub(super) fn whereabouts(surface: Surface) -> &'static str {
    match surface {
        Surface::TopBar => "Beside Jump anywhere, for the focused pane.",
        Surface::PaneBar => "On every pane, before chat and split.",
        Surface::NewTabMenu => "Above Terminal, when you open a tab.",
        Surface::Machine => "On each machine row in the sidebar. The first four show.",
        Surface::Pin => "When you point at a pinned folder. The first four show.",
        Surface::Folder => "When you point at a folder. The first four show.",
        Surface::File => "When you point at a file. The first four show.",
    }
}
