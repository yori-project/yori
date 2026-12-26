//! Discarding a Not staged file's or hunk's changes, from its icon, the git
//! menu or a command: asked first, every time, except Restore file, which
//! throws nothing away; then queued as any change is.

use super::super::Workspace;
use super::super::prompt::{Asked, Prompt};
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::changes::{discard_label, discard_question};
use crate::model::commands::Git;
use crate::model::layout::PaneId;
use yori_client::git::Discard;

impl Workspace {
    /// `changes.discard-file [path]`: `path`, else the file shown, which
    /// must be in Not staged.
    pub(super) fn discard_file_command(&mut self, args: &[String]) -> Result<(), Said> {
        let pane = self.view_pane()?;
        let view = &self.changes[&pane];
        let discard = match args.first() {
            Some(path) => view.file_discard(path)?,
            None => view.shown_discard()?,
        };
        self.ask_discard(pane, discard)
    }

    /// `changes.discard-hunk [path n]`: that hunk (from 1), else the one the
    /// keys are on in the file shown.
    pub(super) fn discard_hunk_command(&mut self, args: &[String]) -> Result<(), Said> {
        let pane = self.view_pane()?;
        let (path, index) = self.named_hunk(pane, Git::DiscardHunk, args)?;
        let discard = self.changes[&pane].hunk_discard(&path, index)?;
        self.ask_discard(pane, discard)
    }

    /// Discard `path`'s not-staged changes in `pane`'s view, asking first.
    pub(super) fn ask_discard_file(&mut self, pane: PaneId, path: &str) -> Result<(), Said> {
        let discard = self.changes.get(&pane).ok_or_else(refusals::changes_closed)?.file_discard(path)?;
        self.ask_discard(pane, discard)
    }

    /// Ask `discard`'s question over `pane`; Restore file is queued at once.
    pub(super) fn ask_discard(&mut self, pane: PaneId, discard: Discard) -> Result<(), Said> {
        let Some(text) = discard_question(&discard) else { return self.queue_write(pane, discard) };
        let confirm = discard_label(discard.kind()).into();
        self.win_mut().prompt = Some(Prompt {
            text: text.into(),
            confirm,
            dimmed: None,
            action: Asked::Discard { pane, discard },
            pane: Some(pane),
        });
        Ok(())
    }

    /// The question was answered yes: `discard` joins the queue as it was
    /// read, its file checked again when it runs; a hunk's waits for no
    /// change, as when it was asked, else the window says why.
    pub(in super::super) fn run_discard(&mut self, pane: PaneId, discard: Discard) {
        let ready: Result<_, Said> = self.changes.get(&pane).ok_or_else(|| refusals::changes_closed().into());
        let queued = ready.and_then(|v| v.discard_ready(&discard)).and_then(|()| self.queue_write(pane, discard));
        if let Err(why) = queued {
            self.say(why);
        }
    }
}

#[cfg(test)]
mod tests;
