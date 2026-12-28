//! `settings.toml`, read over the settings that applied before.

use super::files::{links_to_nothing, read};
use crate::language::messages::config as says;
use crate::language::{Said, Theirs};
use crate::model::settings::Settings;
use std::path::Path;

const FILE: &str = "settings.toml";

/// The settings of the config folder `config`, over `last`, and the file's
/// text, if there is one that can be read. What is wrong in it goes in
/// `problems`.
pub(super) fn load(config: &Path, last: &Settings, problems: &mut Vec<Said>) -> (Settings, Option<String>) {
    let path = config.join(FILE);
    match read(&path) {
        Ok(Some(text)) => {
            let (settings, wrong, _) = Settings::parse_over(&text, last);
            problems.extend(wrong.into_iter().map(|p| p.of(FILE)));
            (settings, Some(text))
        }
        Ok(None) if links_to_nothing(&path) => {
            problems.push(says::of_file(Theirs::path(FILE), says::link_to_nothing()).into());
            (Settings::default().of_an_unread_file(), None)
        }
        Ok(None) => (Settings::default(), None),
        Err(why) => {
            problems.push(says::of_file(Theirs::path(FILE), why).into());
            (last.of_an_unread_file(), None)
        }
    }
}
