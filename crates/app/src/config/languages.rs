//! The person's language packs, `languages/<tag>.toml` in the config
//! folder: each file read and kept, and the language chosen from them.

use super::read;
use crate::language::{self, Languages, OwnPack, Tag};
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
pub(super) fn files(dir: &Path, last: &[LanguageFile], problems: &mut Vec<String>) -> Vec<LanguageFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().to_str().map(str::to_string))
        .filter(|name| name.ends_with(".toml") && !name.starts_with('.'))
        .take(4 * MAX_FILES)
        .collect();
    names.sort();
    if names.len() > MAX_FILES {
        problems.push(format!("{FOLDER}/: only the first {MAX_FILES} languages are read"));
        names.truncate(MAX_FILES);
    }
    names
        .into_iter()
        .map(|name| {
            let path = dir.join(&name);
            if !path.exists() {
                problems.push(language::readable(&format!("{FOLDER}/{name}: it is a link to a file that isn't there")));
                return LanguageFile { path, own: None };
            }
            let own = own_pack(&name, &path, problems)
                .or_else(|| last.iter().find(|file| file.path == path).and_then(|file| file.own.clone()));
            LanguageFile { path, own }
        })
        .collect()
}

/// The file `name`, read; what's wrong in it goes to `problems`.
fn own_pack(name: &str, path: &Path, problems: &mut Vec<String>) -> Option<OwnPack> {
    let mut say = |why: String| problems.push(language::readable(&format!("{FOLDER}/{name}{why}")));
    let Some(tag) = name.strip_suffix(".toml").and_then(Tag::parse) else {
        say(": name it after its language's tag, such as ja.toml or pt-BR.toml".into());
        return None;
    };
    let text = match read(path) {
        Ok(text) => text?,
        Err(why) => {
            say(format!(": {why}"));
            return None;
        }
    };
    let pack = match language::read(&text) {
        Ok(pack) => pack,
        Err(error) => {
            say(format!(" {}", Problem::from_toml(&text, &error)));
            return None;
        }
    };
    let faults = language::faults(&tag, &pack);
    for fault in faults.iter().take(MAX_PROBLEMS) {
        say(format!(" line {}: {}", fault.line(&text), fault.what));
    }
    if faults.len() > MAX_PROBLEMS {
        say(format!(": and {} more", faults.len() - MAX_PROBLEMS));
    }
    Some(OwnPack { tag, pack: Arc::new(language::known(pack)) })
}

/// The language `chosen`, or English when no pack has it, which is said with
/// its line in `settings`, the text of `settings.toml`.
pub(super) fn choose(
    chosen: &Tag,
    files: &[LanguageFile],
    settings: Option<&str>,
    problems: &mut Vec<String>,
) -> Languages {
    let own: Vec<OwnPack> = files.iter().filter_map(|file| file.own.clone()).collect();
    if let Some(languages) = Languages::choose(chosen, &own) {
        return languages;
    }
    let why = format!("there is no language pack for `{chosen}`: Yori is in English");
    problems.push(format!("settings.toml {}", Problem::at(settings.unwrap_or_default(), "language", why)));
    Languages::choose(&Tag::english(), &own).expect("English is built in")
}

#[cfg(test)]
mod tests;
