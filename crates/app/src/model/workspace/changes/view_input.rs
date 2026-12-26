//! Clicks, keys and scrolling in a changes view, its message field included.

use super::super::Workspace;
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::changes::{DiffLayout, Hit, List, Row, View};
use crate::model::commands::Git;
use crate::model::layout::PaneId;

/// The most a commit message typed in the view may be, in characters.
pub(super) const MESSAGE: usize = 4_000;

impl Workspace {
    /// A click on `hit` in the changes view `pane`.
    pub fn changes_click(&mut self, pane: PaneId, hit: Hit) {
        self.focus(pane);
        let result = if self.git_actions_click(pane, &hit) { Ok(()) } else { self.click(pane, hit) };
        if let Err(why) = result
            && let Some(v) = self.changes.get_mut(&pane)
        {
            v.said = Some(crate::model::changes::WriteLine { ok: false, text: why });
        }
    }

    fn click(&mut self, pane: PaneId, hit: Hit) -> Result<(), Said> {
        if !matches!(hit, Hit::Message)
            && let Some(v) = self.changes.get_mut(&pane)
        {
            v.editing = false;
        }
        match hit {
            Hit::Branch => self.open_switcher(Some(pane)),
            Hit::Compare(c) => {
                self.set_compare(pane, c);
                Ok(())
            }
            Hit::File(list, path) => {
                Ok(self.changes.get_mut(&pane).ok_or_else(refusals::changes_closed)?.select(list, &path)?)
            }
            Hit::Check(list, path) => {
                let write = self.changes[&pane].file_write(list, &path)?;
                self.queue_write(pane, write)
            }
            Hit::Message => {
                if let Some(v) = self.changes.get_mut(&pane) {
                    v.editing = true;
                }
                Ok(())
            }
            Hit::Commit => {
                let v = &self.changes[&pane];
                if v.staged_count() == 0 {
                    return Err(refusals::nothing_staged().into());
                }
                self.git_command(Git::Commit, &[])
            }
            Hit::Layout(l) => {
                self.set_diff_layout(l);
                Ok(())
            }
            Hit::StageFile => {
                let v = &self.changes[&pane];
                let (list, file) = v.file().ok_or_else(refusals::no_file_shown)?;
                let write = v.file_write(list, &file.path.clone())?;
                self.queue_write(pane, write)
            }
            Hit::StageHunk(i) => {
                let v = self.changes.get_mut(&pane).ok_or_else(refusals::changes_closed)?;
                v.hunk = i;
                let (list, file) = v.file().ok_or_else(refusals::no_file_shown)?;
                let write = v.hunk_write(list, &file.path.clone(), i)?;
                self.queue_write(pane, write)
            }
            hit @ (Hit::Fold(_) | Hit::Open) => {
                let v = self.changes.get_mut(&pane).ok_or_else(refusals::changes_closed)?;
                let (machine, job) = (v.machine.clone(), v.diff_click(&hit).flatten());
                self.push_jobs(Some(pane), &machine, job);
                Ok(())
            }
            hit => self.icon_click(pane, hit),
        }
    }

    /// A click on one of the view's icons: Stage all, Unstage all, a row's
    /// Discard, a hunk's Discard hunk (which the keys then act on); on the
    /// rest of the view (its diff, its list, a hunk) it does nothing.
    fn icon_click(&mut self, pane: PaneId, hit: Hit) -> Result<(), Said> {
        match hit {
            Hit::StageAll => self.stage_all(pane, List::Unstaged),
            Hit::UnstageAll => self.stage_all(pane, List::Staged),
            Hit::Discard(path) => self.ask_discard_file(pane, &path),
            Hit::DiscardHunk(i) => {
                let v = self.changes.get_mut(&pane).ok_or_else(refusals::changes_closed)?;
                v.hunk = i;
                let path = v.shown_not_staged()?;
                let discard = v.hunk_discard(&path, i)?;
                self.ask_discard(pane, discard)
            }
            _ => Ok(()),
        }
    }

    /// Whether a paste goes to a field of the git views: the branch
    /// switcher's filter while it's open, else the focused changes view's
    /// commit message while it's being written.
    pub fn git_field_open(&self) -> bool {
        let field = |v: &View| v.editing || v.actions.field.is_some() || v.actions.over.is_some();
        self.win().switcher.is_some() || self.layout.focused().and_then(|p| self.changes.get(&p)).is_some_and(field)
    }

    /// A paste into [`Workspace::git_field_open`]'s field: its first
    /// line, as typed (each field is one line). Whether one took it.
    pub fn paste_into_git_field(&mut self, text: &str) -> bool {
        let line = text.lines().next().unwrap_or_default();
        if let Some(s) = self.win_mut().switcher.as_mut() {
            s.type_text(line);
            return true;
        }
        if self.paste_into_git_actions(line) {
            return true;
        }
        let Some(pane) = self.layout.focused() else { return false };
        match self.changes.get_mut(&pane).filter(|v| v.editing) {
            Some(v) => {
                let room = MESSAGE.saturating_sub(v.message.chars().count());
                v.message.extend(line.chars().filter(|c| !c.is_control()).take(room));
                true
            }
            None => false,
        }
    }

    /// A key in the focused changes view, as its chord's name (`enter`,
    /// `down`) and the text it types: whether the view took it. While its
    /// message field has the keyboard, keys type there; otherwise a few
    /// plain keys move and stage (provisional).
    pub fn changes_key(&mut self, key: Option<&str>, text: &str) -> bool {
        let Some(pane) = self.layout.focused().filter(|p| self.changes.contains_key(p)) else { return false };
        let editing = self.changes[&pane].editing;
        if editing {
            let v = self.changes.get_mut(&pane).expect("checked");
            match key {
                Some("escape") => v.editing = false,
                Some("enter") => {
                    let _ = self.run(crate::model::commands::Command::Git(Git::Commit), &[]);
                }
                Some("backspace") => {
                    v.message.pop();
                }
                _ => {
                    let room = MESSAGE.saturating_sub(v.message.chars().count());
                    v.message.extend(text.chars().filter(|c| !c.is_control()).take(room));
                }
            }
            return true;
        }
        let command = match (key, text) {
            (Some("down"), _) => return self.scroll_changes(pane, 1, false),
            (Some("up"), _) => return self.scroll_changes(pane, -1, false),
            (Some("pagedown"), _) => return self.scroll_changes(pane, 20, false),
            (Some("pageup"), _) => return self.scroll_changes(pane, -20, false),
            (_, "n") => Git::NextHunk,
            (_, "p") => Git::PreviousHunk,
            (_, "]") => Git::NextFile,
            (_, "[") => Git::PreviousFile,
            (_, "s") => Git::StageHunk,
            (_, "u") => Git::UnstageHunk,
            (_, "S") => Git::StageFile,
            (_, "U") => Git::UnstageFile,
            (_, "c") => {
                if let Some(v) = self.changes.get_mut(&pane) {
                    v.editing = true;
                }
                return true;
            }
            _ => return false,
        };
        let _ = self.run(crate::model::commands::Command::Git(command), &[]);
        true
    }

    /// Scroll the changes view `pane`'s diff (or, with `files`, its file
    /// list) by `rows`. Whether it moved.
    pub fn scroll_changes(&mut self, pane: PaneId, rows: isize, files: bool) -> bool {
        let layout = self.diff_layout;
        let Some(v) = self.changes.get_mut(&pane) else { return false };
        if !files {
            return v.scroll_diff(rows, layout);
        }
        let most = v.entries().len().saturating_sub(1);
        let next = (v.list_scroll as isize + rows).clamp(0, most as isize) as usize;
        std::mem::replace(&mut v.list_scroll, next) != next
    }

    /// Lay diffs out as `layout`, in every view (remembered on this device).
    pub(in super::super) fn set_diff_layout(&mut self, layout: DiffLayout) {
        if self.diff_layout != layout {
            self.diff_layout = layout;
            self.layout_changed = true;
        }
    }

    /// The rows of `pane`'s diff, as the window draws them.
    pub fn changes_rows(&self, pane: PaneId) -> Vec<Row> {
        self.changes.get(&pane).map(|v| v.rows(self.diff_layout).to_vec()).unwrap_or_default()
    }
}
