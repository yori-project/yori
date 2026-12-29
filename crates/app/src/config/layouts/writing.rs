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
    let folder = config.join(FOLDER).join(&file.name);
    let path = folder.join(FILE);
    let name = Theirs::path(format!("{FOLDER}/{}/{FILE}", file.name));
    let cant = |e: Error| Said::from(config_says::cant_write(name.clone(), Theirs::error(e)));
    match &file.over {
        Over::Nothing => match write_new(&path, file.text.as_bytes()) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(says::exists(Theirs::name(&file.name)).into()),
            written => written.map_err(cant),
        },
        Over::Asked(read) => {
            replaceable(&path).map_err(|wrong| config_says::of_file(name.clone(), wrong.says))?;
            if read.as_ref().is_some_and(|read| text(&folder).ok().as_deref() != Some(&**read)) {
                return Err(says::changed_since(Theirs::name(&file.name)).into());
            }
            let temp = write_beside(&path, file.text.as_bytes(), Access::Usual).map_err(cant)?;
            put_in_place(&temp, &path).map_err(cant)
        }
    }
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
        Ok(there) if there.is_symlink() => Err(Wrong::link()),
        Ok(there) if !there.is_file() => Err(Wrong::not_a_file()),
        Err(e) if e.kind() != ErrorKind::NotFound => Err(Wrong::cant_read(e)),
        Ok(_) | Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests;
