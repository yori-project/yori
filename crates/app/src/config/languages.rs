//! The person's language packs, `languages/<tag>.toml` in the config
//! folder: each file read and kept, and the language chosen from them.

use super::read;
use crate::language::messages::config as says;
use crate::language::{self, Languages, OwnPack, Said, Tag, Theirs};
use crate::model::Problem;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folder, in the config folder.
pub(super) const FOLDER: &str = "languages";
/// The most language files read.
const MAX_FILES: usize = 64;
/// The most problems said of one file.
const MAX_PROBLEMS: usize = 20;

/// A file of the person's in `languages/`, one that can't be used included.
#[derive(Debug, Clone)]
pub struct LanguageFile {
    /// Where it is.
    pub path: PathBuf,
    /// What it says: as it last read well, `None` if it never has.
    pub own: Option<OwnPack>,
}

/// The files of `dir`, by name. One that can't be read now, half written say,
/// keeps what it said in `last`.
pub(super) fn files(dir: &Path, last: &[LanguageFile], problems: &mut Vec<Said>) -> Vec<LanguageFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().to_str().map(str::to_string))
        .filter(|name| name.ends_with(".toml") && !name.starts_with('.'))
        .take(4 * MAX_FILES)
        .collect();
    names.sort();
    if names.len() > MAX_FILES {
        problems.push(says::too_many_languages(Theirs::number(MAX_FILES)).into());
        names.truncate(MAX_FILES);
    }
    names
        .into_iter()
        .map(|name| {
            let path = dir.join(&name);
            if !path.exists() {
                problems.push(says::of_file(shown_path(&name), says::link_to_nothing()).into());
                return LanguageFile { path, own: None };
            }
            let own = own_pack(&name, &path, problems)
                .or_else(|| last.iter().find(|file| file.path == path).and_then(|file| file.own.clone()));
            LanguageFile { path, own }
        })
        .collect()
}

/// The file `name`, read; what's wrong in it goes to `problems`.
fn own_pack(name: &str, path: &Path, problems: &mut Vec<Said>) -> Option<OwnPack> {
    let file = shown_path(name);
    let mut say = |why: Said| problems.push(says::of_file(file.clone(), why).into());
    let Some(tag) = name.strip_suffix(".toml").and_then(Tag::parse) else {
        say(says::name_language_file().into());
        return None;
    };
    let text = match read(path) {
        Ok(text) => text?,
        Err(why) => {
            say(why);
            return None;
        }
    };
    let pack = match language::read(&text) {
        Ok(pack) => pack,
        Err(error) => {
            problems.push(Problem::from_toml(&text, &error).of(language::readable(&format!("{FOLDER}/{name}"))));
            return None;
        }
    };
    let faults = language::faults(&tag, &pack);
    for fault in faults.iter().take(MAX_PROBLEMS) {
        let line = Theirs::number(fault.line(&text));
        problems.push(says::at_line(file.clone(), line, Theirs::error(language::readable(&fault.what))).into());
    }
    if faults.len() > MAX_PROBLEMS {
        problems.push(says::of_file(file, says::more_problems((faults.len() - MAX_PROBLEMS) as u64)).into());
    }
    Some(OwnPack { tag, pack: Arc::new(language::known(pack)) })
}

/// The file `name` as a problem names it.
fn shown_path(name: &str) -> Theirs {
    Theirs::path(language::readable(&format!("{FOLDER}/{name}")))
}

/// The language `chosen`, or English when no pack has it, which is said with
/// its line in `settings`, the text of `settings.toml`.
pub(super) fn choose(
    chosen: &Tag,
    files: &[LanguageFile],
    settings: Option<&str>,
    problems: &mut Vec<Said>,
) -> Languages {
    let own: Vec<OwnPack> = files.iter().filter_map(|file| file.own.clone()).collect();
    if let Some(languages) = Languages::choose(chosen, &own) {
        return languages;
    }
    let why = says::no_language_pack(Theirs::code(chosen.to_string()));
    problems.push(Problem::at(settings.unwrap_or_default(), "language", why).of("settings.toml"));
    Languages::choose(&Tag::english(), &own).expect("English is built in")
}

#[cfg(test)]
mod tests;
