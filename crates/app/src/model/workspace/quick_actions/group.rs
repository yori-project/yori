//! Hover-to-open and click-to-pin vertical dropdowns for quick action groups
//! (`kind = "group"`) placed on pane bars and sidebar rows (M5v Q13).

use super::super::Workspace;
use super::button::QuickButton;
use super::more::MoreAnchor;
use super::run::QuickOutcome;
use super::spot::{ActionRow, PressedAt};
use crate::model::layout::Rect;
use crate::model::quick_actions::Does;

/// An open vertical dropdown for a quick action group placed directly on a
/// pane bar or sidebar row.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupMenu {
    /// The group action's handle.
    pub id: String,
    /// Where its trigger sits (pane bar or sidebar row).
    pub at: PressedAt,
    /// The trigger button's rect in logical window pixels.
    pub anchor: Rect,
    /// True when clicked open (takes keyboard and outside-click dismissal);
    /// false when hover-opened (closes as soon as the pointer leaves).
    pub pinned: bool,
    /// Keyboard-highlighted sub-action, kept by identity across reloads.
    pub selected: Option<QuickButton>,
}

impl Workspace {
    /// Display label for quick action group `id`.
    pub fn group_label(&self, id: &str) -> Option<String> {
        let action = self.quick_actions.file.find(id)?;
        action.definition.does.is_group().then(|| action.definition.label.clone())
    }

    /// Resolve the sub-actions of group `id` at `at`, preserving order and
    /// respecting each member's `machines` filter and dimming rules.
    pub fn group_buttons(&self, id: &str, at: &PressedAt) -> Vec<QuickButton> {
        let Some(spot) = self.spot(at) else { return Vec::new() };
        let Some(action) = self.quick_actions.file.find(id) else { return Vec::new() };
        if !action.definition.machines.include(&spot.on) {
            return Vec::new();
        }
        let Does::Group { items, .. } = &action.definition.does else { return Vec::new() };
        items
            .iter()
            .filter_map(|placed| self.button_at(placed, &spot))
            .filter(|button| !button.does.is_group())
            .collect()
    }

    /// Whether `row` currently has an open `···` overflow popover or group
    /// dropdown (used to keep the row's hover buttons visible).
    pub fn row_has_quick_menu(&self, row: &ActionRow) -> bool {
        let win = self.win();
        let more = win.quick_more.as_ref().is_some_and(|m| m.from == MoreAnchor::Row(row.clone()));
        let group = win.quick_group.as_ref().is_some_and(|g| g.at == PressedAt::Row(row.clone()));
        more || group
    }

    /// Open `id`'s group dropdown on hover (`pinned = false`). Ignored while a
    /// blocking overlay is open or if the group has no visible sub-actions.
    pub fn hover_group_menu(&mut self, id: String, at: PressedAt, anchor: Rect) {
        if self.has_blocking_overlay_for_hover() {
            return;
        }
        if let Some(open) = self.win_mut().quick_group.as_mut()
            && open.id == id
            && open.at == at
        {
            open.anchor = anchor;
            return;
        }
        if self.group_buttons(&id, &at).is_empty() {
            return;
        }
        self.win_mut().quick_group = Some(GroupMenu { id, at, anchor, pinned: false, selected: None });
    }

    /// Click on a group button: pin it open (or close it if already pinned).
    pub fn toggle_group_menu(&mut self, id: String, at: PressedAt, anchor: Rect) {
        if self.win().quick_group.as_ref().is_some_and(|g| g.pinned && g.id == id && g.at == at) {
            self.win_mut().quick_group = None;
            return;
        }
        let rows = self.group_buttons(&id, &at);
        if rows.is_empty() {
            self.say(crate::language::Said::AsSent("This group has no actions".into()));
            self.win_mut().quick_group = None;
            return;
        }
        self.win_mut().new_tab_menu = None;
        self.win_mut().quick_more = None;
        self.win_mut().pane_menu = None;
        self.win_mut().person_card = None;
        let selected = rows.into_iter().next();
        self.win_mut().quick_group = Some(GroupMenu { id, at, anchor, pinned: true, selected });
    }

    /// Close a hover-opened group dropdown (leaves a clicked/pinned one open).
    pub fn close_hover_group_menu(&mut self) {
        if self.win().quick_group.as_ref().is_some_and(|g| !g.pinned) {
            self.win_mut().quick_group = None;
        }
    }

    /// Close the open group dropdown unconditionally.
    pub fn close_group_menu(&mut self) {
        self.win_mut().quick_group = None;
    }

    /// Re-check the open group dropdown after a reload or resize.
    pub fn settle_group_menu(&mut self) {
        let Some(menu) = self.win().quick_group.clone() else { return };
        let rows = self.group_buttons(&menu.id, &menu.at);
        if rows.is_empty() {
            self.win_mut().quick_group = None;
            return;
        }
        let kept = menu.selected.as_ref().and_then(|sel| rows.iter().find(|r| r.same_as(sel)).cloned());
        if let Some(open) = self.win_mut().quick_group.as_mut() {
            open.selected = kept;
        }
    }

    /// Index of the currently selected row in the open group dropdown.
    pub fn group_menu_selected_index(&self, rows: &[QuickButton]) -> Option<usize> {
        let sel = self.win().quick_group.as_ref()?.selected.as_ref()?;
        rows.iter().position(|r| r.same_as(sel))
    }

    /// Step keyboard selection inside a pinned group dropdown.
    pub fn group_menu_step(&mut self, by: isize) {
        let Some(menu) = self.win().quick_group.clone() else { return };
        let rows = self.group_buttons(&menu.id, &menu.at);
        if rows.is_empty() {
            self.win_mut().quick_group = None;
            return;
        }
        let next = match self.group_menu_selected_index(&rows) {
            Some(i) => (i as isize + by).rem_euclid(rows.len() as isize) as usize,
            None if by >= 0 => 0,
            None => rows.len() - 1,
        };
        if let Some(open) = self.win_mut().quick_group.as_mut() {
            open.selected = Some(rows[next].clone());
        }
    }

    /// Pick `index` (or the keyboard-selected row) in the open group dropdown.
    /// When `checked` is given, refuses if the row changed on a reload (M1).
    pub fn group_menu_pick_checked(&mut self, checked: Option<(usize, u64)>) -> Result<QuickOutcome, String> {
        let Some(menu) = self.win().quick_group.clone() else { return Ok(QuickOutcome::Done) };
        let rows = self.group_buttons(&menu.id, &menu.at);
        let picked = match checked {
            Some((i, fp)) => {
                let Some(row) = rows.get(i).filter(|r| r.fingerprint() == fp) else {
                    return Err("that quick action changed meanwhile".into());
                };
                Some(row.clone())
            }
            None => self.group_menu_selected_index(&rows).and_then(|i| rows.get(i).cloned()),
        };
        let Some(button) = picked else { return Ok(QuickOutcome::Done) };
        if let Some(dimmed) = &button.dimmed {
            return Err(dimmed.why.clone());
        }
        self.win_mut().quick_group = None;
        self.run_quick_action(&button.placed, &menu.at)
    }

    /// Pick `index` (or the keyboard-selected row) in the open group dropdown.
    pub fn group_menu_pick(&mut self, index: Option<usize>) -> Result<QuickOutcome, String> {
        let Some(menu) = self.win().quick_group.clone() else { return Ok(QuickOutcome::Done) };
        let rows = self.group_buttons(&menu.id, &menu.at);
        let checked = index.and_then(|i| rows.get(i).map(|r| (i, r.fingerprint())));
        if index.is_some() && checked.is_none() {
            return Ok(QuickOutcome::Done);
        }
        self.group_menu_pick_checked(checked)
    }

    fn has_blocking_overlay_for_hover(&self) -> bool {
        self.has_modal_overlay() || self.has_menu_overlay()
    }

    fn has_modal_overlay(&self) -> bool {
        let win = self.win();
        win.prompt.is_some()
            || win.jump.is_some()
            || win.share.is_some()
            || win.ssh_card.is_some()
            || win.agent_picker.is_some()
            || self.connect_here()
    }

    fn has_menu_overlay(&self) -> bool {
        let win = self.win();
        win.new_tab_menu.is_some()
            || win.quick_more.is_some()
            || win.pane_menu.is_some()
            || win.person_card.is_some()
            || win.dropdown.is_some()
            || win.switcher.is_some()
            || self.git_over().is_some()
            || matches!(self.section_menu(), crate::model::workspace::SectionMenu::Open { .. })
    }
}
