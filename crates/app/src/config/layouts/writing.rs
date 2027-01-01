//! Layout saves and reference installation. All names below the config
//! folder are addressed relative to opened directories.

mod assets;
#[cfg(test)]
mod tests;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use super::{FOLDER, read_text};
use crate::language::messages::{config as config_says, layouts as says};
use crate::language::{Said, Theirs};
use crate::model::layouts::{CopyResult, FILE, NewFile, Over, WriteError, Wrong, editor};
use std::fs::File;
use std::io::{self, Error, ErrorKind, Write};
use std::path::Path;

struct Folder(File);

struct Stage {
    folder: Folder,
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
    let root = Folder::layouts(config).map_err(cant)?;
    let mut pending = assets::Pending::default();
    let dir = pending.destination(&root, name).map_err(cant)?;
    if let Over::Inspect = file.over
        && let Some(snapshot) = destination_snapshot(&dir, &path)?
    {
        return Ok(CopyResult::Confirm(snapshot));
    }
    let saved = editor::prepare(file).map_err(|e| match e {
        WriteError::TooBig => wrong(Wrong::too_big()),
        WriteError::Verification => says::verification_failed().into(),
    })?;
    install(dir, file, &saved.layout, pending, path)?;
    let listed = super::names(&config.join(FOLDER), &mut Vec::new(), super::Listing::Picker);
    if listed.iter().any(|entry| entry == name) { Ok(CopyResult::Written(saved)) } else { Ok(CopyResult::Unlisted) }
}

fn install(
    dir: Folder,
    file: &NewFile,
    layout: &crate::model::layouts::Layout,
    mut pending: assets::Pending,
    path: Theirs,
) -> Result<(), Said> {
    let cant = |e: Error| Said::from(config_says::cant_write(path.clone(), Theirs::error(e)));
    let name = file.name.as_str();
    let temp = stage(&dir, layout.text.as_bytes()).map_err(cant)?;
    if file.edit.is_none() {
        pending.prepare(&dir, file.source.as_ref(), layout).map_err(cant)?;
    }
    match &file.over {
        Over::Inspect => {
            pending.create(temp, name).map_err(cant)?;
            pending.commit();
        }
        Over::Asked(expected) => {
            replace(temp, name, expected, pending)?;
        }
    }
    Ok(())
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

fn replace(temp: Stage, name: &str, expected: &str, mut pending: assets::Pending) -> Result<(), Said> {
    let changed = || Said::from(says::changed_since(Theirs::name(name)));
    let old = temp.folder.read(FILE).map_err(|_| changed())?;
    let at = |file: &str| Theirs::path(format!("{FOLDER}/{name}/{file}"));
    let cant = |e| config_says::cant_write(at(FILE), Theirs::error(e));
    #[cfg(unix)]
    preserve_permissions(&old, &temp.file).map_err(cant)?;
    let text = read_text(old.try_clone().map_err(|_| changed())?).map_err(|_| changed())?;
    if text != expected {
        return Err(changed());
    }
    pending.publish_assets().map_err(cant)?;
    let conflict = temp.replace(old, expected, pending).map_err(cant)?;
    if let Some(saved) = conflict {
        return Err(says::conflict(at(&saved)).into());
    }
    Ok(())
}

#[cfg(unix)]
fn preserve_permissions(old: &File, new: &File) -> io::Result<()> {
    new.set_permissions(old.metadata()?.permissions())?;
    new.sync_all()
}

fn stage(folder: &Folder, text: impl AsRef<[u8]>) -> io::Result<Stage> {
    let name = super::super::files::temporary_name()?;
    let folder = Folder(folder.0.try_clone()?);
    let file = folder.create(&name)?;
    let mut temp = Stage { folder, name, file, cleanup: true };
    temp.file.write_all(text.as_ref())?;
    temp.file.sync_all()?;
    Ok(temp)
}

/// Supply or refresh a regular reference file without ever following or
/// replacing a symlink or directory.
pub(super) fn supply(config: &Path, name: &str, text: &str) -> io::Result<()> {
    let dir = Folder::layouts(config)?;
    match stage(&dir, text)?.overwrite(name) {
        Err(e) if e.kind() == ErrorKind::InvalidInput => Ok(()),
        result => result,
    }
}

/// Atomically create or replace `<layouts>/<name>/layout.json` without
/// following symlinks. New folders become visible only once their JSON file
/// is staged and synced; existing folders overwrite atomically even if the
/// prior file was corrupt or unreadable.
pub(super) fn save_text(config: &Path, name: &str, text: &str) -> Result<(), Said> {
    let path = Theirs::path(format!("{FOLDER}/{name}/{FILE}"));
    let cant = |e: Error| Said::from(config_says::cant_write(path.clone(), Theirs::error(e)));
    let root = Folder::layouts(config).map_err(cant)?;
    let mut pending = assets::Pending::default();
    let dir = pending.destination(&root, name).map_err(cant)?;
    let temp = stage(&dir, text.as_bytes()).map_err(cant)?;
    if pending.is_new() {
        pending.create(temp, name).map_err(cant)?;
        pending.commit();
        return Ok(());
    }
    #[cfg(unix)]
    if let Ok(old) = dir.read(FILE)
        && old.metadata().is_ok_and(|m| m.is_file())
    {
        let _ = preserve_permissions(&old, &temp.file);
    }
    temp.overwrite(FILE).map_err(cant)
}
