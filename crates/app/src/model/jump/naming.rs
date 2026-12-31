//! Jump anywhere while it takes a name for a copy of a layout: its field is
//! the name's, and all it lists is the copying.

use super::super::commands::Command;
use super::super::layouts::Copying;
use super::{Item, Jump, Mode, Target};
use crate::language::messages::{jump, layouts};
use crate::language::{Languages, Message};

impl Copying {
    /// The command that does it.
    pub fn command(self) -> Command {
        match self {
            Copying::AsShown => Command::SaveLayoutAs,
            Copying::AsWritten | Copying::ToEdit => Command::DuplicateLayout,
        }
    }
}

impl Item {
    /// The one row there is as a name is typed.
    pub fn naming(copying: Copying) -> Item {
        let title = match copying {
            Copying::AsShown => layouts::save_as(),
            Copying::AsWritten | Copying::ToEdit => layouts::duplicate_as(),
        };
        let target = Target::NameLayout(copying);
        Item { target, title: title.into(), detail: None, key: None, runs: None }
    }
}

impl Jump {
    /// Open for a name to do `copying` under.
    pub fn naming(copying: Copying, languages: &Languages) -> Jump {
        Jump::in_mode(Mode::Naming(copying), vec![Item::naming(copying)], &[], languages)
    }

    /// What the empty field says.
    pub fn hint(&self) -> Message {
        match self.mode {
            Mode::Naming(_) => layouts::name_hint(),
            Mode::Layouts => layouts::search_hint(),
            Mode::Anywhere | Mode::Terminal(_) => jump::hint(),
        }
    }
}
