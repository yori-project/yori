//! What the pointer is holding: a divider, the sidebar's edge, a machine's
//! row, a tab, a pane's bar, a group, a selection, a pin, a link. Its own
//! module as the state every pointer handler reads.

use crate::model::layout::{Axis, PaneId, TabId};

pub(super) enum Drag {
    Layout(super::layout_editor::Held),
    Divider(Vec<bool>, Axis),
    Edge(crate::model::blocks::NodeId),
    /// A machine's row held: a click collapses it, a drag moves it; where it
    /// was pressed, and whether it has moved more than 4 px from there.
    Machine(crate::model::machines::MachineId, (f32, f32), bool),
    /// A tab held: once moved more than 4 px it lifts and
    /// follows the pointer, the others making way, and lands where it's let
    /// go. Where it was pressed, how far
    /// from the tab's left edge, and whether it has lifted.
    Tab {
        tab: TabId,
        from: (f32, f32),
        grab: f32,
        moved: bool,
    },
    /// A pane's bar held where nothing on it is a button:
    /// once moved more than 4 px the pane lifts, to be dropped on the strip
    /// as a tab of its own or on another pane of its tab. Where it was pressed,
    /// and whether it has lifted.
    PaneBar {
        pane: PaneId,
        from: (f32, f32),
        moved: bool,
    },
    /// A group, by its label: moved as it passes over another group.
    Group(TabId),
    /// Selecting in a pane from a cell; whether the pointer has moved.
    Select(PaneId, (u16, u16), bool),
    /// A button held over a pane whose program has the mouse.
    Report(PaneId, yori_vt::MouseButton),
    /// A pin held: a click opens a terminal tab there, a
    /// drag drops it onto another pin or a group; where it was
    /// pressed, and whether it has moved more than 4 px.
    Pin(crate::model::machines::MachineId, yori_client::PinId, (f32, f32), bool),
    /// A group of pins held: a click collapses or expands
    /// it, a drag moves it among the top level; where it was pressed, and
    /// whether it has moved more than 4 px.
    PinGroup(crate::model::machines::MachineId, yori_client::GroupId, (f32, f32), bool),
    /// A file or folder entry held in the sidebar: a click opens/toggles it,
    /// a drag past 4 px moves it into another folder on the same machine.
    Entry {
        at: crate::model::files::InTree,
        folder: bool,
        from: (f32, f32),
        moved: bool,
    },
    /// Selecting in a viewer from a line and character.
    ViewerSelect(PaneId, (usize, usize)),
    /// Panning a raster image or SVG preview in a viewer.
    ImagePan {
        pane: PaneId,
        last: (f32, f32),
    },
    /// Selecting in a field of the snippets' form.
    SnippetSelect(crate::model::snippets::Field),
    /// A quick action held in Settings → Quick actions: a click selects or
    /// adds it.
    QuickAction(Box<super::quick_actions_settings::QuickDrag>),
    /// A link held in a pane: it opens when let go on it.
    Link(PaneId, String),
    /// A link held in a chat message:
    /// it opens when let go on it, as a pane's does.
    ChatLink(String),
}
