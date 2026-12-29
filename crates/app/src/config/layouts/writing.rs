//! Layout saves and reference installation. All names below the config
//! folder are addressed relative to opened directories.

#[cfg(test)]
mod tests;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use super::{FOLDER, read_text};
use crate::language::messages::{config as config_says, layouts as says};
use crate::language::{Said, Theirs};
use crate::model::layouts::{CopyResult, FILE, NewFile, Over, WriteError, Wrong, with_changes};
use std::fs::File;
use std::io::{self, Error, ErrorKind, Write};
use std::path::Path;

struct Folder(File);

struct Stage<'a> {
    folder: &'a Folder,
    name: String,
    file: File,
    cleanup: bool,
}

/// Inspect on the config thread, then create exclusively or replace only
/// after the person has agreed to the bytes found here.
pub(in crate::config) fn write(config: &Path, file: &NewFile) -> Result<CopyResult, Said> {
    let name = file.name.as_str();
    let path = Theirs::path(format!("{FOLDER}/{name}/{FILE}"));
    let cant = |e: Error| Said::from(config_says::cant_write(path.clone(), Theirs::error(e)));
    let wrong = |e: Wrong| Said::from(config_says::of_file(path.clone(), e.says));
    let dir = Folder::layouts(config).and_then(|root| root.child(name)).map_err(cant)?;
    if let Over::Inspect = file.over
        && let Some(snapshot) = destination_snapshot(&dir, &path)?
    {
        return Ok(CopyResult::Confirm(snapshot));
    }
    let saved = with_changes(&file.text, &file.changes).map_err(|e| match e {
        WriteError::TooBig => wrong(Wrong::too_big()),
        WriteError::Verification => says::verification_failed().into(),
    })?;
    install_layout(&dir, file, &saved.layout.text, path)?;
    let listed = super::names(&config.join(FOLDER), &mut Vec::new());
    if listed.iter().any(|entry| entry == name) { Ok(CopyResult::Written(saved)) } else { Ok(CopyResult::Unlisted) }
}

fn copy_scene(dir: &Folder) -> io::Result<()> {
    use crate::model::layouts::scene;
    for &(path, bytes) in scene::ASSETS {
        let (folder, name) = path.split_once('/').expect("one subfolder per Scene asset");
        let child = dir.child(folder)?;
        install_asset(&child, name, bytes)?;
    }
    Ok(())
}

fn install_asset(dir: &Folder, name: &str, bytes: &[u8]) -> io::Result<()> {
    use std::io::Read;
    let conflict = match stage(dir, bytes)?.install(name) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => e,
        result => return result,
    };
    let old = dir.read(name)?;
    if !old.metadata()?.is_file() {
        return Err(conflict);
    }
    let mut existing = Vec::new();
    old.take(bytes.len() as u64 + 1).read_to_end(&mut existing)?;
    if existing == bytes { Ok(()) } else { Err(conflict) }
}

fn destination_snapshot(dir: &Folder, path: &Theirs) -> Result<Option<std::sync::Arc<str>>, Said> {
    let old = match dir.read(FILE) {
        Ok(old) => old,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(config_says::cant_write(path.clone(), Theirs::error(e)).into()),
    };
    let text = read_text(old).map_err(|e| config_says::of_file(path.clone(), e.says))?;
    Ok(Some(text.into()))
}

fn install_layout(dir: &Folder, file: &NewFile, text: &str, path: Theirs) -> Result<(), Said> {
    let cant = |e: Error| Said::from(config_says::cant_write(path.clone(), Theirs::error(e)));
    if file.scene {
        copy_scene(dir).map_err(cant)?;
    }
    let temp = stage(dir, text).map_err(cant)?;
    match &file.over {
        Over::Inspect => temp.install(FILE).map_err(cant),
        Over::Asked(expected) => replace(temp, file.name.as_str(), expected),
    }
}

fn replace(temp: Stage, name: &str, expected: &str) -> Result<(), Said> {
    let changed = || Said::from(says::changed_since(Theirs::name(name)));
    let old = temp.folder.read(FILE).map_err(|_| changed())?;
    let at = |file: &str| Theirs::path(format!("{FOLDER}/{name}/{file}"));
    let cant = |e| config_says::cant_write(at(FILE), Theirs::error(e));
    #[cfg(unix)]
    {
        let permissions = old.metadata().map_err(cant)?.permissions();
        temp.file.set_permissions(permissions).map_err(cant)?;
        temp.file.sync_all().map_err(cant)?;
    }
    let text = read_text(old.try_clone().map_err(|_| changed())?).map_err(|_| changed())?;
    if text != expected {
        return Err(changed());
    }
    let conflict = temp.replace(old, expected).map_err(cant)?;
    if let Some(saved) = conflict {
        return Err(says::conflict(at(&saved)).into());
    }
    Ok(())
}

fn stage<'a>(folder: &'a Folder, text: impl AsRef<[u8]>) -> io::Result<Stage<'a>> {
    let name = super::super::files::temporary_name()?;
    let file = folder.create(&name)?;
    let mut temp = Stage { folder, name, file, cleanup: true };
    temp.file.write_all(text.as_ref())?;
    temp.file.sync_all()?;
    Ok(temp)
}

/// Supply a complete reference without replacing any existing entry.
pub(super) fn supply(config: &Path, name: &str, text: &str) -> io::Result<()> {
    let dir = Folder::layouts(config)?;
    match stage(&dir, text)?.install(name) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        result => result,
    }
}
