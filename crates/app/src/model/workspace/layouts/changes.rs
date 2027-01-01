//! Per-layout changes of a window, including those set aside while it shows another layout.

use super::{BlockState, Kept, Layout, MOST_CHANGES, Picked, SetAside, WindowId, WindowState, Workspace, YORI, names};

impl Picked {
    /// `name` as it was saved, and the `changes` to each layout with it.
    pub(in super::super) fn saved(name: Option<&str>, changes: Vec<(String, Kept)>) -> Picked {
        let mut picked = Picked { name: name.unwrap_or(YORI).into(), ..Picked::default() };
        for (layout, kept) in changes {
            match picked.others.iter_mut().find(|other| names::same(&other.layout, &layout)) {
                Some(aside) => aside.changes.push(kept),
                None => picked.others.push(SetAside { layout, changes: vec![kept], ..SetAside::default() }),
            }
        }
        picked
    }
}

impl WindowState {
    /// At launch Yori's own blocks show before any file has been read.
    pub(in super::super) fn restore_blocks(&mut self, yoris: &Layout) {
        let now = self.layout.showing();
        let back = self.layout.others.iter().position(|other| names::same(&other.layout, now));
        let SetAside { changes, scrolls, .. } = back.map(|at| self.layout.others.remove(at)).unwrap_or_default();
        let layout = self.layout.shown.as_deref().unwrap_or(yoris);
        self.blocks = BlockState::of(layout.still(&changes), scrolls);
    }

    /// Its blocks as they are set aside for another layout's.
    pub(super) fn set_aside(&self, yoris: &Layout) -> SetAside {
        let layout = self.layout.shown.as_deref().unwrap_or(yoris);
        SetAside {
            layout: self.layout.showing().into(),
            changes: layout.kept(self.blocks.changed()),
            scrolls: self.scrolls().clone(),
        }
    }

    /// What the person changed in each layout it showed, by its name: the most
    /// that is kept, oldest layout first and the one showing last.
    pub(in super::super) fn layout_changes(&self, yoris: &Layout) -> Vec<(String, Kept)> {
        let shown = self.set_aside(yoris);
        let all = self.layout.others.iter().filter(|other| !names::same(&other.layout, &shown.layout)).chain([&shown]);
        let mut changes: Vec<_> =
            all.flat_map(|aside| aside.changes.iter().map(|kept| (aside.layout.clone(), kept.clone()))).collect();
        changes.drain(..changes.len().saturating_sub(MOST_CHANGES));
        changes
    }
}

impl Workspace {
    /// Adopt the exact verified tree without resetting the strip or
    /// replacing any edits made while the config thread was writing.
    pub(in super::super) fn show_copy(
        &mut self,
        window: WindowId,
        file: &crate::model::layouts::NewFile,
        saved: crate::model::layouts::Prepared,
    ) {
        let tree = saved.layout.tree(&self.layouts.look);
        let yoris = self.layouts.yoris_layout.clone();
        self.change_view(window, |view| {
            let blocks = view.copied_blocks(&file.changes, &saved.unsupported);
            view.show_layout(file.name.as_str(), Some((saved.layout, tree)), &yoris);
            view.blocks = blocks;
            view.layout_card = None;
        });
        self.refresh_layout(window);
    }
}
