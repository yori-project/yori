//! The places quick actions go, and what is placed on each.

use super::Builtin;
use crate::model::entry_id::is_well_made;
use std::collections::BTreeMap;

/// A place quick actions go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Surface {
    /// A pane's bar.
    #[default]
    PaneBar,
    /// The new-tab menu.
    NewTabMenu,
    /// A pin's row in the sidebar.
    Pin,
    /// A folder's row in the sidebar.
    Folder,
    /// A file's row in the sidebar.
    File,
}

impl Surface {
    /// Every one.
    pub const ALL: [Surface; 5] = [Surface::PaneBar, Surface::NewTabMenu, Surface::Pin, Surface::Folder, Surface::File];

    /// The order shown in Settings → Quick actions.
    pub const UI_ORDER: [Surface; 5] =
        [Surface::PaneBar, Surface::Pin, Surface::Folder, Surface::File, Surface::NewTabMenu];

    /// Its human-readable label in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Surface::PaneBar => "Pane bar",
            Surface::Pin => "Sidebar · Pins",
            Surface::Folder => "Sidebar · Folders",
            Surface::File => "Sidebar · Files",
            Surface::NewTabMenu => "Tabs + menu",
        }
    }

    /// Its list's key in the file.
    pub fn key(self) -> &'static str {
        match self {
            Surface::PaneBar => "pane_bar",
            Surface::NewTabMenu => "new_tab_menu",
            Surface::Pin => "pin",
            Surface::Folder => "folder",
            Surface::File => "file",
        }
    }

    /// Whether it is a row of the sidebar, whose list is under
    /// `[surfaces.sidebar]`.
    pub fn is_row(self) -> bool {
        matches!(self, Surface::Pin | Surface::Folder | Surface::File)
    }

    /// What it shows until the person says otherwise.
    pub fn default_list(self) -> Vec<Placed> {
        let builtin = Placed::Builtin;
        match self {
            Surface::PaneBar | Surface::NewTabMenu => Vec::new(),
            Surface::Pin => {
                vec![builtin(Builtin::OpenEditor), builtin(Builtin::NewTerminal), Placed::FavouriteAgent]
            }
            Surface::Folder => {
                vec![builtin(Builtin::PinToggle), builtin(Builtin::NewTerminal), builtin(Builtin::CopyPath)]
            }
            Surface::File => vec![builtin(Builtin::CopyPath)],
        }
    }
}

/// Something placed on a surface.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Placed {
    /// The person's own action, by its id.
    Action(String),
    /// One of the app's buttons.
    Builtin(Builtin),
    /// The favourite agent's button.
    FavouriteAgent,
}

/// What the app's own begin with. An id can't hold a colon, so none is
/// mistaken for one.
const BUILTIN: &str = "builtin:";
const FAVOURITE_AGENT: &str = "favourite-agent";

impl Placed {
    /// What `word`, an entry of a list, names.
    pub fn parse(word: &str) -> Option<Placed> {
        match word.strip_prefix(BUILTIN) {
            Some(FAVOURITE_AGENT) => Some(Placed::FavouriteAgent),
            Some(name) => Builtin::parse(name).map(Placed::Builtin),
            None => is_well_made(word).then(|| Placed::Action(word.into())),
        }
    }

    /// As a list names it.
    pub fn word(&self) -> String {
        match self {
            Placed::Action(id) => id.clone(),
            Placed::Builtin(builtin) => format!("{BUILTIN}{}", builtin.word()),
            Placed::FavouriteAgent => format!("{BUILTIN}{FAVOURITE_AGENT}"),
        }
    }
}

/// What every surface shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surfaces {
    /// Each surface's list: every one has its own.
    lists: BTreeMap<Surface, Vec<Placed>>,
    /// Whether the new-tab menu lists the agents found on its machine.
    pub show_detected_agents: bool,
}

impl Default for Surfaces {
    fn default() -> Surfaces {
        Surfaces {
            lists: Surface::ALL.into_iter().map(|s| (s, s.default_list())).collect(),
            show_detected_agents: true,
        }
    }
}

impl Surfaces {
    /// What `surface` shows, in order.
    pub fn list(&self, surface: Surface) -> &[Placed] {
        self.lists.get(&surface).map_or(&[], Vec::as_slice)
    }

    /// `surface` shows `list` from now on.
    pub(super) fn set(&mut self, surface: Surface, list: Vec<Placed>) {
        self.lists.insert(surface, list);
    }
}
