//! A language chosen whose region this system has no font for: what is asked
//! and done until there is one, the language in use staying meanwhile. Its
//! own module as what stands between choosing a language and reading it.

use super::{Asked, Prompt, Workspace};
use crate::language::messages::{settings as says, words};
use crate::language::{Languages, Message, Said, Tag, Theirs};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The language waiting for a font, if one is.
#[derive(Debug, Default)]
pub struct LanguageFont {
    waiting: Option<Waiting>,
    /// The number of the last attempt: what an older one finds is ignored.
    attempt: Arc<AtomicU64>,
}

#[derive(Debug)]
struct Waiting {
    languages: Arc<Languages>,
    step: Step,
}

/// How far finding the font is.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The installed fonts are being read.
    Looking,
    /// The person is asked whether to download the font.
    Asking {
        /// Its name.
        font: &'static str,
        /// Its size.
        bytes: u64,
        /// Why the last download failed, if one did.
        failed: Option<Said>,
    },
    /// They said yes: the download is to start.
    Accepted,
    /// They said no: the language in use is to be written back as chosen.
    Declined,
    /// It is being downloaded.
    Downloading {
        /// Its name.
        font: &'static str,
        /// How much has come, of a hundred.
        percent: u64,
    },
}

/// One attempt at finding or fetching a font.
#[derive(Debug, Clone)]
pub struct Attempt {
    number: u64,
    last: Arc<AtomicU64>,
}

impl Attempt {
    /// Whether nothing was chosen or answered since.
    pub fn is_current(&self) -> bool {
        self.last.load(Ordering::SeqCst) == self.number
    }
}

impl LanguageFont {
    /// Wait for a font for `languages`: a new attempt.
    pub fn wait(&mut self, languages: Arc<Languages>, step: Step) -> Attempt {
        self.waiting = Some(Waiting { languages, step });
        self.next_attempt()
    }

    /// The same language with its files read again: `false` when it isn't
    /// the one waited for.
    pub fn still(&mut self, languages: &Arc<Languages>) -> bool {
        let Some(waiting) = self.waiting.as_mut().filter(|w| w.languages.chosen() == languages.chosen()) else {
            return false;
        };
        waiting.languages = languages.clone();
        true
    }

    /// Move on to `step`: a new attempt.
    pub fn go_to(&mut self, step: Step) -> Attempt {
        if let Some(waiting) = &mut self.waiting {
            waiting.step = step;
        }
        self.next_attempt()
    }

    /// Say how much has come.
    pub fn downloaded(&mut self, so_far: u64) {
        if let Some(Waiting { step: Step::Downloading { percent, .. }, .. }) = &mut self.waiting {
            *percent = so_far;
        }
    }

    /// Wait no more: the language that waited, if one did.
    pub fn done(&mut self) -> Option<Arc<Languages>> {
        self.next_attempt();
        self.waiting.take().map(|waiting| waiting.languages)
    }

    /// The language waited for.
    pub fn languages(&self) -> Option<&Arc<Languages>> {
        self.waiting.as_ref().map(|waiting| &waiting.languages)
    }

    /// How far finding its font is.
    pub fn step(&self) -> Option<&Step> {
        self.waiting.as_ref().map(|waiting| &waiting.step)
    }

    /// What the footer says of the download, while there is one.
    pub fn footer(&self) -> Option<Message> {
        let Some(Step::Downloading { font, percent }) = self.step() else { return None };
        Some(says::font_downloading(Theirs::name(*font), Theirs::number(percent)))
    }

    fn next_attempt(&self) -> Attempt {
        Attempt { number: self.attempt.fetch_add(1, Ordering::SeqCst) + 1, last: self.attempt.clone() }
    }
}

impl Workspace {
    /// The language chosen, which may still wait for a font: `languages` has
    /// the one in use.
    pub fn language_chosen(&self) -> &Tag {
        self.language_font.languages().unwrap_or(&self.languages).chosen()
    }

    /// Ask about the download in the window in front, when it is time to and
    /// nothing else is asked there; and no longer once there is no need.
    pub fn ask_for_language_font(&mut self) {
        let asked = |window: &super::WindowState| {
            window.prompt.as_ref().is_some_and(|prompt| prompt.action == Asked::LanguageFont)
        };
        let Some(Waiting { languages, step: Step::Asking { font, bytes, failed } }) = &self.language_font.waiting
        else {
            for window in self.windows.values_mut().filter(|window| asked(window)) {
                window.prompt = None;
            }
            return;
        };
        if self.win().prompt.is_some() || self.windows.values().any(asked) {
            return;
        }
        let size = Theirs::number(format!("{:.1}", *bytes as f64 / 1e6));
        let question = says::font_question(Theirs::name(languages.name()), Theirs::name(*font), size);
        let text = match failed {
            Some(why) => says::font_question_again(why.clone(), question),
            None => question,
        };
        self.win_mut().prompt = Some(Prompt {
            text: text.into(),
            confirm: words::download().into(),
            dimmed: None,
            action: Asked::LanguageFont,
            pane: None,
        });
        self.version += 1;
    }

    /// The question about the download was answered.
    pub(super) fn answer_language_font(&mut self, yes: bool) {
        if !matches!(self.language_font.step(), Some(Step::Asking { .. })) {
            return;
        }
        self.language_font.go_to(if yes { Step::Accepted } else { Step::Declined });
    }
}

#[cfg(test)]
mod tests;
