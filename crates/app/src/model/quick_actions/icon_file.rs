//! The person's own icons for quick actions: which file names one may have,
//! and how many there may be. Reading and adding the files is the config
//! thread's.

use crate::model::icon::Icon;

/// Their folder in the config folder.
pub const FOLDER: &str = "icons/actions";
/// The most files read.
pub const MAX_FILES: usize = 64;
/// The most memory they take once decoded, all together, in bytes.
pub const MAX_DECODED: usize = 64 << 20;
/// The longest file name, in characters.
const MAX_NAME: usize = 64;

/// An icon read from [`FOLDER`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionIcon {
    /// Its file's name: what an action's `icon` says.
    pub file: String,
    /// The icon, under a name that changes with the file's content.
    pub icon: Icon,
}

/// Whether `name` can be an icon's file: it stays in the folder, isn't
/// hidden, and ends as one.
pub fn is_icon_file(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
    (1..=MAX_NAME).contains(&name.len())
        && !name.starts_with('.')
        && name.chars().all(plain)
        && split(name).is_some_and(|(stem, _)| !stem.is_empty())
}

/// The names to try, in order, for a file a person adds that is called
/// `name`: that name made to follow the rule, then with `-2`, `-3` and so on.
/// None when it doesn't end as an icon does.
pub fn names_for(name: &str) -> Option<impl Iterator<Item = String> + use<>> {
    let lower = name.to_ascii_lowercase();
    let (_, extension) = split(&lower)?;
    let stem = &name[..name.len() - extension.len()];
    let kept: String =
        stem.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')).collect();
    let kept = kept.trim_matches(|c: char| c == '.' || c == ' ');
    let stem = if kept.is_empty() { "icon".to_string() } else { kept.to_string() };
    Some((1..=MAX_FILES + 1).map(move |n| {
        let end = if n == 1 { extension.to_string() } else { format!("-{n}{extension}") };
        let stem: String = stem.chars().take(MAX_NAME - end.len()).collect();
        format!("{stem}{end}")
    }))
}

/// `name` before its extension, and the extension in lower case, if it is an
/// icon's.
fn split(name: &str) -> Option<(&str, &'static str)> {
    let lower = name.to_ascii_lowercase();
    [".svg", ".png"].into_iter().find_map(|end| lower.ends_with(end).then(|| (&name[..name.len() - end.len()], end)))
}
