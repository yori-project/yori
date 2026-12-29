//! Jump anywhere while it takes a name for a copy of a layout: its field is
//! the name's, and all it lists is the copying.

use super::super::commands::Command;
use super::super::layouts::Copying;
use super::{Item, Jump, Target};
use crate::language::messages::{jump, layouts};
use crate::language::{Languages, Message};

impl Copying {
    /// The command that does it.
    pub fn command(self) -> Command {
        match self {
            Copying::AsShown => Command::SaveLayoutAs,
            Copying::AsWritten => Command::DuplicateLayout,
        }
    }
}

impl Item {
    /// The one row there is as a name is typed.
    pub fn naming(copying: Copying) -> Item {
        let title = match copying {
            Copying::AsShown => layouts::save_as(),
            Copying::AsWritten => layouts::duplicate_as(),
        };
        let target = Target::NameLayout(copying);
        Item { target, title: title.into(), detail: None, key: None, runs: None }
    }
}

impl Jump {
    /// Open for a name to do `copying` under.
    pub fn naming(copying: Copying, languages: &Languages) -> Jump {
        let mut jump = Jump::new(Vec::new(), &[], languages);
        jump.naming = Some(copying);
        jump.set_items(vec![Item::naming(copying)], &[], languages);
        jump
    }

    /// What the empty field says.
    pub fn hint(&self) -> Message {
        if self.naming.is_some() { layouts::name_hint() } else { jump::hint() }
    }
}
