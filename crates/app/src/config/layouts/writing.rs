//! A layout's file written: whole or not at all, never through a link, and
//! never over one the person wasn't asked about.

use super::super::files::{NewFile as Access, put_in_place, sync_folder_of, write_beside};
use super::{FOLDER, text};
use crate::language::messages::{config as config_says, layouts as says};
use crate::language::{Said, Theirs};
use crate::model::layouts::{FILE, NewFile, Over, Wrong};
use std::io::{Error, ErrorKind};
use std::path::Path;

/// Write `file` in the config folder `config`.
pub(in crate::config) fn write(config: &Path, file: &NewFile) -> Result<(), Said> {
    let layouts = config.join(FOLDER);
    let folder = layouts.join(&file.name);
    let path = folder.join(FILE);
    let name = Theirs::path(format!("{FOLDER}/{}/{FILE}", file.name));
    let cant = |e: Error| Said::from(config_says::cant_write(name.clone(), Theirs::error(e)));
    real_folder(&layouts).map_err(cant)?;
    real_folder(&folder).map_err(cant)?;
    replaceable(&path).map_err(|wrong| config_says::of_file(name.clone(), wrong.says))?;
    match &file.over {
        Over::Nothing => match write_new(&path, file.text.as_bytes()) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(says::exists(Theirs::name(&file.name)).into()),
            written => written.map_err(cant),
        },
        Over::Asked(read) => {
            if read.as_ref().is_some_and(|read| text(&folder).ok().as_deref() != Some(&**read)) {
                return Err(says::changed_since(Theirs::name(&file.name)).into());
            }
            let temp = write_beside(&path, file.text.as_bytes(), Access::Usual).map_err(cant)?;
            put_in_place(&temp, &path).map_err(cant)
        }
    }
}

/// Supply a reference just once, independently of which layouts are in use.
pub(super) fn supply(folder: &Path, name: &str, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    real_folder(folder)?;
    let path = folder.join(name);
    let mut file = match std::fs::File::create_new(&path) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(()),
        opened => opened?,
    };
    if let Err(e) = file.write_all(text.as_bytes()).and_then(|()| file.sync_all()) {
        drop(file);
        std::fs::remove_file(path)?;
        return Err(e);
    }
    Ok(())
}

/// Reading a linked folder is allowed, but writing would change a file
/// outside the person's layouts.
fn real_folder(path: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(there) if there.is_dir() && !linked(&there) => Ok(()),
        Ok(_) => Err(ErrorKind::NotADirectory.into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(unix)]
fn linked(there: &std::fs::Metadata) -> bool {
    there.is_symlink()
}

#[cfg(windows)]
fn linked(there: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    there.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// Write `bytes` where nothing is called `path`.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = write_beside(path, bytes, Access::Usual)?;
    // A hard link fails where the name is taken; a rename would replace it.
    let linked = std::fs::hard_link(&temp, path);
    let is_free = || std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == ErrorKind::NotFound);
    if linked.as_ref().is_err_and(|e| e.kind() != ErrorKind::AlreadyExists) && is_free() {
        // Not every file system has hard links.
        return put_in_place(&temp, path);
    }
    std::fs::remove_file(&temp)?;
    sync_folder_of(path);
    linked
}

/// That what is called `path`, if anything is, is a file of its own.
fn replaceable(path: &Path) -> Result<(), Wrong> {
    match std::fs::symlink_metadata(path) {
        Ok(there) if linked(&there) => Err(Wrong::link()),
        Ok(there) if !there.is_file() => Err(Wrong::not_a_file()),
        Err(e) if e.kind() != ErrorKind::NotFound => Err(Wrong::cant_read(e)),
        Ok(_) | Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests;
