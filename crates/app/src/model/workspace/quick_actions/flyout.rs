//! Hover and keyboard flyout submenus for quick action groups listed inside
//! an already-open menu (Tabs `+` dropdown, narrow pane-bar `⚡`, or sidebar
//! `···` overflow popover).

use super::super::Workspace;
use super::button::QuickButton;
use super::more::MoreRow;
use super::new_tab::NewTabRowKind;
use super::run::QuickOutcome;
use super::spot::PressedAt;
use crate::model::layout::Rect;
use crate::model::quick_actions::Placed;

/// A group flyout submenu open beside a parent menu (`NewTabMenu` or
/// `MoreMenu`).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupFlyout {
    /// The group action's handle.
    pub id: String,
    /// The parent group row's rect in logical window pixels.
    pub row_rect: Rect,
    /// Keyboard-selected sub-action inside the flyout (`Some` means keyboard
    /// navigation is inside the flyout).
    pub selected: Option<QuickButton>,
}

impl GroupFlyout {
    /// Index of the selected sub-action within `rows`.
    pub fn selected_index(&self, rows: &[QuickButton]) -> Option<usize> {
        let sel = self.selected.as_ref()?;
        rows.iter().position(|r| r.same_as(sel))
    }
}

impl Workspace {
    /// Open or clear the `+` menu's flyout when hovering row `index` at `rect`.
    pub fn hover_new_tab_row(&mut self, index: usize, rect: Rect) {
        let Some(machine) = self.win().new_tab_menu.as_ref().map(|m| m.machine.clone()) else { return };
        let rows = self.new_tab_rows(&machine);
        let group_id = rows.get(index).and_then(|row| match &row.kind {
            NewTabRowKind::QuickAction(b) if b.does.is_group() => group_id_of(&b.placed),
            _ => None,
        });
        let Some(id) = group_id else {
            self.clear_new_tab_flyout();
            return;
        };
        let at = PressedAt::NewTabMenu(machine);
        if self.group_buttons(&id, &at).is_empty() {
            self.clear_new_tab_flyout();
            return;
        }
        if let Some(menu) = self.win_mut().new_tab_menu.as_mut() {
            let keep = menu.flyout.as_ref().filter(|f| f.id == id).and_then(|f| f.selected.clone());
            menu.flyout = Some(GroupFlyout { id, row_rect: rect, selected: keep });
        }
    }

    /// Close the `+` menu's group flyout, if open.
    pub fn clear_new_tab_flyout(&mut self) {
        if let Some(menu) = self.win_mut().new_tab_menu.as_mut() {
            menu.flyout = None;
        }
    }

    /// Open a flyout for the currently selected group row in the `+` menu
    /// (keyboard `→` or `Enter`), focusing its first sub-action.
    pub fn open_selected_new_tab_flyout(&mut self, row_rect: Rect) -> bool {
        let Some(menu) = self.win().new_tab_menu.clone() else { return false };
        let rows = self.new_tab_rows(&menu.machine);
        let Some(idx) = Self::new_tab_selected_index(&menu, &rows) else { return false };
        let Some(id) = rows.get(idx).and_then(|row| match &row.kind {
            NewTabRowKind::QuickAction(b) if b.does.is_group() => group_id_of(&b.placed),
            _ => None,
        }) else {
            return false;
        };
        let at = PressedAt::NewTabMenu(menu.machine);
        let items = self.group_buttons(&id, &at);
        if items.is_empty() {
            self.say(crate::language::Said::AsSent("This group has no actions".into()));
            return true;
        }
        if let Some(open) = self.win_mut().new_tab_menu.as_mut() {
            open.flyout = Some(GroupFlyout { id, row_rect, selected: items.into_iter().next() });
        }
        true
    }

    /// Step selection inside the `+` menu's open flyout.
    pub fn new_tab_flyout_step(&mut self, by: isize) {
        let Some((machine, flyout)) =
            self.win().new_tab_menu.as_ref().and_then(|m| Some((m.machine.clone(), m.flyout.clone()?)))
        else {
            return;
        };
        let items = self.group_buttons(&flyout.id, &PressedAt::NewTabMenu(machine));
        let next = step_flyout(&flyout, &items, by);
        if let Some(open) = self.win_mut().new_tab_menu.as_mut() {
            match next {
                Some(sel) => {
                    if let Some(f) = open.flyout.as_mut() {
                        f.selected = Some(sel);
                    }
                }
                None => open.flyout = None,
            }
        }
    }

    /// Pick `checked` (or selected) inside the `+` menu's open flyout, refusing
    /// if the item changed on a reload (M1).
    pub fn new_tab_flyout_pick_checked(&mut self, checked: Option<(usize, u64)>) -> Result<QuickOutcome, String> {
        let Some((machine, flyout)) =
            self.win().new_tab_menu.as_ref().and_then(|m| Some((m.machine.clone(), m.flyout.clone()?)))
        else {
            return Ok(QuickOutcome::Done);
        };
        let at = PressedAt::NewTabMenu(machine);
        let items = self.group_buttons(&flyout.id, &at);
        let picked = match checked {
            Some((i, fp)) => {
                let Some(row) = items.get(i).filter(|r| r.fingerprint() == fp) else {
                    return Err("that quick action changed meanwhile".into());
                };
                Some(row.clone())
            }
            None => flyout.selected_index(&items).and_then(|i| items.get(i).cloned()),
        };
        let Some(button) = picked else { return Ok(QuickOutcome::Done) };
        if let Some(dimmed) = &button.dimmed {
            return Err(dimmed.why.clone());
        }
        self.check_menu_destination()?;
        self.win_mut().new_tab_menu = None;
        self.run_quick_action(&button.placed, &at)
    }

    /// Pick `index` (or selected) inside the `+` menu's open flyout.
    pub fn new_tab_flyout_pick(&mut self, index: Option<usize>) -> Result<QuickOutcome, String> {
        let checked = index.and_then(|i| {
            let m = self.win().new_tab_menu.as_ref()?;
            let f = m.flyout.as_ref()?;
            let items = self.group_buttons(&f.id, &PressedAt::NewTabMenu(m.machine.clone()));
            items.get(i).map(|r| (i, r.fingerprint()))
        });
        if index.is_some() && checked.is_none() {
            return Ok(QuickOutcome::Done);
        }
        self.new_tab_flyout_pick_checked(checked)
    }

    /// Open or clear the `···` / `⚡` popover's flyout when hovering row `index`.
    pub fn hover_more_row(&mut self, index: usize, rect: Rect) {
        let Some(from) = self.win().quick_more.as_ref().map(|m| m.from.clone()) else { return };
        let rows = self.more_menu_rows(&from);
        let group_id = rows.get(index).and_then(|row| match row {
            MoreRow::Action(b) if b.does.is_group() => group_id_of(&b.placed),
            _ => None,
        });
        let Some(id) = group_id else {
            self.clear_more_flyout();
            return;
        };
        if self.group_buttons(&id, &from.pressed_at()).is_empty() {
            self.clear_more_flyout();
            return;
        }
        if let Some(menu) = self.win_mut().quick_more.as_mut() {
            let keep = menu.flyout.as_ref().filter(|f| f.id == id).and_then(|f| f.selected.clone());
            menu.flyout = Some(GroupFlyout { id, row_rect: rect, selected: keep });
        }
    }

    /// Close the `···` / `⚡` popover's group flyout, if open.
    pub fn clear_more_flyout(&mut self) {
        if let Some(menu) = self.win_mut().quick_more.as_mut() {
            menu.flyout = None;
        }
    }

    /// Open a flyout for the currently selected group row in `···` / `⚡`.
    pub fn open_selected_more_flyout(&mut self, row_rect: Rect) -> bool {
        let Some(menu) = self.win().quick_more.clone() else { return false };
        let rows = self.more_menu_rows(&menu.from);
        let Some(idx) = self.more_menu_selected_index(&rows) else { return false };
        let Some(id) = rows.get(idx).and_then(|row| match row {
            MoreRow::Action(b) if b.does.is_group() => group_id_of(&b.placed),
            _ => None,
        }) else {
            return false;
        };
        let items = self.group_buttons(&id, &menu.from.pressed_at());
        if items.is_empty() {
            self.say(crate::language::Said::AsSent("This group has no actions".into()));
            return true;
        }
        if let Some(open) = self.win_mut().quick_more.as_mut() {
            open.flyout = Some(GroupFlyout { id, row_rect, selected: items.into_iter().next() });
        }
        true
    }

    /// Step selection inside the `···` / `⚡` popover's open flyout.
    pub fn more_flyout_step(&mut self, by: isize) {
        let Some((from, flyout)) =
            self.win().quick_more.as_ref().and_then(|m| Some((m.from.clone(), m.flyout.clone()?)))
        else {
            return;
        };
        let items = self.group_buttons(&flyout.id, &from.pressed_at());
        let next = step_flyout(&flyout, &items, by);
        if let Some(open) = self.win_mut().quick_more.as_mut() {
            match next {
                Some(sel) => {
                    if let Some(f) = open.flyout.as_mut() {
                        f.selected = Some(sel);
                    }
                }
                None => open.flyout = None,
            }
        }
    }

    /// Pick `checked` (or selected) inside the `···` / `⚡` popover's open
    /// flyout, refusing if the item changed on a reload (M1).
    pub fn more_flyout_pick_checked(&mut self, checked: Option<(usize, u64)>) -> Result<QuickOutcome, String> {
        let Some((from, flyout)) =
            self.win().quick_more.as_ref().and_then(|m| Some((m.from.clone(), m.flyout.clone()?)))
        else {
            return Ok(QuickOutcome::Done);
        };
        let at = from.pressed_at();
        let items = self.group_buttons(&flyout.id, &at);
        let picked = match checked {
            Some((i, fp)) => {
                let Some(row) = items.get(i).filter(|r| r.fingerprint() == fp) else {
                    return Err("that quick action changed meanwhile".into());
                };
                Some(row.clone())
            }
            None => flyout.selected_index(&items).and_then(|i| items.get(i).cloned()),
        };
        let Some(button) = picked else { return Ok(QuickOutcome::Done) };
        if let Some(dimmed) = &button.dimmed {
            return Err(dimmed.why.clone());
        }
        self.win_mut().quick_more = None;
        self.run_quick_action(&button.placed, &at)
    }

    /// Pick `index` (or selected) inside the `···` / `⚡` popover's open flyout.
    pub fn more_flyout_pick(&mut self, index: Option<usize>) -> Result<QuickOutcome, String> {
        let checked = index.and_then(|i| {
            let m = self.win().quick_more.as_ref()?;
            let f = m.flyout.as_ref()?;
            let items = self.group_buttons(&f.id, &m.from.pressed_at());
            items.get(i).map(|r| (i, r.fingerprint()))
        });
        if index.is_some() && checked.is_none() {
            return Ok(QuickOutcome::Done);
        }
        self.more_flyout_pick_checked(checked)
    }

    /// Re-check a flyout's selection after a config reload.
    pub(super) fn settle_flyout(&self, flyout: &mut Option<GroupFlyout>, at: &PressedAt) {
        let Some(open) = flyout.as_mut() else { return };
        let items = self.group_buttons(&open.id, at);
        if items.is_empty() {
            *flyout = None;
            return;
        }
        open.selected = open.selected.as_ref().and_then(|sel| items.iter().find(|r| r.same_as(sel)).cloned());
    }
}

fn group_id_of(placed: &Placed) -> Option<String> {
    match placed {
        Placed::Action(id) => Some(id.clone()),
        _ => None,
    }
}

fn step_flyout(flyout: &GroupFlyout, items: &[QuickButton], by: isize) -> Option<QuickButton> {
    if items.is_empty() {
        return None;
    }
    let next = match flyout.selected_index(items) {
        Some(i) => (i as isize + by).rem_euclid(items.len() as isize) as usize,
        None if by >= 0 => 0,
        None => items.len() - 1,
    };
    Some(items[next].clone())
}
