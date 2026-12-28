//! Overflow quick-actions popover: serves both a sidebar row's `···` button
//! (overflowed actions past the inline cap) and a narrow pane bar's `⚡`
//! button (all pane-bar quick actions), plus "Customise…". Selection is kept
//! by identity across config reloads; if the selected action goes or changes
//! what it runs, nothing stays selected until the person moves.

use super::super::Workspace;
use super::button::QuickButton;
use super::flyout::GroupFlyout;
use super::run::QuickOutcome;
use super::spot::{ActionRow, PressedAt};
use crate::model::blocks::Block;
use crate::model::layout::{PaneId, Rect};
use crate::model::quick_actions::{Placed, Surface};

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

/// Where an overflow popover was opened from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoreAnchor {
    /// A sidebar row's `···` button.
    Row(ActionRow),
    /// A narrow pane bar's `⚡` button.
    Pane(PaneId),
    /// A narrow top bar's `⚡` button beside `⌘K`.
    TopBar,
}

impl MoreAnchor {
    /// Which surface its actions come from.
    pub fn surface(&self) -> Surface {
        match self {
            MoreAnchor::Row(row) => row.surface(),
            MoreAnchor::Pane(_) => Surface::PaneBar,
            MoreAnchor::TopBar => Surface::TopBar,
        }
    }

    /// As a [`PressedAt`] for running an action.
    pub fn pressed_at(&self) -> PressedAt {
        match self {
            MoreAnchor::Row(row) => PressedAt::Row(row.clone()),
            MoreAnchor::Pane(pane) => PressedAt::PaneBar(*pane),
            MoreAnchor::TopBar => PressedAt::TopBar,
        }
    }
}

/// One row of the open overflow popover.
#[derive(Debug, Clone, PartialEq)]
pub enum MoreRow {
    /// A quick action.
    Action(Box<QuickButton>),
    /// "Customise …", opening Settings on that surface.
    Customise(Surface),
}

impl MoreRow {
    /// Its display label.
    pub fn name(&self) -> &str {
        match self {
            MoreRow::Action(b) => &b.name,
            MoreRow::Customise(Surface::TopBar) => "Customise top bar actions…",
            MoreRow::Customise(Surface::PaneBar) => "Customise pane bar actions…",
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

    /// Stable fingerprint verifying clicks against reloads (M1).
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        match self {
            MoreRow::Action(b) => {
                0u8.hash(&mut h);
                b.fingerprint().hash(&mut h);
            }
            MoreRow::Customise(surface) => {
                1u8.hash(&mut h);
                surface.hash(&mut h);
            }
        }
        h.finish()
    }
}

/// An open `···` or `⚡` quick-actions popover.
#[derive(Debug, Clone, PartialEq)]
pub struct MoreMenu {
    /// The row or pane it was opened from.
    pub from: MoreAnchor,
    /// The trigger button's rect in logical window pixels.
    pub anchor: Rect,
    /// The highlighted row, kept by identity across reloads.
    pub selected: Option<MoreRow>,
    /// Open group flyout submenu beside this popover.
    pub flyout: Option<GroupFlyout>,
}

impl Workspace {
    /// The rows shown in `from`'s popover now, followed by "Customise…".
    /// Empty if the row/pane is gone or nothing overflows.
    pub fn more_menu_rows(&self, from: &MoreAnchor) -> Vec<MoreRow> {
        let surface = from.surface();
        let all = self.quick_buttons(surface, &from.pressed_at());
        let listed = match from {
            MoreAnchor::Row(_) => {
                let sw = self.row_width().unwrap_or(self.win().sidebar_width);
                let (_, overflow) = split_inline(all, inline_cap(sw));
                overflow
            }
            MoreAnchor::Pane(_) | MoreAnchor::TopBar => all,
        };
        if listed.is_empty() {
            return Vec::new();
        }
        let mut rows: Vec<MoreRow> = listed.into_iter().map(|b| MoreRow::Action(Box::new(b))).collect();
        rows.push(MoreRow::Customise(surface));
        rows
    }

    /// How wide the first list with rows that have buttons is, unfolded.
    fn row_width(&self) -> Option<f32> {
        let list = self.list_ids(&[Block::Machines, Block::Files]).into_iter().next()?;
        self.outside().get(&list)?.open().map(|spot| spot.slot.w)
    }

    /// Open `from`'s popover anchored at `anchor` (or close it if the same
    /// trigger is already open).
    pub fn toggle_more_menu(&mut self, from: MoreAnchor, anchor: Rect) {
        if self.win().quick_more.as_ref().is_some_and(|m| m.from == from) {
            self.win_mut().quick_more = None;
            return;
        }
        let rows = self.more_menu_rows(&from);
        if rows.is_empty() {
            self.win_mut().quick_more = None;
            return;
        }
        self.win_mut().new_tab_menu = None;
        self.win_mut().quick_group = None;
        self.win_mut().pane_menu = None;
        self.win_mut().person_card = None;
        let selected = rows.into_iter().next();
        self.win_mut().quick_more = Some(MoreMenu { from, anchor, selected, flyout: None });
    }

    /// Close the open overflow popover, if any.
    pub fn close_more_menu(&mut self) {
        self.win_mut().quick_more = None;
    }

    /// Re-check the open popover after a reload or resize: close it if its
    /// row/pane is gone or nothing overflows; drop selection if the selected
    /// item disappeared or changed what it would run.
    pub fn settle_more_menu(&mut self) {
        let Some(menu) = self.win().quick_more.clone() else { return };
        let rows = self.more_menu_rows(&menu.from);
        if rows.is_empty() {
            self.win_mut().quick_more = None;
            return;
        }
        let kept = menu.selected.as_ref().and_then(|sel| rows.iter().find(|r| r.same_as(sel)).cloned());
        let mut flyout = menu.flyout.clone();
        self.settle_flyout(&mut flyout, &menu.from.pressed_at());
        if let Some(open) = self.win_mut().quick_more.as_mut() {
            open.selected = kept;
            open.flyout = flyout;
        }
    }

    /// Index of the currently selected row in the open popover.
    pub fn more_menu_selected_index(&self, rows: &[MoreRow]) -> Option<usize> {
        let sel = self.win().quick_more.as_ref()?.selected.as_ref()?;
        rows.iter().position(|r| r.same_as(sel))
    }

    /// Move the popover's selection by `by`, wrapping.
    pub fn more_menu_step(&mut self, by: isize) {
        let Some(from) = self.win().quick_more.as_ref().map(|m| m.from.clone()) else { return };
        let rows = self.more_menu_rows(&from);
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

    /// Pick `checked` (or the selected row when `None`) in the open popover,
    /// refusing if the row changed on a reload (M1).
    pub fn more_menu_pick_checked(
        &mut self,
        checked: Option<(usize, u64)>,
        row_rect: Option<Rect>,
    ) -> Result<QuickOutcome, String> {
        let Some(menu) = self.win().quick_more.clone() else { return Ok(QuickOutcome::Done) };
        let rows = self.more_menu_rows(&menu.from);
        let picked = match checked {
            Some((i, fp)) => {
                let Some(row) = rows.get(i).filter(|r| r.fingerprint() == fp) else {
                    return Err("that quick action changed meanwhile".into());
                };
                Some(row.clone())
            }
            None => self.more_menu_selected_index(&rows).and_then(|i| rows.get(i).cloned()),
        };
        let Some(item) = picked else { return Ok(QuickOutcome::Done) };
        match item {
            MoreRow::Customise(surface) => {
                self.win_mut().quick_more = None;
                self.open_quick_actions_settings(surface);
                Ok(QuickOutcome::Done)
            }
            MoreRow::Action(button) => self.pick_more_action(&menu, *button, row_rect),
        }
    }

    fn pick_more_action(
        &mut self,
        menu: &MoreMenu,
        button: QuickButton,
        row_rect: Option<Rect>,
    ) -> Result<QuickOutcome, String> {
        if let Some(dimmed) = &button.dimmed {
            return Err(dimmed.why.clone());
        }
        if button.does.is_group() {
            if let Placed::Action(id) = &button.placed {
                let items = self.group_buttons(id, &menu.from.pressed_at());
                if let Some(open) = self.win_mut().quick_more.as_mut() {
                    let rect = row_rect.or_else(|| open.flyout.as_ref().map(|f| f.row_rect)).unwrap_or(open.anchor);
                    open.flyout =
                        Some(GroupFlyout { id: id.clone(), row_rect: rect, selected: items.into_iter().next() });
                }
            }
            return Ok(QuickOutcome::Done);
        }
        self.win_mut().quick_more = None;
        self.run_quick_action(&button.placed, &menu.from.pressed_at())
    }

    /// Pick `index` (or the selected row when `None`) in the open popover.
    pub fn more_menu_pick(&mut self, index: Option<usize>) -> Result<QuickOutcome, String> {
        let Some(menu) = self.win().quick_more.clone() else { return Ok(QuickOutcome::Done) };
        let rows = self.more_menu_rows(&menu.from);
        let checked = index.and_then(|i| rows.get(i).map(|r| (i, r.fingerprint())));
        if index.is_some() && checked.is_none() {
            return Ok(QuickOutcome::Done);
        }
        self.more_menu_pick_checked(checked, None)
    }
}
