//! The snippets in the window's model: those read from `snippets.toml`, the
//! draft being written in Settings, the change being written to the file,
//! and what waits for either. Running one is [`run`]'s; what may leave a
//! draft behind is [`leaving`]'s. The window hands [`Snippets::take_change`]
//! to the config thread and brings its answer back
//! ([`Workspace::on_snippets_changed`]).

mod leaving;
mod run;

use super::super::jump::{Item, Target};
use super::super::layout::PaneId;
use super::super::snippets::{Change, Draft, Snippet, Start, kept_command};
use super::prompt::{Asked, Prompt};
use super::{Section, Workspace};
pub use leaving::{MoveTo, Next, QuickOp};

/// What is known of the snippets.
#[derive(Debug, Default)]
pub struct Snippets {
    /// The snippets as last read, in their file's order.
    pub list: Vec<Snippet>,
    /// The one being written, while the form is open.
    pub draft: Option<Draft>,
    /// The row the keys are on in Settings, with no form open: a snippet's
    /// handle, or `None` for "New snippet".
    pub row: Option<String>,
    /// How the last change to the file went, until the next or another
    /// section.
    pub said: Option<Result<(), String>>,
    /// The change being written.
    writing: Option<Writing>,
    /// The change the config thread hasn't been given yet.
    change: Option<Change>,
    /// What is done once the change being written is.
    waiting: Option<Next>,
    /// Whether a quit that had to wait may go on, once that is known.
    quit: Option<bool>,
    /// How many drafts there have been.
    drafts: u64,
}

/// What a change being written came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writing {
    /// The draft, saved. `back`: the focus may go back to the pane it was
    /// started from, nothing having been pressed since.
    Draft { back: bool },
    /// A snippet deleted.
    Deletion,
}

impl Snippets {
    /// The snippet known by `handle`.
    pub fn find(&self, handle: &str) -> Option<&Snippet> {
        self.list.iter().find(|s| s.handle == handle)
    }

    /// Whether a change is being written.
    pub fn is_writing(&self) -> bool {
        self.writing.is_some()
    }

    /// How the last change to the file went, in words: "saved", or why it
    /// couldn't be.
    pub fn status(&self) -> Option<String> {
        Some(match self.said.as_ref()? {
            Ok(()) => "saved".into(),
            Err(why) => format!("couldn't save: {why}"),
        })
    }

    /// The change to give the config thread, if one was asked for.
    pub fn take_change(&mut self) -> Option<Change> {
        self.change.take()
    }

    fn write(&mut self, writing: Writing, change: Change) {
        self.writing = Some(writing);
        self.change = Some(change);
        self.said = None;
    }

    /// Queue a snippet edit needed before saving a quick action referencing a
    /// hand-written snippet without an id (M5v open question 7A).
    pub(in super::super) fn queue_edit_for_quick_action(&mut self, change: Change) {
        self.write(Writing::Deletion, change);
    }
}

impl Workspace {
    /// Whether Settings shows its Snippets section and has the focus.
    pub fn snippets_shown(&self) -> bool {
        self.settings_shown() && self.settings_section == Section::Snippets
    }

    /// Whether the form is open and has the focus: its fields take the keys.
    pub fn snippet_form_shown(&self) -> bool {
        self.snippets_shown() && self.snippets.draft.is_some()
    }

    /// `snippet.create`: a draft of the focused pane's selection. The
    /// selection is read before Settings takes the focus. What a program
    /// copied by itself isn't one.
    pub(super) fn create_snippet(&mut self) -> Result<(), String> {
        let selected = self.selection_text().ok_or("select the command to make a snippet of first")?;
        let command = kept_command(&selected)?;
        let pane = self.layout.focused().ok_or("there's no pane to make a snippet from")?;
        self.start_draft(Start::Selection { command, pane });
        Ok(())
    }

    /// Open the form from `start`, once the draft there is may be left.
    pub fn start_draft(&mut self, start: Start) {
        if self.draft_holds(Next::Draft(start.clone())) {
            return;
        }
        self.open_settings();
        self.show_section(Section::Snippets);
        self.section_menu_left();
        self.snippets.drafts += 1;
        self.snippets.said = None;
        self.snippets.draft = Some(Draft::new(self.snippets.drafts, start));
    }

    /// Change the draft: nothing while it is being written, which only
    /// keeps the focus from leaving Settings under the person's keys.
    pub fn change_draft<T>(&mut self, change: impl FnOnce(&mut Draft) -> T) -> Option<T> {
        if let Some(Writing::Draft { back }) = &mut self.snippets.writing {
            *back = false;
            return None;
        }
        let draft = self.snippets.draft.as_mut()?;
        (draft.error, draft.reveal) = (None, true);
        let done = change(draft);
        draft.input_mut(draft.field).follow_caret();
        self.version += 1;
        Some(done)
    }

    /// Save the draft (⌘Enter, "Save"): what it says is checked here, and
    /// written by the config thread. `reading`: a clipboard is being read,
    /// perhaps for it.
    pub fn save_draft(&mut self, reading: bool) {
        self.version += 1;
        if self.snippets.is_writing() {
            return;
        }
        let Some(draft) = self.snippets.draft.as_mut() else { return };
        let text = match draft.text() {
            _ if reading => Err("a paste is still being read".to_string()),
            _ if draft.is_composing() => Err("finish what the input method is composing first".into()),
            text => text,
        };
        match text {
            Err(why) => draft.error = Some(why),
            Ok(to) => {
                draft.error = None;
                let change = match draft.editing() {
                    Some(from) => Change::Edit { from: from.clone(), to },
                    None => Change::Add(to),
                };
                self.snippets.write(Writing::Draft { back: true }, change);
            }
        }
    }

    /// Leave the draft (Escape, "Cancel"), asking first if it would lose
    /// something.
    pub fn cancel_draft(&mut self) {
        self.version += 1;
        let _ = self.draft_holds(Next::Nothing);
    }

    /// Ask to delete the snippet known by `handle`.
    pub fn ask_to_delete_snippet(&mut self, handle: &str) {
        let Some(snippet) = self.snippets.find(handle).cloned() else { return };
        self.version += 1;
        self.win_mut().prompt = Some(Prompt {
            text: format!("Delete the snippet `{}`? Its command goes from this device.", snippet.name),
            confirm: "Delete".into(),
            dimmed: None,
            action: Asked::DeleteSnippet(snippet),
            pane: None,
        });
    }

    /// The question was answered yes: `snippet` goes, as it was when asked.
    /// Its row stays until the file is written.
    pub(super) fn delete_snippet(&mut self, snippet: Snippet) {
        if self.snippets.is_writing() {
            self.say("a snippet is still being saved".into());
            return;
        }
        self.snippets.write(Writing::Deletion, Change::Delete(snippet));
    }

    /// The config thread said how the change it was given went, the
    /// snippets as they are now read before.
    pub fn on_snippets_changed(&mut self, result: Result<(), String>) {
        let Some(writing) = self.snippets.writing.take() else { return };
        self.version += 1;
        if self.finish_pending_snippet_save(result.clone()) {
            return;
        }
        let waiting = self.snippets.waiting.take();
        self.snippets.said = Some(result.clone());
        if let Err(why) = result {
            if let (Writing::Draft { .. }, Some(draft)) = (writing, self.snippets.draft.as_mut()) {
                draft.error = Some(why);
            }
            self.stay_with_the_draft(waiting);
            return;
        }
        let back = match writing {
            Writing::Draft { back } => self.snippets.draft.take().and_then(|d| d.pane()).filter(|_| back),
            Writing::Deletion => None,
        };
        match (waiting, back) {
            (Some(next), _) => self.go_on(next),
            (None, Some(pane)) => self.back_to(pane),
            (None, None) => {}
        }
    }

    /// The focus back to `pane`, if it is still open and Settings, in the
    /// window in front, still has the focus.
    fn back_to(&mut self, pane: PaneId) {
        let window = self.front_window();
        let in_settings = self.layout.active_in(window).map(|t| t.focus) == self.settings_tab;
        if in_settings && self.layout.tab_of(pane).is_some() && self.layout.focus(pane) {
            self.relayout();
            self.layout_changed = true;
        }
    }

    /// Each snippet for Jump anywhere: found by its name, its whole command
    /// with it, so one that changes is seen to.
    pub(super) fn snippet_items(&self) -> Vec<Item> {
        let item = |s: &Snippet| Item {
            target: Target::Snippet(s.handle.clone()),
            title: s.name.clone(),
            detail: s.command.clone(),
            key: None,
        };
        self.snippets.list.iter().map(item).collect()
    }

    /// Move the keys by `step` over "New snippet" and the rows, held at the
    /// ends.
    pub fn step_snippet_row(&mut self, step: isize) {
        let rows = &self.snippets.list;
        let at = self.snippets.row.as_ref().and_then(|h| rows.iter().position(|s| s.handle == *h));
        let to = at.map_or(0, |i| i as isize + 1).saturating_add(step).clamp(0, rows.len() as isize);
        self.snippets.row = usize::try_from(to - 1).ok().map(|i| rows[i].handle.clone());
        self.version += 1;
    }

    /// Open the row the keys are on: its snippet, or a new one.
    pub fn open_snippet_row(&mut self) {
        let snippet = self.snippets.row.as_ref().and_then(|h| self.snippets.find(h)).cloned();
        self.start_draft(snippet.map_or(Start::Empty, Start::Snippet));
    }
}

#[cfg(test)]
mod tests;
