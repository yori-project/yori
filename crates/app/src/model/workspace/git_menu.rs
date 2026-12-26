//! The window's side of what opens over a changes view:
//! the git menu and its submenus, the pickers, and the field under the
//! header. Their keys and clicks never reach a program; a picked row goes
//! to `git_actions`, which asks git.

use super::Workspace;
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::changes::{GitDone, GitJob};
use crate::model::git_actions::Over;
use crate::model::git_menu::navigation::{GitMenu, Pressed};
use crate::model::git_menu::{Entry, Hit};
use crate::model::git_picker::Picker;
use crate::model::layout::PaneId;

impl Workspace {
    fn over_mut(&mut self) -> Option<(PaneId, &mut Over)> {
        let pane = self.layout.focused()?;
        self.changes.get_mut(&pane)?.actions.over.as_mut().map(|over| (pane, over))
    }

    /// Close the git menu or the picker open over the focused changes view.
    pub fn close_git_over(&mut self) {
        if let Some(view) = self.layout.focused().and_then(|p| self.changes.get_mut(&p)) {
            view.actions.over = None;
        }
    }

    /// Open the git menu of `pane`'s changes view, under its "⋯" button.
    pub fn open_git_menu(&mut self, pane: PaneId) -> Result<(), Said> {
        self.focus(pane);
        let view = self.changes.get_mut(&pane).ok_or_else(refusals::changes_closed)?;
        view.editing = false;
        view.actions.field = None;
        view.actions.over = Some(Over::Menu(GitMenu::default()));
        Ok(())
    }

    /// Open `picker` over `pane`'s view, its branches asked for if it
    /// lists them.
    pub(super) fn open_picker(&mut self, pane: PaneId, picker: Picker) {
        let Some(view) = self.changes.get_mut(&pane) else { return };
        let job = picker.wants_branches().then(|| GitJob::Branches { folder: view.folder.clone() });
        let machine = view.machine.clone();
        view.actions.over = Some(Over::Picker(picker));
        self.push_jobs(Some(pane), &machine, job);
    }

    /// Branches came back that the branch switcher didn't ask for: the
    /// ones asked for the picker over `pane`'s view, if it still waits.
    pub(super) fn picker_heard(&mut self, pane: Option<PaneId>, result: Result<GitDone, Said>) {
        let over = pane.and_then(|p| self.changes.get_mut(&p)).and_then(|v| v.actions.over.as_mut());
        let Some(Over::Picker(picker)) = over else { return };
        if picker.wants_branches() {
            picker.on_branches(result.and_then(|done| match done {
                GitDone::Branches(b) => Ok(b),
                other => Err(other.unexpected()),
            }));
        }
    }

    /// A key in the focused changes view (its chord's name, and the text
    /// it types): the field under its header takes it while it's open,
    /// else the view's own keys. Whether it was taken.
    pub fn view_key(&mut self, key: Option<&str>, text: &str) -> bool {
        let field = self.layout.focused().is_some_and(|pane| self.git_field_key(pane, key, text));
        field || self.changes_key(key, text)
    }

    /// A key while the git menu or a picker is open, as its chord's name
    /// and the text it types.
    pub fn git_over_key(&mut self, key: Option<&str>, text: &str) {
        match self.git_over() {
            Some((_, Over::Menu(_))) => self.git_menu_key(key),
            Some((_, Over::Picker(_))) => self.git_picker_key(key, text),
            None => {}
        }
    }

    /// The menu's keys: the arrows move, → or Enter opens a submenu
    /// or picks, ← or Escape closes the submenu, then the menu.
    fn git_menu_key(&mut self, key: Option<&str>) {
        let Some(pane) = self.layout.focused() else { return };
        let Some(view) = self.changes.get(&pane) else { return };
        let Some(Over::Menu(mut menu)) = view.actions.over.clone() else { return };
        let pressed = menu.key(view, key.unwrap_or_default());
        if let Some(view) = self.changes.get_mut(&pane) {
            view.actions.over = Some(Over::Menu(menu));
        }
        match pressed {
            Pressed::Stay => {}
            Pressed::Pick => self.git_menu_pick(None),
            Pressed::Close => self.close_git_over(),
        }
    }

    /// Pick the menu's row at `at` (`(in the submenu, its place)`; the row
    /// the keys are on for `None`): a submenu's row opens it; any other
    /// closes the menu and runs, a refusal said under the header. A dimmed
    /// row does nothing and the menu stays.
    fn git_menu_pick(&mut self, at: Option<(bool, usize)>) {
        let Some(pane) = self.layout.focused() else { return };
        let Some(view) = self.changes.get_mut(&pane) else { return };
        let Some(Over::Menu(mut menu)) = view.actions.over.clone() else { return };
        let Some(row) = menu.row(view, at).filter(|r| r.reason.is_none()) else { return };
        if let Entry::Open(sub) = row.entry {
            menu.open_sub(view, sub, at.is_none());
            view.actions.over = Some(Over::Menu(menu));
            return;
        }
        view.actions.over = None;
        if let Err(why) = self.run_entry(pane, row.entry) {
            self.refuse_action(pane, why);
        }
    }

    /// The pointer moved onto `hit` of the git menu: a submenu's row opens
    /// it beside the row.
    pub fn git_menu_hover(&mut self, hit: &Hit) {
        let Hit::Row { sub: false, index, .. } = hit else { return };
        let Some(pane) = self.layout.focused() else { return };
        let Some(view) = self.changes.get(&pane) else { return };
        let Some(Over::Menu(mut menu)) = view.actions.over.clone() else { return };
        menu.hover(view, *index);
        if let Some(view) = self.changes.get_mut(&pane) {
            view.actions.over = Some(Over::Menu(menu));
        }
    }

    /// A click on `hit` while the git menu or a picker is open: a row
    /// picks, a click outside closes it.
    pub fn git_over_click(&mut self, hit: Option<Hit>) {
        match hit {
            Some(Hit::Row { sub, index, .. }) => self.git_menu_pick(Some((sub, index))),
            Some(Hit::Pick(row)) => self.git_picker_pick(Some(row)),
            Some(Hit::Card) => {}
            Some(Hit::Outside) | None => self.close_git_over(),
        }
    }

    /// A picker's keys: the arrows move, Enter picks, Escape closes, and
    /// anything typed filters.
    fn git_picker_key(&mut self, key: Option<&str>, text: &str) {
        let Some((_, Over::Picker(picker))) = self.over_mut() else { return };
        match key {
            Some("escape") => self.close_git_over(),
            Some("enter") => self.git_picker_pick(None),
            Some("up") => picker.step(-1),
            Some("down") => picker.step(1),
            Some("backspace") => picker.backspace(),
            Some("tab") => {}
            _ => picker.type_text(text),
        }
    }

    /// Pick the picker's row `row` among those shown (the one the keys
    /// are on for `None`): it closes, and what it was for runs.
    fn git_picker_pick(&mut self, row: Option<usize>) {
        let Some((pane, Over::Picker(picker))) = self.over_mut() else { return };
        if let Some(row) = row {
            picker.selected = row;
        }
        let Some(item) = picker.picked().cloned() else { return };
        let purpose = picker.purpose;
        self.close_git_over();
        if let Err(why) = self.picked(pane, purpose, &item.value) {
            self.refuse_action(pane, why);
        }
    }

    /// A paste into the picker's filter or the field under the header,
    /// its first line as typed. Whether one took it.
    pub(super) fn paste_into_git_actions(&mut self, line: &str) -> bool {
        if let Some((_, Over::Picker(picker))) = self.over_mut() {
            picker.type_text(line);
            return true;
        }
        let field = self.layout.focused().and_then(|p| self.changes.get_mut(&p)).and_then(|v| v.actions.field.as_mut());
        field.map(|f| f.type_text(line)).is_some()
    }

    /// A key in `pane`'s view while its field under the header is open
    /// (a stash's message, a branch's new name): Enter runs it, Escape
    /// doesn't. Whether the field took the key.
    fn git_field_key(&mut self, pane: PaneId, key: Option<&str>, text: &str) -> bool {
        let Some(field) = self.changes.get_mut(&pane).and_then(|v| v.actions.field.as_mut()) else { return false };
        match key {
            Some("escape") => self.changes.get_mut(&pane).map_or((), |v| v.actions.field = None),
            Some("enter") => {
                let action = field.action();
                let queued = action.and_then(|action| self.queue_action(pane, action));
                match queued {
                    Ok(()) => self.changes.get_mut(&pane).map_or((), |v| v.actions.field = None),
                    Err(why) => self.refuse_action(pane, why),
                }
            }
            Some("backspace") => drop(field.text.pop()),
            _ => field.type_text(text),
        }
        true
    }
}

#[cfg(test)]
mod tests;
