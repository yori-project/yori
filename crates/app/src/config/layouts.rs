//! The person's layouts, `layouts/<name>/layout.json` in the config folder:
//! their names, and the files of those in use. A layout may be a stranger's,
//! so its file is opened without following a link, or waiting for anything.

#[cfg(test)]
mod tests;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;
mod writing;

use crate::language::messages::{config as config_says, layouts as says};
use crate::language::{Said, Theirs};
use crate::model::layouts::names::{NameRefused, allowed, same};
use crate::model::layouts::{FileRead, Found, MAX_FILE, Wrong, read, shown_word};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(unix)]
use unix::layout_file;
#[cfg(windows)]
use windows::layout_file;
pub(super) use writing::write;

/// Editors can use both files offline. A name already taken belongs to
/// the person, even if it is a link or an older Yori put it there.
pub(super) fn supply_references(config: &Path) {
    use crate::model::layouts::{GUIDE, SCHEMA};
    let references = [
        (SCHEMA, include_str!("../../layouts/layout-schema-1.json")),
        (GUIDE, include_str!("../../layouts/guide-1.md")),
    ];
    for (name, text) in references {
        if let Err(why) = writing::supply(config, name, text) {
            eprintln!("yori-app: writing {FOLDER}/{name}: {why}");
        }
    }
}

/// The folder, in the config folder.
pub(super) const FOLDER: &str = "layouts";
/// The most layouts listed.
const MAX_LAYOUTS: usize = 256;

/// The layouts of the config folder `config`: the files of those `last` had
/// are read again, and one that says what it did isn't gone through again.
/// What can't be used, or is passed over, goes to `problems`.
pub(super) fn load(config: &Path, last: &Found, problems: &mut Vec<Said>) -> Found {
    let dir = config.join(FOLDER);
    let mut found = Found { names: names(&dir, problems), files: Vec::new() };
    for before in &last.files {
        let file = file(&dir, found.named(&before.name), before);
        say_notices(&file, problems);
        found.files.push(file);
    }
    found
}

/// `found` with the files of the layouts `names`, and of no others: the launch
/// knows them only once it has the saved windows, after the folder was read.
pub fn read_in_use(config: &Path, mut found: Found, names: Vec<String>) -> Found {
    found.use_only(names);
    load(config, &found, &mut Vec::new())
}

/// The folders of the layouts `found` has in use: watched besides the
/// layouts' own. Windows watches all that is under the config folder.
#[cfg(unix)]
pub(super) fn folders(config: &Path, found: &Found) -> Vec<PathBuf> {
    let folder = |file: &FileRead| Some(config.join(FOLDER).join(found.named(&file.name)?));
    found.files.iter().filter_map(folder).collect()
}

/// The names of the layouts in `dir`, in byte order.
fn names(dir: &Path, problems: &mut Vec<Said>) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let folders = entries.filter_map(Result::ok).filter(|entry| entry.path().is_dir());
    let mut all: Vec<String> =
        folders.map(|entry| entry.file_name().to_string_lossy().into_owned()).take(4 * MAX_LAYOUTS).collect();
    all.sort();
    let mut names: Vec<String> = Vec::new();
    for name in all {
        match why_not(&name, &names) {
            Ok(true) => names.push(name),
            Ok(false) => {}
            Err(why) => problems.push(why),
        }
    }
    if names.len() > MAX_LAYOUTS {
        let too_many = config_says::too_many_files(Theirs::number(MAX_LAYOUTS));
        problems.push(config_says::of_file(Theirs::path("layouts/"), too_many).into());
        names.truncate(MAX_LAYOUTS);
    }
    names
}

/// Whether the folder `name` is a layout beside those `before` it, or why it
/// can't be one.
fn why_not(name: &str, before: &[String]) -> Result<bool, Said> {
    let refused = |why| config_says::of_file(Theirs::path(format!("{FOLDER}/{}/", shown_word(name))), why).into();
    match allowed(name) {
        Err(NameRefused::NotAName) => Err(refused(says::bad_name())),
        Err(NameRefused::Yoris) => Err(refused(says::yoris_name())),
        Ok(false) => Ok(false),
        Ok(true) => match before.iter().find(|other| same(other, name)) {
            Some(other) => Err(refused(says::same_name(Theirs::name(shown_word(other))))),
            None => Ok(true),
        },
    }
}

/// The file of the layout `before` was of, now in the folder `name` of `dir`
/// if it is there at all.
fn file(dir: &Path, name: Option<&str>, before: &FileRead) -> FileRead {
    let text = name.ok_or_else(Wrong::gone).and_then(|name| text(&dir.join(name)));
    let name = name.unwrap_or(&before.name).to_owned();
    match text {
        Err(wrong) => FileRead { name, text: None, says: Err(wrong.into()) },
        Ok(text) if before.text.as_deref() == Some(text.as_str()) => FileRead { name, ..before.clone() },
        Ok(text) => FileRead { name, says: read(&text).map(Arc::new), text: Some(text.into()) },
    }
}

/// The text of the layout in `folder`.
fn text(folder: &Path) -> Result<String, Wrong> {
    read_text(layout_file(folder)?)
}

fn read_text(file: File) -> Result<String, Wrong> {
    if !file.metadata().map_err(Wrong::cant_read)?.is_file() {
        return Err(Wrong::not_a_file());
    }
    let mut bytes = Vec::new();
    File::take(file, MAX_FILE + 1).read_to_end(&mut bytes).map_err(Wrong::cant_read)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(Wrong::too_big());
    }
    String::from_utf8(bytes).map_err(|_| Wrong::not_text())
}

/// What `file`'s layout says that this version passes over.
fn say_notices(file: &FileRead, problems: &mut Vec<Said>) {
    let Ok(layout) = &file.says else { return };
    problems.extend(layout.notices.iter().map(|notice| notice.said(&file.name)));
    if layout.more_notices > 0 {
        let name = Theirs::name(shown_word(&file.name));
        problems.push(says::more_notices(name, layout.more_notices as u64).into());
    }
}
