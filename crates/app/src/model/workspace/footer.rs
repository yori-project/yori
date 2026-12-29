//! What the sidebar's footer says beside the settings button, quietly
//! (never a bar): the last refusal, what's wrong in the person's files, a
//! newer build installed, or that the daemon is being connected to; and
//! saying a refusal there.

use super::{Daemon, Workspace};
use crate::language::Said;
use crate::language::messages::footer;

impl Workspace {
    /// What the sidebar's footer says beside the settings button, quietly
    /// (never a bar): the last refused command, until the next one runs;
    /// else how far a language's font has come; else what's wrong in the
    /// person's files, until it's fixed; else that a newer build is
    /// installed; else that it's connecting.
    pub fn footer(&self) -> Option<Said> {
        if let Some(message) = &self.win().message {
            return Some(message.clone());
        }
        if let Some(downloading) = self.language_font.footer() {
            return Some(downloading.into());
        }
        match (self.problems.as_slice(), &self.daemon) {
            ([one], _) => Some(one.clone()),
            ([_, ..], _) => Some(footer::problems(self.problems.len() as u64).into()),
            _ if self.new_build => Some(footer::new_build().into()),
            ([], Daemon::Connecting) => Some(footer::connecting().into()),
            _ => None,
        }
    }

    /// A command needs a visible answer even with the footer folded away.
    pub fn refuse(&mut self, why: Said) {
        if self.is_on_the_card(&why) {
            self.win_mut().message = None;
            self.win_mut().message_about = None;
            return;
        }
        if self.outside().first(crate::model::blocks::Block::Account).is_none() {
            self.win_mut().layout_notice = Some(why.clone());
        }
        self.say(why);
    }

    /// Say `why` in the footer (a refusal, a failure): until the next
    /// command runs, or, when it says a machine can't be reached now,
    /// until that machine's state changes. The window says every refusal
    /// [`Workspace::run`] gave it again through here, so this must keep
    /// what `run` found.
    pub fn say(&mut self, why: impl Into<Said>) {
        let why = why.into();
        self.version += 1;
        self.win_mut().message_about = self.refusal_about(&why);
        self.win_mut().message = Some(why);
    }

    /// Say `why` in the footer of window `window` (where something asked
    /// from it was answered), in front or not.
    pub fn say_in(&mut self, window: super::super::layout::WindowId, why: impl Into<Said>) {
        let why = why.into();
        self.version += 1;
        let about = self.refusal_about(&why);
        self.change_view(window, |v| {
            v.message_about = about;
            v.message = Some(why);
        });
    }

    /// Say `full` in the footer, or `short` where it doesn't fit: what it names
    /// (a pane) is in both.
    pub fn say_short(&mut self, full: impl Into<Said>, short: impl Into<Said>) {
        let (full, short) = (full.into(), short.into());
        self.win_mut().message_short = Some((full.clone(), short));
        self.say(full);
    }

    /// The footer's message said shorter, while it is the one shown.
    pub fn footer_short(&self) -> Option<&Said> {
        let (full, short) = self.win().message_short.as_ref()?;
        (self.footer().as_ref() == Some(full)).then_some(short)
    }
}

#[cfg(test)]
impl Workspace {
    /// The footer's words in English.
    pub fn footer_says(&self) -> Option<String> {
        self.footer().map(|said| said.in_english())
    }

    /// The last message's words in English.
    pub fn message_says(&self) -> Option<String> {
        self.win().message.as_ref().map(Said::in_english)
    }
}
