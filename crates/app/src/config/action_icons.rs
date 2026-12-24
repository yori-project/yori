//! The person's icons for quick actions on disk: `icons/actions/`, read with
//! the rest of the folder, and a picture copied into it, never over one
//! there.

use super::files::{NewFile, read_bytes};
use crate::model::icon::{Icon, MAX_BYTES, MAX_PNG_BYTES};
use crate::model::own_icons::hash;
use crate::model::quick_actions::icon_file::{ActionIcon, FOLDER, MAX_DECODED, MAX_FILES, is_icon_file, names_for};
use std::io::{ErrorKind, Write as _};
use std::path::Path;

/// The icons of the folder `config`, saying in `problems` which can't be
/// used. One that is in `last` with the same content isn't decoded again.
pub(super) fn load(config: &Path, last: &[ActionIcon], problems: &mut Vec<String>) -> Vec<ActionIcon> {
    let names = files(config);
    if names.len() > MAX_FILES {
        problems.push(format!("{FOLDER}/: only the first {MAX_FILES} icons are read"));
    }
    let mut icons = Vec::new();
    let mut decoded = 0;
    for file in names.into_iter().take(MAX_FILES) {
        let icon = match icon_at(config, &file, last) {
            Ok(icon) => icon,
            Err(why) => {
                problems.push(format!("{FOLDER}/{file}: {why}"));
                continue;
            }
        };
        decoded += icon.decoded_bytes();
        if decoded > MAX_DECODED {
            problems.push(format!("{FOLDER}/{file}: {}, so it and those after it aren't read", too_much()));
            break;
        }
        icons.push(ActionIcon { file, icon });
    }
    icons
}

/// The names of the folder's pictures, in order: more than are read where
/// there are more, but never all of a huge folder.
pub(super) fn files(config: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(config.join(FOLDER)) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| limit_of(n).is_some() && !n.starts_with('.'))
        .take(4 * MAX_FILES)
        .collect();
    names.sort();
    names
}

/// The icon in the folder's `file`.
fn icon_at(config: &Path, file: &str, last: &[ActionIcon]) -> Result<Icon, String> {
    if !is_icon_file(file) {
        return Err("an icon's name is at most 64 letters, digits, spaces, `-`, `_` and `.`".into());
    }
    let bytes = picture(&config.join(FOLDER).join(file))?;
    // Its content's hash is in the name, which the atlas keys it by, so a
    // changed file is drawn anew.
    let name = format!("own/actions/{file}@{:016x}", hash(&bytes));
    match last.iter().find(|i| i.icon.name() == name) {
        Some(same) => Ok(same.icon.clone()),
        None => Icon::parse(&name, &bytes),
    }
}

/// Copy the picture at `source` into the folder `config` keeps them in, which
/// has `there` already: the name it has there. One with the same content is
/// used as it is.
pub(super) fn add(config: &Path, source: &Path, there: &[ActionIcon]) -> Result<String, String> {
    let name = source.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let names = names_for(name).ok_or("an icon is an SVG or PNG file")?;
    let bytes = picture(source)?;
    let icon = Icon::parse(&name.to_ascii_lowercase(), &bytes)?;
    let files = files(config);
    let folder = config.join(FOLDER);
    if let Some(same) = files.iter().find(|f| is_icon_file(f) && picture(&folder.join(f)).is_ok_and(|b| b == bytes)) {
        return Ok(same.clone());
    }
    if files.len() >= MAX_FILES {
        return Err(format!("there are {MAX_FILES} icons already: take one out of {FOLDER}/ first"));
    }
    if there.iter().map(|i| i.icon.decoded_bytes()).sum::<usize>() + icon.decoded_bytes() > MAX_DECODED {
        return Err(format!("with this one, {}", too_much()));
    }
    put(&folder, names, &bytes).map_err(|e| format!("writing to {FOLDER}/: {e}"))
}

/// Write `bytes` in `folder` under the first of `names` nothing there has,
/// whole or not at all.
fn put(folder: &Path, names: impl Iterator<Item = String>, bytes: &[u8]) -> std::io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let temp = folder.join(format!(".adding.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = write_new(&temp, bytes).and_then(|()| {
        for name in names {
            match link_or_write(&temp, &folder.join(&name), bytes) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                done => return done.map(|()| name),
            }
        }
        Err(std::io::Error::new(ErrorKind::AlreadyExists, "every name for it is taken"))
    });
    let _ = std::fs::remove_file(&temp);
    if let Ok(folder) = std::fs::File::open(folder) {
        // The name itself, on disk too: not every system can.
        let _ = folder.sync_all();
    }
    written
}

/// Give the file `temp`, which holds `bytes`, the name `path`: an error of
/// [`ErrorKind::AlreadyExists`] where something has it. A rename would put it
/// over what is there.
fn link_or_write(temp: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    match std::fs::hard_link(temp, path) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => write_new(path, bytes),
        linked => linked,
    }
}

/// Write `bytes` to a file at `path` that isn't there yet, on disk before it
/// returns. One that can't be written whole is taken away.
fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = NewFile::Usual.options().open(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        let _ = std::fs::remove_file(path);
    }
    written
}

/// What the picture at `path` holds, read within its format's limit.
fn picture(path: &Path) -> Result<Vec<u8>, String> {
    let limit = path.file_name().and_then(|n| n.to_str()).and_then(limit_of);
    let limit = limit.ok_or("an icon is an SVG or PNG file")?;
    read_bytes(path, limit)?.ok_or_else(|| "it isn't there".into())
}

/// The most bytes a picture called `name` may have, if its name ends as one.
fn limit_of(name: &str) -> Option<u64> {
    let lower = name.to_ascii_lowercase();
    let limits = [(".svg", MAX_BYTES), (".png", MAX_PNG_BYTES)];
    limits.into_iter().find(|(end, _)| lower.ends_with(end)).map(|(_, limit)| limit as u64)
}

fn too_much() -> String {
    format!("the icons take more than {} MiB", MAX_DECODED >> 20)
}

#[cfg(test)]
mod tests;
