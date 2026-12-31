//! The person's layouts, `layouts/<name>/layout.json` in the config folder:
//! their names, and the files of those in use. A layout may be a stranger's,
//! so its file is opened without following a link, or waiting for anything.

#[cfg(all(test, unix))]
mod tests;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;
mod writing;

use crate::language::messages::{config as config_says, layouts as says};
use crate::language::{Said, Theirs};
use crate::model::layouts::names::{NameRefused, allowed, new_name, same};
use crate::model::layouts::{FileRead, Found, MAX_FILE, Wrong, read, shown_word};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(unix)]
use unix::open_folder;
#[cfg(unix)]
pub(super) use unix::open_in;
#[cfg(windows)]
use windows::open_folder;
#[cfg(windows)]
pub(super) use windows::open_in;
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

/// Callback fired on the UI thread after a config-thread layout write and reload.
pub(crate) type LayoutWriteDone = Box<dyn FnOnce() + Send>;
/// Work unit run on the config thread to validate and save a layout.
pub(crate) type LayoutWriteWork = Box<dyn FnOnce(&Path) -> (bool, LayoutWriteDone) + Send>;

/// The folder, in the config folder.
pub(crate) const FOLDER: &str = "layouts";
/// The most layouts listed.
const MAX_LAYOUTS: usize = 256;

/// Read the folder's spelling and text afresh, without following links.
pub(crate) fn text_for_check(config: &Path, name: &str) -> Result<(String, String), Wrong> {
    if allowed(name) != Ok(true) {
        return Err(Wrong::gone());
    }
    let root = open_in(&open_folder(config)?, FOLDER)?;
    let folders = names(&config.join(FOLDER), &mut Vec::new(), Listing::Check);
    let folder = folders.into_iter().find(|folder| same(folder, name)).ok_or_else(Wrong::gone)?;
    let path = format!("{folder}/{}", crate::model::layouts::FILE);
    let text = read_text(open_in(&root, &path)?)?;
    Ok((folder, text))
}

/// Atomically save validated layout JSON for `name`, refusing built-ins,
/// non-portable folder names, symlinked folders, and creation past
/// [`MAX_LAYOUTS`]. Resolves existing folders case-insensitively against the
/// picker's namespace and returns the canonical folder spelling written.
pub(crate) fn save_text(config: &Path, name: &str, text: &str) -> Result<String, Said> {
    let valid = new_name(name).map_err(|why| match why {
        NameRefused::Yoris => Said::from(says::yoris_name()),
        NameRefused::NotAName => Said::from(says::bad_name()),
    })?;
    let dir = config.join(FOLDER);
    let picker = names(&dir, &mut Vec::new(), Listing::Picker);
    let real = names(&dir, &mut Vec::new(), Listing::Check);
    let canonical = match picker.iter().find(|folder| same(folder, valid.as_str())) {
        Some(folder) => {
            if !real.iter().any(|r| r == folder) {
                return Err(Said::AsSent(format!("`{folder}` is a linked layout folder and cannot be overwritten")));
            }
            folder.clone()
        }
        None if picker.len() >= MAX_LAYOUTS => {
            let too_many = config_says::too_many_files(Theirs::number(MAX_LAYOUTS));
            return Err(config_says::of_file(Theirs::path("layouts/"), too_many).into());
        }
        None => valid.as_str().to_owned(),
    };
    writing::save_text(config, &canonical, text)?;
    Ok(canonical)
}

/// The layouts of the config folder `config`: the files of those `last` had
/// are read again, and one that says what it did isn't gone through again.
/// What can't be listed goes to `problems`. Each layout reports its own notices.
pub(super) fn load(config: &Path, last: &Found, problems: &mut Vec<Said>) -> Found {
    let dir = config.join(FOLDER);
    let mut found = Found { names: names(&dir, problems, Listing::Picker), files: Vec::new() };
    for before in &last.files {
        let file = file(&dir, found.named(&before.name), before);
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

enum Listing {
    /// A person can link a layout folder kept elsewhere.
    Picker,
    /// Socket requests must skip links even when resolving a name.
    Check,
}

/// The names of the layouts in `dir`, in byte order.
fn names(dir: &Path, problems: &mut Vec<Said>, listing: Listing) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let folders = entries.filter_map(Result::ok).filter(|entry| match listing {
        Listing::Picker => entry.path().is_dir(),
        Listing::Check => entry.file_type().is_ok_and(|t| t.is_dir()),
    });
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
    let opened = name.ok_or_else(Wrong::gone).and_then(|name| folder(&dir.join(name))).and_then(|root| {
        let crate::model::layouts::Folder::Local { file, .. } = &root else { unreachable!("opened on disk") };
        text_in(file).map(|text| (root, text))
    });
    let name = name.unwrap_or(&before.name).to_owned();
    let (root, text) = match opened {
        Err(wrong) => return FileRead { name, folder: None, text: None, says: Err(wrong.into()) },
        Ok(pair) => pair,
    };
    if before.text.as_deref() == Some(text.as_str()) && before.folder.as_ref() == Some(&root) {
        return FileRead { name, ..before.clone() };
    }
    let says = read(&text).map(Arc::new);
    let folder = says.is_ok().then_some(root);
    FileRead { name, folder, says, text: Some(text.into()) }
}

pub(super) fn folder(path: &Path) -> Result<crate::model::layouts::Folder, Wrong> {
    let file = open_folder(path)?;
    let identity = super::layout_files::identity(&file).map_err(Wrong::cant_read)?;
    Ok(crate::model::layouts::Folder::Local { file: Arc::new(file), identity })
}

fn text_in(folder: &File) -> Result<String, Wrong> {
    let file = open_in(folder, crate::model::layouts::FILE)?;
    read_text(file)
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
