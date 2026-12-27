//! The places quick actions go, and what is placed on each.

use super::parse::repository;
use super::{Agent, Builtin, ChosenIcon, Does, Glyph, Opens, Panel, Runs, Tint};
use crate::model::catalog;
use crate::model::entry_id::is_well_made;
use std::collections::BTreeMap;

/// A place quick actions go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Surface {
    /// The top bar, at the tab strip's right end beside Jump anywhere (`⌘K`).
    TopBar,
    /// A pane's bar.
    #[default]
    PaneBar,
    /// The new-tab menu.
    NewTabMenu,
    /// A machine's row in the sidebar.
    Machine,
    /// A pin's row in the sidebar.
    Pin,
    /// A folder's row in the sidebar.
    Folder,
    /// A file's row in the sidebar.
    File,
}

impl Surface {
    /// Every one.
    pub const ALL: [Surface; 7] = [
        Surface::TopBar,
        Surface::PaneBar,
        Surface::NewTabMenu,
        Surface::Machine,
        Surface::Pin,
        Surface::Folder,
        Surface::File,
    ];

    /// The order shown in Settings → Quick actions.
    pub const UI_ORDER: [Surface; 7] = [
        Surface::TopBar,
        Surface::PaneBar,
        Surface::NewTabMenu,
        Surface::Machine,
        Surface::Pin,
        Surface::Folder,
        Surface::File,
    ];

    /// Its human-readable label in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Surface::TopBar => "Top bar",
            Surface::PaneBar => "Pane bar",
            Surface::NewTabMenu => "Tabs +",
            Surface::Machine => "Machine",
            Surface::Pin => "Pin",
            Surface::Folder => "Folder",
            Surface::File => "File",
        }
    }

    /// Its list's key in the file.
    pub fn key(self) -> &'static str {
        match self {
            Surface::TopBar => "top_bar",
            Surface::PaneBar => "pane_bar",
            Surface::NewTabMenu => "new_tab_menu",
            Surface::Machine => "machine",
            Surface::Pin => "pin",
            Surface::Folder => "folder",
            Surface::File => "file",
        }
    }

    /// Whether it is a row of the sidebar, whose list is under
    /// `[surfaces.sidebar]`.
    pub fn is_row(self) -> bool {
        matches!(self, Surface::Machine | Surface::Pin | Surface::Folder | Surface::File)
    }

    /// What it shows until the person says otherwise.
    pub fn default_list(self) -> Vec<Placed> {
        let builtin = Placed::Builtin;
        match self {
            Surface::TopBar | Surface::NewTabMenu => Vec::new(),
            Surface::PaneBar => vec![Placed::Panel(Panel::RemoteDesktop)],
            Surface::Machine => {
                vec![Placed::Panel(Panel::RemoteDesktop), Placed::Panel(Panel::Folders), builtin(Builtin::NewTerminal)]
            }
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

/// Something placed on a surface or inside a quick action group.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Placed {
    /// The person's own action, by its id.
    Action(String),
    /// One of the app's buttons.
    Builtin(Builtin),
    /// The favourite agent's button.
    FavouriteAgent,
    /// A catalog agent launched directly (e.g. `"agent:claude-code"`).
    Agent(String),
    /// A built-in panel opened directly (e.g. `"panel:changes"`).
    Panel(Panel),
    /// A saved snippet run directly (e.g. `"snippet:tests"`).
    Snippet(String),
    /// An extension toggled directly (e.g. `"extension:owner/name"`).
    Extension(String),
}

/// Prefixes for direct targets. A user action id can't hold a colon, so none
/// is mistaken for one.
const BUILTIN: &str = "builtin:";
const AGENT: &str = "agent:";
const PANEL: &str = "panel:";
const SNIPPET: &str = "snippet:";
const EXTENSION: &str = "extension:";
const FAVOURITE_AGENT: &str = "favourite-agent";

impl Placed {
    /// What `word`, an entry of a list or group, names.
    pub fn parse(word: &str) -> Option<Placed> {
        if let Some(rest) = word.strip_prefix(BUILTIN) {
            return match rest {
                FAVOURITE_AGENT => Some(Placed::FavouriteAgent),
                name => Builtin::parse(name).map(Placed::Builtin),
            };
        }
        if let Some(id) = word.strip_prefix(AGENT) {
            return catalog::is_name(id).then(|| Placed::Agent(id.into()));
        }
        if let Some(name) = word.strip_prefix(PANEL) {
            return Panel::parse(name).map(Placed::Panel);
        }
        if let Some(id) = word.strip_prefix(SNIPPET) {
            return is_well_made(id).then(|| Placed::Snippet(id.into()));
        }
        if let Some(slug) = word.strip_prefix(EXTENSION) {
            return repository(slug).map(Placed::Extension);
        }
        is_well_made(word).then(|| Placed::Action(word.into()))
    }

    /// As a list or group names it.
    pub fn word(&self) -> String {
        match self {
            Placed::Action(id) => id.clone(),
            Placed::Builtin(builtin) => format!("{BUILTIN}{}", builtin.word()),
            Placed::FavouriteAgent => format!("{BUILTIN}{FAVOURITE_AGENT}"),
            Placed::Agent(id) => format!("{AGENT}{id}"),
            Placed::Panel(panel) => format!("{PANEL}{}", panel.word()),
            Placed::Snippet(id) => format!("{SNIPPET}{id}"),
            Placed::Extension(repo) => format!("{EXTENSION}{repo}"),
        }
    }
}

impl Placed {
    /// What pressing it does; none for one of the person's own actions, which
    /// says so itself.
    pub fn does(&self) -> Option<Does> {
        let new_tab = |agent| Does::Agent { agent, opens: Opens::NewTab };
        Some(match self {
            Placed::Action(_) => return None,
            Placed::Builtin(builtin) => Does::Builtin(*builtin),
            Placed::FavouriteAgent => new_tab(Agent::Favourite),
            Placed::Agent(id) => new_tab(Agent::Entry(id.clone())),
            Placed::Panel(panel) => Does::Panel(*panel),
            Placed::Snippet(id) => Does::Snippet {
                id: id.clone(),
                runs: Runs::Sent,
                icon: ChosenIcon::Glyph(Glyph::Bolt),
                tint: Tint::Lime,
            },
            Placed::Extension(repository) => Does::Extension(repository.clone()),
        })
    }

    /// What `does` starts, runs or opens; none for a group.
    pub fn target_of(does: &Does) -> Option<Placed> {
        Some(match does {
            Does::Snippet { id, .. } => Placed::Snippet(id.clone()),
            Does::Agent { agent: Agent::Favourite, .. } => Placed::FavouriteAgent,
            Does::Agent { agent: Agent::Entry(id), .. } => Placed::Agent(id.clone()),
            Does::Panel(panel) => Placed::Panel(*panel),
            Does::Extension(repository) => Placed::Extension(repository.clone()),
            Does::Builtin(builtin) => Placed::Builtin(*builtin),
            Does::Group { .. } => return None,
        })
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

    /// What `surface` shows, to change.
    pub(super) fn list_mut(&mut self, surface: Surface) -> &mut Vec<Placed> {
        self.lists.entry(surface).or_default()
    }

    /// `surface` shows `list` from now on.
    pub(super) fn set(&mut self, surface: Surface, list: Vec<Placed>) {
        self.lists.insert(surface, list);
    }
}
