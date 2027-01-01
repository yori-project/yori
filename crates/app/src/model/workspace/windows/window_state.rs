//! One window's own state: what it shows and asks, made blank or
//! opened from another.

use super::super::super::blocks::{Node, NodeId};
use super::super::super::jump::Jump;
use super::super::super::layout::{PaneId, Rect};
use super::super::super::layout_card::LayoutCard;
use super::super::super::machines::MachineId;
use super::super::super::placement::Kept;
use super::super::SIDEBAR_DEFAULT;
use super::super::agents::NewTabMenu;
use super::super::dropdown::Dropdown;
use super::super::geometry::Geometry;
use super::super::layouts::Picked;
use super::super::pane_menu::PaneMenu;
use super::super::prompt::Prompt;
use super::super::quick_actions::{GroupMenu, MoreMenu};
use super::super::ssh::SshCard;
use super::CASCADE;
use super::block_panes::BlockPanes;
use super::block_state::BlockState;
use crate::language::Said;
use std::sync::Arc;

/// What a window has of its own, in [`Workspace::windows`].
pub struct WindowState {
    /// Colour and cell-pixel answers at this window's scale.
    pub(crate) screen_setup: crate::model::pane::ScreenSetup,
    pub(crate) node_sizes: Option<Arc<crate::model::blocks::NodeSizes>>,
    pub(crate) node_screens: std::collections::HashMap<NodeId, crate::model::pane::ScreenSetup>,
    /// The window's logical size.
    pub window: (f32, f32),
    /// How its blocks were last arranged, while nothing it goes by changes.
    pub(in super::super) placed: Kept,
    /// The window's position, where the platform says.
    pub window_position: Option<(i32, i32)>,
    /// Where the OS draws the window's own buttons over it (macOS's close,
    /// minimise and full-screen), in logical pixels from its top left, as
    /// measured once the window is open; `None` where it draws none over
    /// the window. The sidebar keeps clear of them.
    pub window_buttons: Option<Rect>,
    /// The person chose the full sidebar; otherwise the rail.
    pub sidebar_visible: bool,
    /// The sidebar's width (200–400), as the person chose it: a
    /// narrow window shows it narrower (`sidebar_fit`).
    pub sidebar_width: f32,
    /// How many lines the sidebar's note takes, as the window wrapped it
    /// when it last drew: one until it has.
    pub note_lines: usize,
    /// The person asked for the full sidebar in a window too narrow for
    /// it, which shows it at its least width (`sidebar_fit`): this run's.
    pub sidebar_asked_open: bool,
    /// The tree of the layout it shows, where that isn't Yori's own.
    pub tree: Option<Arc<Node>>,
    /// The layout the person picked for it.
    pub layout: Picked,
    /// What it has no place for, or what is wrong with a layout's file, until
    /// it is closed.
    pub layout_card: Option<LayoutCard>,
    /// A short notice without a layout trace, dismissed by click or Escape.
    pub layout_notice: Option<Said>,
    /// What the person changed about the blocks of that layout.
    pub(in super::super) blocks: BlockState,
    /// What its `terminal` blocks show.
    pub(in super::super) block_panes: BlockPanes,
    /// How long the lists that share their room with other blocks were when
    /// the window was last measured, by node.
    pub(in super::super) list_lengths: Vec<(NodeId, f32)>,
    /// How much taller the machines' rows are drawn than they are laid out:
    /// a field open among them ([`super::super::super::sidebar::rows`]).
    pub sidebar_fields: f32,
    /// The pin a Jump anywhere pick showed: while set and its row is
    /// drawn, the rows are scrolled to put it at the top, until the person
    /// scrolls them.
    pub sidebar_anchor: Option<(MachineId, yori_client::PinId)>,
    /// How far the strip is scrolled sideways, in pixels: the
    /// window keeps the selected tab in view whatever it says.
    pub strip_scroll: f32,
    /// What the UI measured; `None` until the window exists.
    pub geometry: Option<Geometry>,
    /// What its panes were in view of when they were last sized.
    pub(in crate::model::workspace) sized_in: Option<crate::model::placement::Views>,
    /// The pane zoomed to fill its tab, while it stays focused: this
    /// device's own, never in a structure.
    pub zoomed: Option<PaneId>,
    /// The window has the system's keyboard focus: with `window_shown`,
    /// whether the tab shown is viewed.
    pub window_focused: bool,
    /// The window can be seen: not minimised or hidden.
    /// Whether it has the system's focus doesn't count.
    pub window_shown: bool,
    /// The window is full screen.
    pub full_screen: bool,
    /// It was saved without a tab and hasn't had one since that comes back
    /// at a launch: having none is no reason to close it.
    pub without_tabs: bool,
    /// The pane menu, while it's open.
    pub pane_menu: Option<PaneMenu>,
    /// The sidebar right-click context menu, while it's open.
    pub sidebar_menu: Option<super::super::files::SidebarMenu>,
    /// The settings tab's open drop-down list.
    pub dropdown: Option<Dropdown>,
    /// The new-tab menu, while it's open.
    pub new_tab_menu: Option<NewTabMenu>,
    /// A sidebar row's `···` quick actions overflow popover, while it's open.
    pub quick_more: Option<MoreMenu>,
    /// A quick action group's vertical dropdown, while it's open.
    pub quick_group: Option<GroupMenu>,
    /// The branch switcher, while it's open.
    pub switcher: Option<super::super::super::switcher::Switcher>,
    /// Jump anywhere, while it's open.
    pub jump: Option<Jump>,
    /// A question waiting for an answer.
    pub prompt: Option<Prompt>,
    /// The Share dialog, while it's open.
    pub share: Option<super::super::super::share::Share>,
    /// The SSH address card, while it's open.
    pub ssh_card: Option<SshCard>,
    /// A person card, or "+N"'s list, while it's open.
    pub person_card: Option<super::super::super::person_card::Open>,
    /// The last thing that went wrong, for the person to read.
    pub message: Option<Said>,
    /// The machine `message` is about, when it says one isn't answering
    /// (a command refused there): it goes once that machine's state changes.
    pub message_about: Option<MachineId>,
    /// A shorter way to say the message, for a footer too narrow for it: kept
    /// with the message it shortens, so a message set any other way never shows
    /// it.
    pub message_short: Option<(Said, Said)>,
    /// The chat panels opened here.
    pub chat: super::super::super::chat::panel::Panels,
    /// The helper shells side panel open in this window, if any.
    pub shells: Option<super::super::super::shells::ShellPanel>,
    /// Ephemeral and private to this window, even in a shared session.
    pub(crate) panel: crate::panel::Panel,
    /// The floating quick start guide while open in this window.
    pub quick_start: Option<super::super::super::quick_start::QuickStart>,
    /// The modal preferred agent picker while open in this window.
    pub agent_picker: Option<super::super::super::agent_picker::AgentPicker>,
    /// The setup screen while open in this window.
    pub setup: Option<super::super::super::setup::SetupScreen>,
    pub(crate) handover: Option<crate::model::handover::Draft>,
}

impl WindowState {
    /// A window at the size a first launch opens at, nothing in it.
    pub(in super::super) fn blank() -> WindowState {
        WindowState {
            window: (1440.0, 900.0),
            placed: Kept::default(),
            window_position: None,
            window_buttons: None,
            sidebar_visible: true,
            sidebar_width: SIDEBAR_DEFAULT,
            note_lines: 1,
            sidebar_asked_open: false,
            tree: None,
            layout: Picked::default(),
            layout_card: None,
            layout_notice: None,
            blocks: BlockState::default(),
            block_panes: BlockPanes::default(),
            list_lengths: Vec::new(),
            sidebar_fields: 0.0,
            sidebar_anchor: None,
            strip_scroll: 0.0,
            screen_setup: Default::default(),
            node_sizes: None,
            node_screens: Default::default(),
            geometry: None,
            sized_in: None,
            zoomed: None,
            window_focused: false,
            window_shown: true,
            full_screen: false,
            without_tabs: false,
            pane_menu: None,
            sidebar_menu: None,
            dropdown: None,
            new_tab_menu: None,
            quick_more: None,
            quick_group: None,
            switcher: None,
            jump: None,
            prompt: None,
            share: None,
            ssh_card: None,
            person_card: None,
            message: None,
            message_about: None,
            message_short: None,
            chat: Default::default(),
            shells: None,
            quick_start: None,
            panel: Default::default(),
            agent_picker: None,
            setup: None,
            handover: None,
        }
    }

    /// A window opened from `from`: its size and sidebar, placed [`CASCADE`]
    /// px down and right of it where the platform places windows, nothing
    /// open over it, not focused yet, shown.
    pub(super) fn opened_from(from: &WindowState) -> WindowState {
        WindowState {
            window: from.window,
            placed: Kept::default(),
            window_position: from.window_position.map(|(x, y)| (x + CASCADE, y + CASCADE)),
            window_buttons: None,
            sidebar_visible: from.sidebar_visible,
            sidebar_width: from.sidebar_width,
            note_lines: from.note_lines,
            sidebar_asked_open: false,
            tree: from.tree.clone(),
            layout: from.layout.opened_again(),
            layout_card: None,
            layout_notice: None,
            blocks: from.blocks.opened_again(),
            block_panes: BlockPanes::default(),
            list_lengths: Vec::new(),
            sidebar_fields: 0.0,
            sidebar_anchor: None,
            strip_scroll: 0.0,
            screen_setup: from.screen_setup.clone(),
            node_sizes: from.node_sizes.clone(),
            node_screens: from.node_screens.clone(),
            geometry: from.geometry,
            sized_in: None,
            zoomed: None,
            window_focused: false,
            window_shown: true,
            // A window opened from a full-screen one opens at its size, not
            // full screen.
            full_screen: false,
            without_tabs: false,
            pane_menu: None,
            sidebar_menu: None,
            dropdown: None,
            new_tab_menu: None,
            quick_more: None,
            quick_group: None,
            switcher: None,
            jump: None,
            prompt: None,
            share: None,
            ssh_card: None,
            person_card: None,
            message: None,
            message_about: None,
            message_short: None,
            chat: Default::default(),
            shells: None,
            quick_start: None,
            panel: Default::default(),
            agent_picker: None,
            setup: None,
            handover: None,
        }
    }
}
