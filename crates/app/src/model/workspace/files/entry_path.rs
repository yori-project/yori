//! The names and paths of a sidebar tree's entries, as the tree draws them:
//! from home (`""`, `code/ci`), or absolute (`/srv/ci`).

use crate::language::Said;
use crate::language::messages::files;

/// Validate a single file or folder name entered inline in the sidebar.
pub fn validate_entry_name(raw: &str) -> Result<&str, Said> {
    let name = raw.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        return Err(files::invalid_name().into());
    }
    Ok(name)
}

/// Byte offset of the stem end when renaming `name`: before the last `.` for
/// regular files with extensions (excluding dotfiles like `.env`), else full
/// length.
pub fn rename_stem_end(name: &str, is_folder: bool) -> usize {
    if is_folder {
        return name.len();
    }
    match name.rfind('.') {
        Some(dot) if dot > 0 => dot,
        _ => name.len(),
    }
}

/// Join `parent` (empty for `~`, relative, or absolute) and `name`.
pub fn join_tree_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else if parent.ends_with('/') {
        format!("{parent}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// The parent folder key of `path` in a sidebar tree.
pub fn parent_tree_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(idx) => trimmed[..idx].to_string(),
        None => String::new(),
    }
}
