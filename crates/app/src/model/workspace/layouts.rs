//! The layouts the windows show: each window's pick, applied as its file is
//! read, kept while the file is wrong, switched, and reset to Yori's own.

use super::super::blocks::{LookNumbers, Node};
use super::super::layout::WindowId;
use super::super::layout_card::{CardAbout, LayoutCard};
use super::super::layouts::{FileRead, Found, Layout, Mistake, SHIPPED, YORI, names, read, shipped, yoris_tree};
use super::Workspace;
use super::windows::{BlockState, WindowState};
use crate::language::messages::layouts as says;
use crate::language::{Said, Theirs};
use crate::model::persist::SavedTurn;
use std::collections::HashMap;
use std::sync::Arc;

/// What every window's arrangement comes from.
pub struct Layouts {
    /// Yori's own, in the look's numbers.
    pub yoris: Arc<Node>,
    look: LookNumbers,
    /// The person's, as last read.
    found: Found,
}

impl Default for Layouts {
    fn default() -> Layouts {
        let look = LookNumbers::default();
        Layouts { yoris: yoris_tree(&look).into(), look, found: Found::default() }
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
    /// The person's pick, which the window is saved with: Yori's own shows in
    /// its place until its file has once been right.
    pub name: String,
    /// The pick as last read well; none while Yori's own shows.
    shown: Option<Arc<Layout>>,
    /// One asked for, whose file is being read.
    asked: Option<String>,
    /// What the person was last told is wrong with the pick's file.
    told: Option<Mistake>,
    /// The person's changes to the blocks of the layouts it showed before.
    others: HashMap<String, BlockState>,
    pub(super) panes: Vec<crate::model::persist::SavedPanes>,
}

impl Default for Picked {
    fn default() -> Picked {
        Picked { name: YORI.into(), shown: None, asked: None, told: None, others: HashMap::new(), panes: Vec::new() }
    }
}

impl Picked {
    /// The name of the layout whose blocks show.
    pub fn showing(&self) -> &str {
        if self.shown.is_some() { &self.name } else { YORI }
    }

    /// As a window that opens showing the same has it.
    pub(super) fn opened_again(&self) -> Picked {
        Picked { asked: None, panes: Vec::new(), ..self.clone() }
    }

    /// The name to save, where it isn't Yori's own.
    pub(super) fn to_save(&self) -> Option<String> {
        (self.name != YORI).then(|| self.name.clone())
    }

    pub(super) fn restore_turns(&mut self, turns: &[SavedTurn]) {
        for turn in turns {
            self.others.entry(turn.layout.clone()).or_default().restore_turn(turn);
        }
    }

    /// `name` as it was saved.
    pub(super) fn saved(name: Option<&str>) -> Picked {
        Picked { name: name.unwrap_or(YORI).into(), ..Picked::default() }
    }
}

impl WindowState {
    pub(super) fn saved_turns(&self) -> Vec<SavedTurn> {
        let mut turns = self.blocks.saved_turns(self.layout.showing());
        for (layout, blocks) in &self.layout.others {
            turns.extend(blocks.saved_turns(layout));
        }
        turns.sort_by(|a, b| (&a.layout, &a.stack).cmp(&(&b.layout, &b.stack)));
        turns
    }

    /// Show the layout `name`, which is `layout` and `tree` in the look's
    /// numbers, with what the person changed about its blocks; or Yori's own.
    fn show_layout(&mut self, name: &str, shown: Option<(Arc<Layout>, Node)>) {
        let before = self.layout.showing().to_string();
        let (layout, tree) = shown.unzip();
        self.layout.name = name.into();
        self.layout.shown = layout;
        self.layout.asked = None;
        self.layout.told = None;
        let previous = std::mem::replace(&mut self.tree, tree.map(Arc::new));
        let now = self.layout.showing().to_string();
        if now != before {
            let blocks = self.layout.others.remove(&now).unwrap_or_default();
            let blocks = std::mem::replace(&mut self.blocks, blocks);
            self.layout.others.insert(before, blocks);
            self.close_layout_menus();
            if let Some(tree) = &self.tree {
                self.blocks.validate_turns(tree);
            }
        } else if let (Some(previous), Some(tree)) = (previous, &self.tree) {
            self.blocks.forget_edited(&previous, tree);
        }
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
        self.layout_card.as_ref().is_some_and(|c| c.layout == name && matches!(c.about, CardAbout::BadFile(_)))
    }
}

impl Workspace {
    /// The look has these numbers now: every window's tree is made again.
    pub fn use_look(&mut self, look: LookNumbers) {
        self.layouts.look = look;
        self.layouts.yoris = yoris_tree(&look).into();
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
                if name != YORI && shipped(name).is_none() && !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
        names
    }

    /// The names of the layouts a window can show, Yori's own first.
    pub fn layout_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(YORI)
            .chain(SHIPPED.map(|(id, _)| id))
            .chain(self.layouts.found.names.iter().map(String::as_str))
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
        if let Some((name, text)) = shipped(name) {
            self.show_shipped(self.layout.current(), name, text);
            return Ok(());
        }
        let found = self.layouts.found.named(name).map(str::to_string);
        let found = found.ok_or_else(|| says::no_layout(Theirs::typed(name)))?;
        let window = self.layout.current();
        self.win_mut().layout.asked = Some(found);
        self.follow_asked(window);
        Ok(())
    }

    /// Show Yori's own layout in this window, with every block of it the
    /// person hid shown again: what gets a person back from any layout.
    pub fn reset_layout(&mut self) {
        self.show_yoris_layout();
        self.win_mut().blocks.show_all();
        self.win_mut().layout_card = None;
    }

    pub(super) fn show_shipped(&mut self, window: WindowId, name: &str, text: &str) {
        let Ok(layout) = read(text) else { unreachable!("the shipped layouts are tested at build time") };
        let tree = layout.tree(&self.layouts.look);
        self.change_view(window, |view| {
            view.show_layout(name, Some((Arc::new(layout), tree)));
            view.layout_card = None;
        });
        self.layout_shown(window);
    }

    fn show_yoris_layout(&mut self) {
        self.win_mut().show_layout(YORI, None);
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
                self.change_view(window, |view| {
                    view.show_layout(&name, Some((layout.clone(), tree)));
                    view.layout_card = None;
                });
                self.layout_shown(window);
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
        let Some(picked) = self.view_of(window).map(|view| view.layout.clone()) else { return };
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
            let look = self.layouts.look;
            let tree = layout.tree(&look);
            self.change_view(window, |view| {
                view.show_layout(&picked.name, Some((layout.clone(), tree)));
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
        self.arrange_groups(window);
        self.prepare_groups(window);
        self.version += 1;
        self.layout_changed = true;
        self.change_view(window, |view| view.strip_scroll = 0.0);
        self.forget_blocks_gone(window);
    }
}

#[cfg(test)]
pub(super) mod tests;

#[cfg(test)]
mod multiple_tests;
