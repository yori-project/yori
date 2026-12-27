//! The `⋯` menu of an entry in Settings → Quick actions, and of one of the
//! person's own in what can be added.

use crate::model::layout::Rect;
use crate::model::quick_actions::{Landing, Lifted, Placed, QuickActions, Refusal, RowAt, Slot, Surface, Way};
use crate::model::workspace::Workspace;
use crate::model::workspace::quick_actions::{KeysIn, QuickOp, QuickPanel};

/// What a menu is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuOf {
    /// An entry of the surface.
    Row(RowAt),
    /// One of the person's own actions, wherever it is.
    Own(String),
}

impl MenuOf {
    pub(in crate::model::workspace::quick_actions) fn is_there(&self, file: &QuickActions, surface: Surface) -> bool {
        match self {
            MenuOf::Row(row) => file.has_row(surface, row),
            MenuOf::Own(handle) => file.find(handle).is_some(),
        }
    }
}

/// An open menu.
#[derive(Debug, Clone, PartialEq)]
pub struct RowMenu {
    /// Whose it is.
    pub of: MenuOf,
    /// The button it opened from.
    pub anchor: Rect,
    /// The row the keys are on.
    pub selected: usize,
}

/// What a row of the menu does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowCommand {
    /// Show its form, its name ready to type.
    Edit,
    /// Unpack the group.
    Ungroup,
    /// Put it in a new group.
    Wrap,
    /// Move it into this group.
    MoveInto(String),
    /// Move it out of its group.
    MoveOut,
    /// Take it off the list it is in.
    Remove,
    /// Delete the action.
    Delete,
}

/// A row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    /// What it says.
    pub words: String,
    /// What it does.
    pub command: RowCommand,
    /// Why it can't now.
    pub refused: Option<Refusal>,
    /// Whether a line goes above it.
    pub divided: bool,
}

impl Workspace {
    /// Open the menu of `of` from the button at `anchor`, or close it if it
    /// is that one's already.
    pub fn toggle_quick_row_menu(&mut self, of: MenuOf, anchor: Rect) {
        self.version += 1;
        let open = self.quick_actions.menu.take();
        if open.is_none_or(|m| m.of != of) {
            self.quick_actions.menu = Some(RowMenu { of, anchor, selected: 0 });
        }
    }

    /// The rows of the open menu.
    pub fn quick_row_menu_items(&self) -> Vec<MenuItem> {
        match self.quick_actions.menu.as_ref().map(|m| &m.of) {
            Some(MenuOf::Row(row)) => self.menu_of_row(row),
            Some(MenuOf::Own(_)) => vec![item("Edit", RowCommand::Edit), divided(delete_everywhere())],
            None => Vec::new(),
        }
    }

    fn menu_of_row(&self, row: &RowAt) -> Vec<MenuItem> {
        let (file, surface) = (&self.quick_actions.file, self.quick_actions.surface);
        let mut items = vec![item("Edit", RowCommand::Edit)];
        if file.is_group(&row.placed) {
            items.push(item("Ungroup", RowCommand::Ungroup));
        } else {
            items.push(divided(item("Put in a new group", RowCommand::Wrap)));
            items.extend(self.groups_to_join(row));
        }
        if let Some(parent) = &row.parent {
            let words = format!("Move out of {}", file.place_name(surface, Some(parent)));
            let refused = file.after_group(surface, parent).err();
            items.push(MenuItem { refused, ..item(&words, RowCommand::MoveOut) });
        }
        let from = file.place_name(surface, row.parent.as_deref());
        items.push(divided(item(&format!("Remove from {from}"), RowCommand::Remove)));
        if file.own(&row.placed).is_some() {
            items.push(delete_everywhere());
        }
        items
    }

    /// The other groups of the surface `row` could go in.
    fn groups_to_join(&self, row: &RowAt) -> Vec<MenuItem> {
        let (file, surface) = (&self.quick_actions.file, self.quick_actions.surface);
        let lifted = Lifted::Row(row.clone());
        let others = file.items(surface, None).iter().filter(|p| file.is_group(p));
        let into = |group: &Placed| {
            let Placed::Action(handle) = group else { return None };
            if row.parent.as_ref() == Some(handle) {
                return None;
            }
            let words = format!("Move into {}", file.place_name(surface, Some(handle)));
            let refused = file.why_not(surface, &lifted, Some(handle));
            Some(MenuItem { refused, ..item(&words, RowCommand::MoveInto(handle.clone())) })
        };
        others.filter_map(into).collect()
    }

    /// Move the keys to the next row of the menu that can be picked.
    pub fn step_quick_row_menu(&mut self, way: Way) {
        let items = self.quick_row_menu_items();
        let Some(menu) = self.quick_actions.menu.as_mut() else { return };
        let n = items.len();
        let step = if way == Way::Down { 1 } else { n.saturating_sub(1) };
        let places = (1..=n).map(|i| (menu.selected + i * step) % n);
        if let Some(next) = places.into_iter().find(|i| items[*i].refused.is_none()) {
            menu.selected = next;
        }
        self.version += 1;
    }

    /// Pick row `index` of the menu, or the one the keys are on.
    pub fn pick_quick_row_menu(&mut self, index: Option<usize>) {
        let items = self.quick_row_menu_items();
        let Some(menu) = self.quick_actions.menu.take() else { return };
        self.version += 1;
        let Some(item) = items.into_iter().nth(index.unwrap_or(menu.selected)).filter(|i| i.refused.is_none()) else {
            return;
        };
        match menu.of {
            MenuOf::Row(row) => self.run_row_command(row, item.command),
            MenuOf::Own(handle) if item.command == RowCommand::Delete => self.ask_to_delete_quick_action(&handle),
            MenuOf::Own(handle) => self.show_quick_panel(QuickPanel::Own(handle)),
        }
    }

    /// Do `command` to the entry `row`.
    pub fn run_row_command(&mut self, row: RowAt, command: RowCommand) {
        let surface = self.quick_actions.surface;
        let land = |landing| QuickOp::Land { surface, lifted: Lifted::Row(row.clone()), landing };
        let op = match (command, &row.placed) {
            (RowCommand::Edit, _) => return self.edit_quick_row(row),
            (RowCommand::Wrap, _) => QuickOp::Wrap(surface, row),
            (RowCommand::MoveInto(group), _) => {
                let index = self.quick_actions.file.items(surface, Some(&group)).len();
                self.quick_actions.shut.remove(&group);
                land(Landing::At(Slot { parent: Some(group), index }))
            }
            (RowCommand::MoveOut, _) => QuickOp::MoveOut(surface, row),
            (RowCommand::Remove, _) => land(Landing::Away),
            (RowCommand::Ungroup, Placed::Action(group)) => QuickOp::Ungroup(surface, group.clone()),
            (RowCommand::Delete, Placed::Action(handle)) => {
                let handle = handle.clone();
                return self.ask_to_delete_quick_action(&handle);
            }
            (RowCommand::Ungroup | RowCommand::Delete, _) => return,
        };
        self.quick_action_op(op);
    }

    /// Show the form of `row`, with its name ready to be typed over.
    pub fn edit_quick_row(&mut self, row: RowAt) {
        self.show_quick_panel(QuickPanel::Row(row));
        if let Some(draft) = self.quick_actions.draft.as_mut().filter(|d| !d.is_new()) {
            draft.label.editor.select_all();
            self.quick_actions.keys = KeysIn::Name;
        }
    }
}

fn item(words: &str, command: RowCommand) -> MenuItem {
    MenuItem { words: words.into(), command, refused: None, divided: false }
}

fn divided(item: MenuItem) -> MenuItem {
    MenuItem { divided: true, ..item }
}

fn delete_everywhere() -> MenuItem {
    item("Delete everywhere…", RowCommand::Delete)
}
