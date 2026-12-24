//! A sidebar row's `···` overflow popover: holds the actions that didn't fit
//! inline on the row, plus "Customise sidebar actions…". Selection is kept by
//! identity across config reloads; if the selected action goes or changes what
//! it runs, nothing stays selected until the person moves.

use super::super::Workspace;
use super::button::QuickButton;
use super::spot::{ActionRow, PressedAt};
use crate::model::layout::Rect;
use crate::model::quick_actions::Surface;

/// Maximum inline quick-action buttons on a sidebar row at default width.
pub const INLINE_CAP: usize = 4;
/// Maximum inline quick-action buttons when the sidebar is narrower than
/// [`NARROW_SIDEBAR`].
pub const INLINE_CAP_NARROW: usize = 3;
/// Sidebar width below which a row caps inline buttons at
/// [`INLINE_CAP_NARROW`].
pub const NARROW_SIDEBAR: f32 = 220.0;

/// How many inline buttons fit on a sidebar row drawn inside `sidebar_width`.
pub fn inline_cap(sidebar_width: f32) -> usize {
    if sidebar_width < NARROW_SIDEBAR { INLINE_CAP_NARROW } else { INLINE_CAP }
}

/// How `buttons` split between the row's inline buttons and its `···`
/// overflow: `(inline, overflow)`. When `buttons.len() <= cap`, all are
/// inline and overflow is empty; otherwise `cap - 1` are inline and the rest
/// go under `···`.
pub fn split_inline(buttons: Vec<QuickButton>, cap: usize) -> (Vec<QuickButton>, Vec<QuickButton>) {
    if buttons.len() <= cap {
        return (buttons, Vec::new());
    }
    let keep = cap.saturating_sub(1);
    let mut inline = buttons;
    let overflow = inline.split_off(keep);
    (inline, overflow)
}

/// One row of the open `···` popover.
#[derive(Debug, Clone, PartialEq)]
pub enum MoreRow {
    /// An overflowed quick action.
    Action(Box<QuickButton>),
    /// "Customise sidebar actions…", opening Settings on that row's surface.
    Customise(Surface),
}

impl MoreRow {
    /// Its display label.
    pub fn name(&self) -> &str {
        match self {
            MoreRow::Action(b) => &b.name,
            MoreRow::Customise(_) => "Customise sidebar actions…",
        }
    }

    /// Whether `other` is the same choice and would do the same thing.
    pub fn same_as(&self, other: &MoreRow) -> bool {
        match (self, other) {
            (MoreRow::Action(a), MoreRow::Action(b)) => a.same_as(b),
            (MoreRow::Customise(a), MoreRow::Customise(b)) => a == b,
            _ => false,
        }
    }
}

/// A sidebar row's open `···` popover.
#[derive(Debug, Clone, PartialEq)]
pub struct MoreMenu {
    /// The row it was opened from.
    pub row: ActionRow,
    /// The `···` button's rect in logical window pixels (where the card
    /// anchors).
    pub anchor: Rect,
    /// The highlighted row, kept by identity across reloads.
    pub selected: Option<MoreRow>,
}

impl Workspace {
    /// The rows shown in `row`'s `···` popover now: the actions past the
    /// inline cap, followed by "Customise sidebar actions…". Empty if the row
    /// is gone or everything fits inline.
    pub fn more_menu_rows(&self, row: &ActionRow) -> Vec<MoreRow> {
        let surface = row.surface();
        let all = self.quick_buttons(surface, &PressedAt::Row(row.clone()));
        let sw = self.sidebar_shown().width().unwrap_or(self.win().sidebar_width);
        let (_, overflow) = split_inline(all, inline_cap(sw));
        if overflow.is_empty() {
            return Vec::new();
        }
        let mut rows: Vec<MoreRow> = overflow.into_iter().map(|b| MoreRow::Action(Box::new(b))).collect();
        rows.push(MoreRow::Customise(surface));
        rows
    }

    /// Open `row`'s `···` popover anchored at `anchor` (or close it if the
    /// same row's popover is already open).
    pub fn toggle_more_menu(&mut self, row: ActionRow, anchor: Rect) {
        if self.win().quick_more.as_ref().is_some_and(|m| m.row == row) {
            self.win_mut().quick_more = None;
            return;
        }
        let rows = self.more_menu_rows(&row);
        if rows.is_empty() {
            self.win_mut().quick_more = None;
            return;
        }
        self.win_mut().new_tab_menu = None;
        self.win_mut().pane_menu = None;
        self.win_mut().person_card = None;
        let selected = rows.into_iter().next();
        self.win_mut().quick_more = Some(MoreMenu { row, anchor, selected });
    }

    /// Close the open `···` popover, if any.
    pub fn close_more_menu(&mut self) {
        self.win_mut().quick_more = None;
    }

    /// Re-check the open `···` popover after a reload or resize: close it if
    /// its row is gone or everything fits inline; drop selection if the
    /// selected item disappeared or changed what it would run.
    pub fn settle_more_menu(&mut self) {
        let Some(menu) = self.win().quick_more.clone() else { return };
        let rows = self.more_menu_rows(&menu.row);
        if rows.is_empty() {
            self.win_mut().quick_more = None;
            return;
        }
        let kept = menu.selected.as_ref().and_then(|sel| rows.iter().find(|r| r.same_as(sel)).cloned());
        if let Some(open) = self.win_mut().quick_more.as_mut() {
            open.selected = kept;
        }
    }

    /// Index of the currently selected row in the open `···` popover.
    pub fn more_menu_selected_index(&self, rows: &[MoreRow]) -> Option<usize> {
        let sel = self.win().quick_more.as_ref()?.selected.as_ref()?;
        rows.iter().position(|r| r.same_as(sel))
    }

    /// Move the `···` popover's selection by `by`, wrapping.
    pub fn more_menu_step(&mut self, by: isize) {
        let Some(row) = self.win().quick_more.as_ref().map(|m| m.row.clone()) else { return };
        let rows = self.more_menu_rows(&row);
        if rows.is_empty() {
            self.win_mut().quick_more = None;
            return;
        }
        let next = match self.more_menu_selected_index(&rows) {
            Some(i) => (i as isize + by).rem_euclid(rows.len() as isize) as usize,
            None if by >= 0 => 0,
            None => rows.len() - 1,
        };
        if let Some(open) = self.win_mut().quick_more.as_mut() {
            open.selected = Some(rows[next].clone());
        }
    }

    /// Pick `index` (or the selected row when `None`) in the open `···`
    /// popover. Dimmed items keep the popover open and say why.
    pub fn more_menu_pick(&mut self, index: Option<usize>) -> Result<(), String> {
        let Some(menu) = self.win().quick_more.clone() else { return Ok(()) };
        let rows = self.more_menu_rows(&menu.row);
        let picked = match index {
            Some(i) => rows.get(i).cloned(),
            None => self.more_menu_selected_index(&rows).and_then(|i| rows.get(i).cloned()),
        };
        let Some(item) = picked else { return Ok(()) };
        match item {
            MoreRow::Customise(surface) => {
                self.win_mut().quick_more = None;
                self.open_quick_actions_settings(surface);
                Ok(())
            }
            MoreRow::Action(button) => {
                if let Some(dimmed) = &button.dimmed {
                    self.say(dimmed.why.clone());
                    return Err(dimmed.why.clone());
                }
                self.win_mut().quick_more = None;
                let res = self.run_quick_action(&button.placed, &PressedAt::Row(menu.row));
                if let Err(why) = &res {
                    self.say(why.clone());
                }
                res
            }
        }
    }
}
