//! The layouts the windows show: each window's pick, applied as its file is
//! read, kept while the file is wrong, switched, and reset to Yori's own.

mod changes;
mod notices;

use super::super::blocks::{LookNumbers, Node, NodeId};
use super::super::layout::WindowId;
use super::super::layout_card::{CardAbout, LayoutCard};
use super::super::layouts::{
    FileRead, Found, Kept, Layout, MOST_CHANGES, Mistake, YORI, built_ins, names, read, shipped, yoris,
};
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
    pub(crate) found: Found,
    /// The copies being made.
    pub copies: Copies,
    /// Layout names already warned about, across windows and launches.
    pub(super) warned: Vec<String>,
    pub(super) low_contrast: Vec<String>,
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
            low_contrast: Vec::new(),
        }
    }
}

impl Layouts {
    /// The text of the file of the layout `name`, if it was read.
    pub(super) fn text_of(&self, name: &str) -> Option<Arc<str>> {
        shipped(name)
            .map(|(_, text)| Arc::from(text))
            .or_else(|| self.found.file(name).and_then(|file| file.text.clone()))
    }
}

/// The layout a window shows.
#[derive(Debug, Clone)]
pub struct Picked {
    pub(super) revision: u64,
    pub(crate) check_contrast: bool,
    pub(crate) awaiting_fonts: bool,
    pub(crate) presentation: u64,
    /// The person's pick, which the window is saved with: Yori's own shows in
    /// its place until its file has once been right.
    pub name: String,
    /// The pick as last read well; none while Yori's own shows.
    pub(crate) shown: Option<Arc<Layout>>,
    /// One asked for, whose file is being read.
    pub(crate) asked: Option<String>,
    /// The numbers used to lower the last good file for this window.
    measured: Option<LookNumbers>,
    /// What the person was last told is wrong with the pick's file.
    told: Option<Mistake>,
    /// What the person changed in the layouts it showed before, the last one
    /// last.
    others: Vec<SetAside>,
    pub(super) panes: Vec<crate::model::persist::SavedPanes>,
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
        Picked {
            revision: 0,
            check_contrast: false,
            awaiting_fonts: false,
            presentation: 0,
            name: YORI.into(),
            shown: None,
            measured: None,
            asked: None,
            told: None,
            others: Vec::new(),
            panes: Vec::new(),
        }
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
        Picked { check_contrast: false, asked: None, panes: Vec::new(), ..self.clone() }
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
}

impl WindowState {
    /// Show the layout `name`, which is `layout` and `tree` in the look's
    /// numbers, with what the person changed about its blocks; or `yoris`.
    fn show_layout(&mut self, name: &str, shown: Option<(Arc<Layout>, Node)>, yoris: &Layout) {
        let before = self.set_aside(yoris);
        let (layout, tree) = shown.unzip();
        self.layout.check_contrast = false;
        self.layout.revision += 1;
        self.layout.name = name.into();
        self.layout.presentation += 1;
        self.layout.awaiting_fonts = layout.as_ref().is_some_and(|l| l.needs_fonts);
        self.layout.shown = layout;
        self.layout.measured = None;
        self.node_sizes = None;
        self.sized_in = None;
        self.layout.asked = None;
        self.layout.told = None;
        self.tree = tree.map(Arc::new);
        if !names::same(self.layout.showing(), &before.layout) {
            self.restore_blocks(yoris);
            self.layout.set_aside(before);
            self.close_layout_menus();
        }
    }

    /// A block may have moved. Close its menus and keep dialogs open.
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
                window.layout.measured = None;
            }
        }
    }

    /// The names of the layouts whose files the windows go by, each once.
    pub fn layouts_in_use(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for window in self.windows.values() {
            for name in std::iter::once(&window.layout.name).chain(&window.layout.asked) {
                if name != YORI && shipped(name).is_none() && !names.iter().any(|other| names::same(other, name)) {
                    names.push(name.clone());
                }
            }
        }
        names
    }

    /// The names of the layouts a window can show, Yori's own first.
    pub fn layout_names(&self) -> impl Iterator<Item = &str> {
        built_ins().map(|(name, _)| name).chain(self.custom_layouts().iter().map(String::as_str))
    }

    pub(crate) fn custom_layouts(&self) -> &[String] {
        &self.layouts.found.names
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
        self.reset_layout_editor(self.layout.current());
        if names::same(name, YORI) {
            self.show_yoris_layout();
            return Ok(());
        }
        if let Some((name, text)) = shipped(name) {
            self.show_shipped(self.layout.current(), name, text);
            self.win_mut().layout.check_contrast = true;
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

    /// Show Yori's own layout in this window, with every block of it the
    /// person hid shown again: what gets a person back from any layout.
    pub fn reset_layout(&mut self) {
        self.reset_layout_editor(self.layout.current());
        self.show_yoris_layout();
        self.win_mut().blocks.show_all();
        self.win_mut().layout_card = None;
    }

    pub(super) fn show_shipped(&mut self, window: WindowId, name: &str, text: &str) {
        let Ok(layout) = read(text) else { unreachable!("the shipped layouts are tested at build time") };
        let tree = layout.tree(&self.layouts.look);
        let yoris = self.layouts.yoris_layout.clone();
        self.change_view(window, |view| {
            view.show_layout(name, Some((Arc::new(layout), tree)), &yoris);
            view.layout_notice = None;
            view.layout_card = None;
        });
        self.layout_shown(window);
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
    pub(super) fn apply_file(&mut self, window: WindowId, picked: &Picked, layout: &Arc<Layout>) {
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
        self.change_view(window, |view| view.strip_scroll = 0.0);
        self.refresh_layout(window);
    }

    pub(super) fn refresh_layout(&mut self, window: WindowId) {
        self.arrange_groups(window);
        self.prepare_groups(window);
        self.version += 1;
        self.layout_changed = true;
        self.forget_blocks_gone(window);
    }

    pub(crate) fn measure_layout(
        &mut self,
        numbers: LookNumbers,
        sizes: Option<&Arc<crate::model::blocks::NodeSizes>>,
    ) {
        let view = self.win_mut();
        let changed = view.node_sizes.as_ref() != sizes || view.layout.awaiting_fonts;
        view.layout.awaiting_fonts = false;
        if changed {
            view.node_sizes = sizes.cloned();
            view.sized_in = None;
        }
        if (changed || view.layout.measured != Some(numbers))
            && let Some(layout) = &view.layout.shown
        {
            view.tree = Some(layout.tree_with(&numbers, view.node_sizes.as_deref()).into());
            view.layout.measured = Some(numbers);
        }
    }

    /// A failed read leaves the last complete look alone.
    pub(crate) fn layout_folder(&self, name: &str) -> Option<&crate::model::layouts::Folder> {
        self.layouts.found.file(name)?.folder.as_ref()
    }
}

#[cfg(test)]
pub(super) mod tests;

#[cfg(test)]
mod multiple_tests;
