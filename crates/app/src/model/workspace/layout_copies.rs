//! "Save as layout" and "Duplicate layout": the layout a window shows, made
//! into a file of the person's own that the window shows from then on.

mod editor;
pub(crate) use editor::Menu;

use super::super::jump::Jump;
use super::super::layout::WindowId;
use super::super::layouts::names::{NameRefused, new_name};
use super::super::layouts::{CopyResult, Copying, NewFile, Over};
use super::Workspace;
use super::prompt::{Asked, Prompt};
use crate::language::messages::{layouts as says, refusals};
use crate::language::{Said, Theirs};

/// A copy to be written, and what its window shows once it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    file: NewFile,
    window: WindowId,
    settings: Option<crate::model::layout::PaneId>,
    enter_editor: bool,
    revision: u64,
}

/// The copies on their way to the disk.
#[derive(Default)]
pub struct Copies {
    pub(crate) editor: editor::Editor,
    next_id: u64,
    asked: Vec<NewFile>,
    writing: Vec<Copy>,
}

impl Copies {
    /// The files to write that the config thread wasn't told of yet.
    pub fn take_asked(&mut self) -> Vec<NewFile> {
        std::mem::take(&mut self.asked)
    }
}

impl Workspace {
    /// `layout.save-as [name]` and `layout.duplicate [name]`: without a name,
    /// Jump anywhere's field takes one.
    pub(super) fn copy_layout_command(&mut self, copying: Copying, args: &[String]) -> Result<(), Said> {
        match args {
            [] => {
                self.name_layout_copy(copying);
                Ok(())
            }
            [name] => self.copy_layout(copying, name),
            _ => {
                let usage = match copying {
                    Copying::AsShown => "layout.save-as [name]",
                    Copying::AsWritten | Copying::ToEdit => "layout.duplicate [name]",
                };
                Err(refusals::usage(Theirs::code(usage)).into())
            }
        }
    }

    pub(crate) fn name_layout_copy(&mut self, copying: Copying) {
        let naming = Jump::naming(copying, &self.languages);
        self.win_mut().person_card = None;
        self.win_mut().jump = Some(naming);
    }

    /// Copy the layout this window shows into one called `name`: at once, or
    /// once the person agrees that the one of that name goes.
    pub fn copy_layout(&mut self, copying: Copying, name: &str) -> Result<(), Said> {
        let name = name.trim();
        let spelling = self.layouts.found.named(name).unwrap_or(name);
        let name = new_name(spelling).map_err(|why| match why {
            NameRefused::NotAName => says::bad_new_name(),
            NameRefused::Yoris => says::yoris_new_name(Theirs::name(name)),
        })?;
        self.layouts.copies.next_id += 1;
        self.win_mut().layout.revision += 1;
        let view = self.win();
        let text = view.layout.shown().unwrap_or(&self.layouts.yoris_layout).text.clone();
        let changes = match copying {
            Copying::AsShown => view.changed(),
            Copying::AsWritten | Copying::ToEdit => Vec::new(),
        };
        let file = NewFile {
            edit: None,
            source: match view.layout.showing() {
                crate::model::layouts::scene::NAME => Some(crate::model::layouts::Folder::Scene),
                name => self.layout_folder(name).cloned(),
            },
            id: self.layouts.copies.next_id,
            name,
            text,
            changes: changes.into(),
            over: Over::Inspect,
        };
        let enter_editor = copying == Copying::ToEdit && !self.editable_layout() && self.layouts_active();
        self.write_copy(Copy {
            file,
            window: self.layout.current(),
            revision: view.layout.revision,
            settings: self.settings_tab,
            enter_editor,
        });
        Ok(())
    }

    pub(super) fn write_copy(&mut self, copy: Copy) {
        self.layouts.copies.asked.push(copy.file.clone());
        self.layouts.copies.writing.push(copy);
    }

    /// A reply belongs only to its request. The source window may since
    /// have gone, picked another layout or started another save.
    pub fn on_layout_copied(&mut self, id: u64, result: Result<CopyResult, Said>) {
        let pending = &mut self.layouts.copies.writing;
        let Some(at) = pending.iter().position(|copy| copy.file.id == id) else { return };
        let copy = pending.remove(at);
        if copy.file.edit.is_some() {
            return self.finish_edit(copy, result);
        }
        let window = copy.window;
        let Some(view) = self.view_of(window) else { return };
        let current = view.layout.revision == copy.revision;
        let name = Theirs::name(copy.file.name.as_str());
        match result {
            Err(why) => self.copy_notice(window, why),
            Ok(CopyResult::Confirm(text)) => {
                if current && view.prompt.is_none() {
                    self.ask_replace(copy, text);
                } else {
                    self.copy_notice(window, says::exists(name).into());
                }
            }
            Ok(CopyResult::Written(saved)) if current => {
                self.prepare_copy_editor(&copy);
                self.show_copy(window, &copy.file, saved);
                self.say_in(window, says::copied(name));
            }
            Ok(CopyResult::Unlisted | CopyResult::Written(_)) => {
                self.copy_notice(window, says::saved_only(name).into())
            }
        }
    }

    fn prepare_copy_editor(&mut self, copy: &Copy) {
        self.reset_layout_editor(copy.window);
        if copy.enter_editor
            && self.settings_section == super::Section::Layouts
            && copy.settings == self.settings_tab
            && self.has_settings(copy.window)
        {
            self.layouts.copies.editor.live = true;
        }
    }

    fn ask_replace(&mut self, mut copy: Copy, text: std::sync::Arc<str>) {
        copy.file.over = Over::Asked(text);
        let name = Theirs::name(copy.file.name.as_str());
        self.change_view(copy.window, |view| {
            view.prompt = Some(Prompt {
                text: says::replace_question(name).into(),
                confirm: says::replace().into(),
                dimmed: None,
                action: Asked::ReplaceLayout(Box::new(copy)),
                pane: None,
            })
        });
        self.version += 1;
    }

    fn copy_notice(&mut self, window: WindowId, why: Said) {
        use crate::model::blocks::Block;
        if self.placement_of(window).is_none_or(|p| !p.shows_block(Block::Account)) {
            self.change_view(window, |view| view.layout_notice = Some(why.clone()));
        }
        if self.has_settings(window) {
            self.layouts.copies.editor.outcome = Some(Err(why.clone()));
        }
        self.say_in(window, why);
    }
}

#[cfg(test)]
mod tests;
