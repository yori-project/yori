//! `actions.toml` on disk: read with the rest of the folder, and changed one
//! thing at a time, never over a file that can't be read.

use super::MAX_FILE;
use super::files::{NewFile, text_of, write_atomic};
use crate::model::entry_id::new_id;
use crate::model::quick_actions::{Change, ChosenIcon, Does, FILE, QuickActions, apply, icon_file, parse};
use std::path::Path;

/// The quick actions of the folder `config`, saying what's wrong in
/// `problems`: a file that can't be read, or isn't quick actions, leaves
/// `last`.
pub(super) fn load(config: &Path, last: &QuickActions, problems: &mut Vec<String>) -> QuickActions {
    let text = match text_of(&config.join(FILE)) {
        Ok(text) => text,
        Err(why) => {
            problems.push(format!("{FILE}: {why}"));
            return last.clone();
        }
    };
    match parse(&text, &last.surfaces) {
        Ok(parsed) => {
            problems.extend(parsed.problems.into_iter().map(|p| crate::language::Languages::english(&p.of(FILE))));
            let read = QuickActions { actions: parsed.actions, surfaces: parsed.surfaces };
            problems.extend(missing_icons(config, &read));
            read
        }
        Err(problem) => {
            problems.push(crate::language::Languages::english(&problem.of(FILE)));
            last.clone()
        }
    }
}

/// What is said of each action whose icon isn't there. One that is there and
/// can't be drawn is said as the icons are read.
fn missing_icons(config: &Path, read: &QuickActions) -> Vec<String> {
    let folder = config.join(icon_file::FOLDER);
    let missing = read.actions.iter().filter_map(|action| match &action.definition.does {
        Does::Snippet { icon: ChosenIcon::File(name), .. } | Does::Group { icon: ChosenIcon::File(name), .. }
            if !folder.join(name).exists() =>
        {
            Some(format!(
                "{FILE}: `{}` has the icon `{name}`, which isn't in {}/",
                action.definition.label,
                icon_file::FOLDER
            ))
        }
        _ => None,
    });
    missing.collect()
}

/// Make `change` in the folder `config`'s file, as it is now.
pub(super) fn change(config: &Path, change: &Change) -> Result<(), String> {
    let path = config.join(FILE);
    let text = text_of(&path).map_err(|why| format!("{FILE}: {why}"))?;
    let new = apply(&text, change, &new_id()?)?;
    if new == text {
        return Ok(());
    }
    // The next read would refuse it, and every change after that.
    if new.len() as u64 > MAX_FILE {
        return Err(format!("{FILE} would be over {} KiB, the most that is read", MAX_FILE >> 10));
    }
    write_atomic(&path, new.as_bytes(), NewFile::OwnerOnly).map_err(|e| format!("writing {FILE}: {e}"))
}

#[cfg(test)]
mod tests;
