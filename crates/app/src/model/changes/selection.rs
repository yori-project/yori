//! Which file and hunk a changes view shows, kept across reads and moved by keys.

use super::{List, View};
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use yori_client::git::Compare;

impl View {
    pub(crate) fn set_target(&mut self, file: Option<String>, defer: bool) {
        self.target_file = file.map(|file| super::TargetFile { file, defer });
    }

    pub(crate) fn reveal_target(&mut self) {
        if self.reading || self.problem.is_some() {
            return;
        }
        let Some(target) = self.target_file.take() else { return };
        let path = std::path::Path::new(&target.file);
        let relative = self.root().and_then(|r| path.strip_prefix(r).ok()).unwrap_or(path);
        for (row, (list, index)) in self.entries().into_iter().enumerate() {
            let file = &self.files(list)[index];
            if std::path::Path::new(&file.path) == relative {
                self.selected = Some((list, file.path.clone()));
                self.hunk = 0;
                self.scroll = 0;
                self.list_scroll = row;
                return;
            }
        }
    }

    /// After a read: the file shown stays if it's still listed (in the
    /// same list, else the other), else the first not staged, else the first.
    pub(super) fn keep_selection(&mut self) {
        if let Some((list, path)) = self.selected.clone() {
            if self.files(list).iter().any(|f| f.path == path) {
                self.clamp_hunk();
                return;
            }
            if let Some(other) = self.lists().iter().find(|l| self.files(**l).iter().any(|f| f.path == path)) {
                self.selected = Some((*other, path));
                self.clamp_hunk();
                return;
            }
        }
        let first = self
            .lists()
            .iter()
            .rev()
            .find_map(|l| self.files(*l).first().map(|f| (*l, f.path.clone())))
            .filter(|_| self.compare == Compare::Uncommitted)
            .or_else(|| self.entries().first().map(|(l, i)| (*l, self.files(*l)[*i].path.clone())));
        if self.selected != first {
            self.scroll = 0;
            self.hunk = 0;
        }
        self.selected = first;
    }

    fn clamp_hunk(&mut self) {
        let n = self.file().map(|(_, f)| f.hunks.len()).unwrap_or(0);
        self.hunk = self.hunk.min(n.saturating_sub(1));
    }

    /// Show `path` of `list`.
    pub fn select(&mut self, list: List, path: &str) -> Result<(), Said> {
        if !self.files(list).iter().any(|f| f.path == path) {
            return Err(refusals::file_not_listed(Theirs::path(path)).into());
        }
        if self.selected.as_ref() != Some(&(list, path.to_string())) {
            self.selected = Some((list, path.to_string()));
            self.scroll = 0;
            self.hunk = 0;
        }
        Ok(())
    }

    /// Show the next file (`step` 1) or the previous one (-1), wrapping.
    pub fn step_file(&mut self, step: isize) -> Result<(), Said> {
        let entries = self.entries();
        if entries.is_empty() {
            return Err(refusals::no_changes().into());
        }
        let at = self
            .selected
            .as_ref()
            .and_then(|(l, p)| entries.iter().position(|(el, i)| el == l && &self.files(*el)[*i].path == p));
        let next = match at {
            Some(i) => (i as isize + step).rem_euclid(entries.len() as isize) as usize,
            None => 0,
        };
        let (list, i) = entries[next];
        let path = self.files(list)[i].path.clone();
        self.select(list, &path)
    }

    /// Move to the next hunk (`step` 1) or the previous one, in the file
    /// shown, then on into the next file's.
    pub fn step_hunk(&mut self, step: isize) -> Result<(), Said> {
        let Some((_, f)) = self.file() else { return Err(refusals::no_file_shown().into()) };
        let n = f.hunks.len() as isize;
        let next = self.hunk as isize + step;
        if (0..n).contains(&next) {
            self.hunk = next as usize;
            return Ok(());
        }
        self.step_file(step.signum())?;
        if step < 0 {
            self.hunk = self.file().map(|(_, f)| f.hunks.len().saturating_sub(1)).unwrap_or(0);
        }
        Ok(())
    }
}
