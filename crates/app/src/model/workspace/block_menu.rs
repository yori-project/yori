//! The empty block owns the choice. A menu never follows a later change of focus.

use super::quick_actions::{NewTabRow, NewTabRowKind, NewTabSection, NewTabSelection};
use super::tabs::Destination;
use super::{NewTabMenu, Workspace};
use crate::language::Said;
use crate::language::messages::{blocks, commands, refusals};
use crate::model::agent_list;
use crate::model::blocks::{Block, NodeId};
use crate::model::layout::{Rect, TabId};
use crate::model::machines::Place;
use yori_client::{TerminalId, TerminalState};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Anchor {
    node: NodeId,
    button: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Origin {
    Tabs { destination: Destination, anchor: Option<Anchor> },
    Chosen(Anchor),
    Picked(Anchor),
}

/// An existing view offered by a block, identified independently of its row.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BlockChoice {
    /// An open tab of this window.
    Tab(TabId),
    /// A running terminal or agent.
    Running(Place, TerminalId),
    /// Search for a terminal in Jump anywhere.
    Search,
}

impl NewTabMenu {
    pub(crate) fn anchor(&self) -> Option<Rect> {
        match &self.origin {
            Origin::Tabs { anchor, .. } => anchor.as_ref().map(|a| a.button),
            Origin::Picked(a) | Origin::Chosen(a) => Some(a.button),
        }
    }

    pub(crate) fn starts_tabs(&self) -> bool {
        matches!(self.origin, Origin::Tabs { .. })
    }
}

impl Workspace {
    pub(crate) fn open_block_menu(&mut self, node: NodeId, button: Rect) -> Result<(), Said> {
        let anchor = Anchor { node, button };
        let places = self.outside();
        let place = places.get(&anchor.node).filter(|p| p.open().is_some()).ok_or_else(refusals::no_terminal_block)?;
        let origin = match place.block {
            Some(Block::Panes) => {
                self.focus_group(&anchor.node);
                return self.open_tab_menu(Some(anchor));
            }
            Some(Block::Terminal) if place.draws.shows_chosen => Origin::Chosen(anchor),
            Some(Block::Terminal) => Origin::Picked(anchor),
            _ => return Err(refusals::no_terminal_block().into()),
        };
        self.show_menu(origin);
        Ok(())
    }

    pub(super) fn show_menu(&mut self, origin: Origin) {
        let machine = match &origin {
            Origin::Tabs { destination, .. } => destination.machine().clone(),
            _ => self.preview_machine(),
        };
        let mut menu = NewTabMenu { machine, origin, selected: None, flyout: None, top: None };
        menu.selected = match &menu.origin {
            Origin::Tabs { anchor: None, .. } => Some(NewTabSelection::Terminal),
            Origin::Tabs { .. } => match self.menu_rows(&menu).first().map(NewTabRow::as_selection) {
                Some(tab @ NewTabSelection::Existing(_)) => Some(tab),
                _ => Some(NewTabSelection::Terminal),
            },
            _ => self.menu_rows(&menu).first().map(NewTabRow::as_selection),
        };
        let win = self.win_mut();
        win.person_card = None;
        win.quick_more = None;
        win.quick_group = None;
        win.pane_menu = None;
        win.new_tab_menu = Some(menu);
    }

    pub(crate) fn menu_rows(&self, menu: &NewTabMenu) -> Vec<NewTabRow> {
        match &menu.origin {
            Origin::Tabs { anchor, .. } => {
                let mut rows =
                    if anchor.is_some() && self.several_groups() { self.open_tab_rows() } else { Vec::new() };
                rows.extend(self.new_tab_rows(&menu.machine));
                rows
            }
            Origin::Chosen(_) => self.running_rows(),
            Origin::Picked(_) => self.running_agents(),
        }
    }

    fn open_tab_rows(&self) -> Vec<NewTabRow> {
        let placement = self.placement();
        let shown = &placement.views().others;
        let indicator = self.languages.show(&blocks::shown_elsewhere().into());
        self.layout
            .window_tabs()
            .into_iter()
            .enumerate()
            .map(|(i, tab)| {
                let name = self.languages.show(&self.tab_title(tab.id)).text().to_owned();
                let mut row = choice(BlockChoice::Tab(tab.id), name);
                row.section = (i == 0).then_some(NewTabSection::OpenTabs);
                if shown.iter().any(|(other, _)| other.id == tab.id) {
                    row.says = indicator.text().to_owned();
                }
                row
            })
            .collect()
    }

    fn running_rows(&self) -> Vec<NewTabRow> {
        let mut rows = Vec::new();
        let machines = self.machines.visible_owned().chain(self.machines.shared());
        for m in machines.filter(|m| m.reach.answers()) {
            for session in &m.sessions {
                let place = Place::new(m.id.clone(), session.id.clone());
                for t in session.terminals.iter().filter(|t| t.state == TerminalState::Running) {
                    let address = crate::model::sidebar::address(session, t);
                    let agent =
                        self.agent_of(&m.id, t).map(|entry| &entry.name).or_else(|| t.agent.as_ref()?.app.as_ref());
                    rows.push(running_choice(&place, &t.id, &address, &m.name, agent.map(String::as_str)));
                }
            }
        }
        let mut search = choice(BlockChoice::Search, self.languages.show(&commands::jump().into()).text().to_owned());
        search.divided = !rows.is_empty();
        rows.push(search);
        rows
    }

    fn running_agents(&self) -> Vec<NewTabRow> {
        agent_list::unhidden(self)
            .into_iter()
            .filter(|a| {
                a.terminal_state == TerminalState::Running
                    && self.machines.get(&a.machine).is_some_and(|m| m.reach.answers())
            })
            .map(|a| {
                let name = self.languages.show(&a.name);
                running_choice(
                    &Place::new(a.machine, a.session),
                    &a.terminal,
                    &a.address,
                    &a.machine_name,
                    Some(name.text()),
                )
            })
            .collect()
    }

    pub(super) fn check_menu_destination(&self) -> Result<(), String> {
        let Some(menu) = &self.win().new_tab_menu else { return Ok(()) };
        let valid = match &menu.origin {
            Origin::Tabs { destination, anchor } => {
                self.tab_destination().as_ref() == Ok(destination)
                    && anchor.as_ref().is_none_or(|a| self.empty_group(&a.node))
            }
            Origin::Chosen(a) | Origin::Picked(a) => self.empty_terminal(&a.node, &menu.origin),
        };
        if valid { Ok(()) } else { Err(self.languages.show(&refusals::no_machine_for_tab().into()).text().to_owned()) }
    }

    fn empty_terminal(&self, node: &NodeId, origin: &Origin) -> bool {
        let placement = self.placement();
        let places = placement.places();
        let Some(place) = places.get(node) else { return false };
        place.open().is_some()
            && place.block == Some(Block::Terminal)
            && place.draws.shows_chosen == matches!(origin, Origin::Chosen(_))
            && !placement.views().blocks.iter().any(|(_, view)| view.node() == node)
    }

    fn empty_group(&self, node: &NodeId) -> bool {
        let placement = self.placement();
        placement.views().tab.as_ref().is_some_and(|view| view.node() == node)
            && self.tab_shown_by(node).is_none()
            && !self.chose_a_block()
    }

    pub(super) fn pick_block_choice(&mut self, origin: Origin, picked: BlockChoice) -> Result<(), Said> {
        let result = match (origin, picked) {
            (Origin::Tabs { .. }, BlockChoice::Tab(tab)) => {
                let window = self.layout.current();
                self.prepare_tab_choice(window);
                self.layout.choose_here(tab);
                self.relayout();
                self.layout_changed = true;
                Ok(())
            }
            (Origin::Chosen(a), BlockChoice::Running(place, id)) => self.choose(&a.node, (place, id)),
            (Origin::Chosen(a), BlockChoice::Search) => self.choose_terminal(Some(a.node.as_str())),
            (Origin::Picked(_), BlockChoice::Running(place, id)) => {
                self.open_terminal(place.machine.as_str(), place.session.as_str(), id.as_str())
            }
            _ => unreachable!("the menu builds only choices for its own block"),
        };
        if let Err(why) = &result {
            self.say(why.clone());
        }
        result
    }
}

fn running_choice(place: &Place, id: &TerminalId, address: &str, machine: &str, agent: Option<&str>) -> NewTabRow {
    let name = match agent {
        Some(name) => format!("{name} · {address} · {machine}"),
        None => format!("{address} · {machine}"),
    };
    choice(BlockChoice::Running(place.clone(), id.clone()), name)
}

fn choice(pick: BlockChoice, name: String) -> NewTabRow {
    NewTabRow {
        kind: NewTabRowKind::Existing(pick),
        name,
        says: String::new(),
        key: String::new(),
        hint: "",
        dimmed: None,
        divided: false,
        section: None,
    }
}
