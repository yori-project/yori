//! "Save as layout" and "Duplicate layout": the layout a window shows, made
//! into a file of the person's own that the window shows from then on.

use super::super::jump::Jump;
use super::super::layout::WindowId;
use super::super::layouts::names::{NameRefused, new_name, same};
use super::super::layouts::{Copying, Kept, Layout, NewFile, Over, with_changes};
use super::Workspace;
use super::prompt::{Asked, Prompt};
use super::windows::WindowState;
use crate::language::messages::{layouts as says, refusals};
use crate::language::{Said, Theirs};

/// A copy to be written, and what its window shows once it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    file: NewFile,
    window: WindowId,
    /// What the person changed that the file doesn't say.
    changes: Vec<Kept>,
}

/// The copies on their way to the disk.
#[derive(Default)]
pub struct Copies {
    asked: Vec<NewFile>,
    writing: Vec<Copy>,
}

impl Copies {
    /// The files to write that the config thread wasn't told of yet.
    pub fn take_asked(&mut self) -> Vec<NewFile> {
        std::mem::take(&mut self.asked)
    }
}

impl WindowState {
    /// What the layout it shows is copied as, and what the person changed
    /// that the copy's file doesn't say.
    fn copied(&self, copying: Copying, yoris: &Layout) -> (String, Vec<Kept>) {
        let layout = self.layout.shown().unwrap_or(yoris);
        match copying {
            Copying::AsShown => (with_changes(&layout.text, &self.changed()), Vec::new()),
            Copying::AsWritten => (layout.text.to_string(), layout.kept(self.changed())),
        }
    }
}

impl Workspace {
    /// `layout.save-as [name]` and `layout.duplicate [name]`: without a name,
    /// Jump anywhere's field takes one.
    pub(super) fn copy_layout_command(&mut self, copying: Copying, args: &[String]) -> Result<(), Said> {
        match args {
            [] => {
                let naming = Jump::naming(copying, &self.languages);
                self.win_mut().person_card = None;
                self.win_mut().jump = Some(naming);
                Ok(())
            }
            [name] => self.copy_layout(copying, name),
            _ => {
                let usage = match copying {
                    Copying::AsShown => "layout.save-as [name]",
                    Copying::AsWritten => "layout.duplicate [name]",
                };
                Err(refusals::usage(Theirs::code(usage)).into())
            }
        }
    }

    /// Copy the layout this window shows into one called `name`: at once, or
    /// once the person agrees that the one of that name goes.
    pub fn copy_layout(&mut self, copying: Copying, name: &str) -> Result<(), Said> {
        let name = name.trim();
        new_name(name).map_err(|why| match why {
            NameRefused::NotAName => says::bad_new_name(),
            NameRefused::Yoris => says::yoris_new_name(Theirs::name(name)),
        })?;
        let there = self.layouts.found.names.iter().find(|there| same(there, name)).cloned();
        let read = there.as_ref().and_then(|there| self.layouts.text_of(there));
        let (text, changes) = self.win().copied(copying, &self.layouts.yoris_layout);
        let over = if there.is_some() { Over::Asked(read) } else { Over::Nothing };
        let file = NewFile { name: there.clone().unwrap_or_else(|| name.into()), text, over };
        let copy = Copy { file, window: self.layout.current(), changes };
        match there {
            None => self.write_copy(copy),
            Some(there) => {
                self.win_mut().prompt = Some(Prompt {
                    text: says::replace_question(Theirs::name(there)).into(),
                    confirm: says::replace().into(),
                    dimmed: None,
                    action: Asked::ReplaceLayout(Box::new(copy)),
                    pane: None,
                });
            }
        }
        Ok(())
    }

    pub(super) fn write_copy(&mut self, copy: Copy) {
        self.layouts.copies.asked.push(copy.file.clone());
        self.layouts.copies.writing.push(copy);
    }

    /// The copy called `name` is written, and the folder read again; or it
    /// can't be, and why. Its window shows it.
    pub fn on_layout_copied(&mut self, name: &str, result: Result<(), Said>) {
        let writing = &mut self.layouts.copies.writing;
        let Some(at) = writing.iter().position(|copy| copy.file.name == name) else { return };
        let Copy { window, changes, .. } = writing.remove(at);
        if let Err(why) = result {
            return self.say_in(window, why);
        }
        self.show_copy(window, name, changes);
        self.say_in(window, says::copied(Theirs::name(name)));
    }
}

#[cfg(test)]
mod tests;
