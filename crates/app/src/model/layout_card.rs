//! The card that says what a window's layout has no place for, or what is
//! wrong with a layout's file; and what it gives an agent to mend it.

mod asked;
mod for_agent;
#[cfg(test)]
mod tests;

pub use asked::Asked;
pub use for_agent::Surroundings;

use super::layouts::{FILE, Mistake, shown_word};
use crate::language::messages::layouts as says;
use crate::language::{Said, Theirs};
use std::sync::Arc;

/// The card over a window's foot.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutCard {
    /// The layout it is about.
    pub layout: String,
    /// The text of its file, where it could be read: none for Yori's own.
    pub text: Option<Arc<str>>,
    /// What it says of it.
    pub about: CardAbout,
}

/// What the card says.
#[derive(Debug, Clone, PartialEq)]
pub enum CardAbout {
    /// The person asked for something the layout has no place for.
    NoPlace(Asked),
    /// Nothing is as the layout's file says.
    BadFile(Mistake),
}

impl LayoutCard {
    /// What is wrong, in a few words.
    pub fn title(&self) -> Said {
        match &self.about {
            CardAbout::NoPlace(asked) => asked.nowhere.clone().into(),
            CardAbout::BadFile(_) => says::bad_file(Theirs::name(shown_word(&self.layout))).into(),
        }
    }

    /// What it is, and what would be right.
    pub fn sentence(&self) -> Said {
        match &self.about {
            CardAbout::NoPlace(asked) => says::no_block(Theirs::code(asked.needs.as_str())).into(),
            CardAbout::BadFile(mistake) => mistake.wrong.says.clone().into(),
        }
    }

    /// Where in which file, if it is about one.
    pub fn place(&self) -> Option<Said> {
        let CardAbout::BadFile(mistake) = &self.about else { return None };
        let file = Theirs::path(format!("layouts/{}/{FILE}", shown_word(&self.layout)));
        Some(match &mistake.at {
            Some(at) => says::at_place(file, Theirs::number(at.line), Theirs::number(at.column)).into(),
            None => says::at_file(file).into(),
        })
    }

    /// The page it can open outside Yori, where that was asked for.
    pub fn page(&self) -> Option<&str> {
        let CardAbout::NoPlace(asked) = &self.about else { return None };
        asked.page.as_deref()
    }
}
