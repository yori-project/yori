//! The person's themes on disk: `themes/`, read with the rest of the folder.

use super::files::read;
use super::{MAX_THEME_NAME, MAX_THEMES, UserTheme};
use crate::model::{theme::Theme, theme_choice::ThemeChoice};
use std::path::Path;

/// The theme files of `dir`, by name, at most [`MAX_THEMES`].
pub(super) fn load(dir: &Path, problems: &mut Vec<String>) -> Vec<UserTheme> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| n.ends_with(".toml") && !n.starts_with('.'))
        .take(4 * MAX_THEMES)
        .collect();
    names.sort();
    if names.len() > MAX_THEMES {
        problems.push(format!("themes/: only the first {MAX_THEMES} themes are read"));
        names.truncate(MAX_THEMES);
    }
    let mut out = Vec::new();
    for name in names {
        let id = name.trim_end_matches(".toml").to_string();
        if matches!(id.as_str(), "dark" | "light" | "system")
            || ThemeChoice::parse(&id) != Some(ThemeChoice::Named(id.clone()))
        {
            problems.push(format!("themes/{name}: `{id}` is one of Yori's own names; rename the file"));
            continue;
        }
        match read(&dir.join(&name)) {
            Ok(Some(text)) => {
                let (mut theme, p) = Theme::from_file(&text);
                if theme.name.trim().is_empty() || theme.name == Theme::dark().name {
                    theme.name = id.clone();
                }
                // A name is a line of the form and of Jump anywhere: short, one line.
                theme.name = theme.name.chars().filter(|c| !c.is_control()).take(MAX_THEME_NAME).collect();
                out.push(UserTheme { id, theme, problems: p });
            }
            Ok(None) => {}
            Err(why) => problems.push(format!("themes/{name}: {why}")),
        }
    }
    out
}
