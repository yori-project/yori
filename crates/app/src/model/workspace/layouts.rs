//! The layouts the windows show: each window's pick, applied as its file is
//! read, kept while the file is wrong, switched, and reset to Yori's own.

use super::super::blocks::{LookNumbers, Node, NodeId};
use super::super::layout::WindowId;
use super::super::layout_card::{CardAbout, LayoutCard};
use super::super::layouts::{FileRead, Found, Kept, Layout, MOST_CHANGES, Mistake, YORI, names, yoris};
use super::Workspace;
use super::layout_copies::Copies;
use super::windows::{BlockState, WindowState};
use crate::language::messages::layouts as says;
use crate::language::{Said, Theirs};
use std::collections::HashMap;
use std::sync::Arc;

/// What every window's arrangement comes from.
pub struct Layouts {
    /// Yori's own, in the look's numbers.
    pub yoris: Arc<Node>,
    /// As its file has it.
    pub(super) yoris_layout: Arc<Layout>,
    look: LookNumbers,
    /// The person's, as last read.
    pub(super) found: Found,
    /// The copies being made.
    pub copies: Copies,
    /// Layout names already warned about, across windows and launches.
    pub(super) warned: Vec<String>,
}

impl Default for Layouts {
    fn default() -> Layouts {
        let look = LookNumbers::default();
        let layout = yoris();
        Layouts {
            yoris: layout.tree(&look).into(),
            yoris_layout: layout.into(),
            look,
            found: Found::default(),
            copies: Copies::default(),
            warned: Vec::new(),
        }
    }
}

impl Layouts {
    /// The text of the file of the layout `name`, if it was read.
    pub(super) fn text_of(&self, name: &str) -> Option<Arc<str>> {
        self.found.file(name).and_then(|file| file.text.clone())
    }
}

/// The layout a window shows.
#[derive(Debug, Clone)]
pub struct Picked {
    pub(super) revision: u64,
    /// The person's pick, which the window is saved with: Yori's own shows in
    /// its place until its file has once been right.
    pub name: String,
    /// The pick as last read well; none while Yori's own shows.
    shown: Option<Arc<Layout>>,
    /// One asked for, whose file is being read.
    asked: Option<String>,
    /// What the person was last told is wrong with the pick's file.
    told: Option<Mistake>,
    /// What the person changed in the layouts it showed before, the last one
    /// last.
    others: Vec<SetAside>,
}

/// A window's blocks of a layout it doesn't show now.
#[derive(Debug, Clone, Default)]
struct SetAside {
    layout: String,
    changes: Vec<Kept>,
    scrolls: HashMap<NodeId, f32>,
}

impl Default for Picked {
    fn default() -> Picked {
        Picked { revision: 0, name: YORI.into(), shown: None, asked: None, told: None, others: Vec::new() }
    }
}

impl Picked {
    /// The name of the layout whose blocks show.
    pub fn showing(&self) -> &str {
        if self.shown.is_some() { &self.name } else { YORI }
    }

    /// The layout whose blocks show: none where that is Yori's own.
    pub(super) fn shown(&self) -> Option<&Layout> {
        self.shown.as_deref()
    }

    /// As a window that opens showing the same has it.
    pub(super) fn opened_again(&self) -> Picked {
        Picked { asked: None, ..self.clone() }
    }

    /// Set aside what the person changed in the layout `layout`, in place of
    /// what was before.
    fn set_aside(&mut self, aside: SetAside) {
        self.others.retain(|other| !names::same(&other.layout, &aside.layout));
        self.others.push(aside);
    }

    /// The name to save, where it isn't Yori's own.
    pub(super) fn to_save(&self) -> Option<String> {
        (self.name != YORI).then(|| self.name.clone())
    }

    /// `name` as it was saved, and the `changes` to each layout with it.
    pub(super) fn saved(name: Option<&str>, changes: Vec<(String, Kept)>) -> Picked {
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
    /// Show the layout `name`, which is `layout` and `tree` in the look's
    /// numbers, with what the person changed about its blocks; or `yoris`.
    fn show_layout(&mut self, name: &str, shown: Option<(Arc<Layout>, Node)>, yoris: &Layout) {
        let before = self.set_aside(yoris);
        let (layout, tree) = shown.unzip();
        self.layout.revision += 1;
        self.layout.name = name.into();
        self.layout.shown = layout;
        self.layout.asked = None;
        self.layout.told = None;
        self.tree = tree.map(Arc::new);
        if !names::same(self.layout.showing(), &before.layout) {
            self.restore_blocks(yoris);
            self.layout.set_aside(before);
            self.close_layout_menus();
        }
    }

    /// At launch Yori's own blocks show before any file has been read.
    pub(super) fn restore_blocks(&mut self, yoris: &Layout) {
        let now = self.layout.showing();
        let back = self.layout.others.iter().position(|other| names::same(&other.layout, now));
        let SetAside { changes, scrolls, .. } = back.map(|at| self.layout.others.remove(at)).unwrap_or_default();
        let layout = self.layout.shown.as_deref().unwrap_or(yoris);
        self.blocks = BlockState::of(layout.still(&changes), scrolls);
    }

    /// Its blocks as they are set aside for another layout's.
    fn set_aside(&self, yoris: &Layout) -> SetAside {
        let layout = self.layout.shown.as_deref().unwrap_or(yoris);
        SetAside {
            layout: self.layout.showing().into(),
            changes: layout.kept(self.blocks.changed()),
            scrolls: self.scrolls().clone(),
        }
    }

    /// What the person changed in each layout it showed, by its name: the most
    /// that is kept, oldest layout first and the one showing last.
    pub(super) fn layout_changes(&self, yoris: &Layout) -> Vec<(String, Kept)> {
        let shown = self.set_aside(yoris);
        let all = self.layout.others.iter().filter(|other| !names::same(&other.layout, &shown.layout)).chain([&shown]);
        let mut changes: Vec<_> =
            all.flat_map(|aside| aside.changes.iter().map(|kept| (aside.layout.clone(), kept.clone()))).collect();
        changes.drain(..changes.len().saturating_sub(MOST_CHANGES));
        changes
    }

    /// The menus go, which open at a block that may be elsewhere now. Dialogs
    /// stay.
    fn close_layout_menus(&mut self) {
        self.pane_menu = None;
        self.sidebar_menu = None;
        self.dropdown = None;
        self.new_tab_menu = None;
        self.quick_more = None;
        self.quick_group = None;
        self.switcher = None;
    }

    /// The card is about the file of the layout `name`.
    fn is_told_of_file(&self, name: &str) -> bool {
        self.layout_card
            .as_ref()
            .is_some_and(|c| names::same(&c.layout, name) && matches!(c.about, CardAbout::BadFile(_)))
    }
}

impl Workspace {
    /// The look has these numbers now: every window's tree is made again.
    pub fn use_look(&mut self, look: LookNumbers) {
        self.layouts.look = look;
        self.layouts.yoris = self.layouts.yoris_layout.tree(&look).into();
        for window in self.windows.values_mut() {
            if let Some(layout) = &window.layout.shown {
                window.tree = Some(layout.tree(&look).into());
            }
        }
    }

    /// The names of the layouts whose files the windows go by, each once.
    pub fn layouts_in_use(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for window in self.windows.values() {
            for name in std::iter::once(&window.layout.name).chain(&window.layout.asked) {
                if name != YORI && !names.iter().any(|other| names::same(other, name)) {
                    names.push(name.clone());
                }
            }
        }
        names
    }

    /// The names of the layouts a window can show, Yori's own first.
    pub fn layout_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(YORI).chain(self.layouts.found.names.iter().map(String::as_str))
    }

    /// The config folder's layouts were read: each window goes by its own.
    pub fn layouts_read(&mut self, found: Found) {
        self.layouts.found = found;
        for window in self.layout.windows().to_vec() {
            self.follow_asked(window);
            self.follow_picked(window);
        }
    }

    /// Show the layout `name` in this window: once its file is read, if no
    /// window goes by it yet.
    pub fn switch_layout(&mut self, name: &str) -> Result<(), Said> {
        if names::same(name, YORI) {
            self.show_yoris_layout();
            return Ok(());
        }
        let found = self.layouts.found.named(name).map(str::to_string);
        let found = found.ok_or_else(|| says::no_layout(Theirs::typed(name)))?;
        let window = self.layout.current();
        self.win_mut().layout.revision += 1;
        self.win_mut().layout.asked = Some(found);
        self.follow_asked(window);
        Ok(())
    }

    /// Adopt the exact verified tree without resetting the strip or
    /// replacing any edits made while the config thread was writing.
    pub(super) fn show_copy(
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
        self.layout_changed = true;
        self.version += 1;
    }

    /// Show Yori's own layout in this window, with every block of it the
    /// person hid shown again: what gets a person back from any layout.
    pub fn reset_layout(&mut self) {
        self.show_yoris_layout();
        self.win_mut().blocks.show_all();
        self.win_mut().layout_card = None;
    }

    fn show_yoris_layout(&mut self) {
        let yoris = self.layouts.yoris_layout.clone();
        self.win_mut().show_layout(YORI, None, &yoris);
        self.win_mut().layout_notice = None;
        self.layout_shown(self.layout.current());
    }

    /// `window` shows the layout it was asked to, if its file is read and
    /// right; else it stays as it is, and says what is wrong.
    fn follow_asked(&mut self, window: WindowId) {
        let Some(name) = self.view_of(window).and_then(|view| view.layout.asked.clone()) else { return };
        let Some(file) = self.layouts.found.file(&name).cloned() else { return };
        match &file.says {
            Ok(layout) => {
                let tree = layout.tree(&self.layouts.look);
                let yoris = self.layouts.yoris_layout.clone();
                self.change_view(window, |view| {
                    view.show_layout(&name, Some((layout.clone(), tree)), &yoris);
                    view.layout_card = None;
                });
                self.layout_shown(window);
                self.warn_on_pick(window, &name);
            }
            Err(mistake) => {
                self.change_view(window, |view| view.layout.asked = None);
                self.tell_of_file(window, &file, mistake);
            }
        }
    }

    /// Only a deliberate pick gets this line, never a reload or a launch.
    fn warn_on_pick(&mut self, window: WindowId, name: &str) {
        use crate::model::blocks::Block;
        let Some(placement) = self.placement_of(window) else { return };
        let line = if self.layouts.warned.iter().any(|old| names::same(old, name)) {
            None
        } else if placement.in_view().is_empty() {
            Some(says::hidden_presence())
        } else if !placement.shows_block(Block::Tabs) {
            Some(says::hidden_mic())
        } else {
            None
        };
        let Some(view) = self.windows.get_mut(&window) else { return };
        view.layout_notice = line.map(Into::into);
        if view.layout_notice.is_some() {
            self.layouts.warned.push(name.into());
        }
    }

    /// `window` goes by the file of the layout it shows, as it is now; while
    /// that is wrong it keeps what it shows, and says so once for each
    /// mistake.
    fn follow_picked(&mut self, window: WindowId) {
        let Some(mut picked) = self.view_of(window).map(|view| view.layout.clone()) else { return };
        if let Some(actual) = self.layouts.found.named(&picked.name)
            && actual != picked.name
        {
            picked.name = actual.to_string();
            self.change_view(window, |view| view.layout.name.clone_from(&picked.name));
            self.layout_changed = true;
        }
        let Some(file) = self.layouts.found.file(&picked.name).cloned() else { return };
        match &file.says {
            Err(mistake) if picked.told.as_ref() != Some(mistake) => {
                self.change_view(window, |view| view.layout.told = Some(mistake.clone()));
                self.tell_of_file(window, &file, mistake);
            }
            Err(_) => {}
            Ok(layout) => self.apply_file(window, &picked, layout),
        }
    }

    /// The file of the layout `picked` in `window` is right, and says
    /// `layout`.
    fn apply_file(&mut self, window: WindowId, picked: &Picked, layout: &Arc<Layout>) {
        if picked.shown.as_ref() != Some(layout) {
            let tree = layout.tree(&self.layouts.look);
            let yoris = self.layouts.yoris_layout.clone();
            self.change_view(window, |view| {
                if let Some(before) = &picked.shown {
                    view.blocks.forget_edited(before, layout);
                }
                view.show_layout(&picked.name, Some((layout.clone(), tree)), &yoris);
            });
            self.layout_shown(window);
        }
        self.change_view(window, |view| {
            view.layout.told = None;
            if view.is_told_of_file(&picked.name) {
                view.layout_card = None;
            }
        });
    }

    fn tell_of_file(&mut self, window: WindowId, file: &FileRead, mistake: &Mistake) {
        let about = CardAbout::BadFile(mistake.clone());
        let card = LayoutCard { layout: file.name.clone(), text: file.text.clone(), about };
        self.change_view(window, |view| view.layout_card = Some(card));
        self.version += 1;
    }

    /// `window` shows another layout, or its own said otherwise: it is saved
    /// with it, and measured again with its next frame.
    fn layout_shown(&mut self, window: WindowId) {
        self.version += 1;
        self.layout_changed = true;
        self.change_view(window, |view| view.strip_scroll = 0.0);
    }
}

#[cfg(test)]
pub(super) mod tests;
