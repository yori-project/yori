//! Pure helpers for single-folder ("Browse") navigation and per-machine
//! default folders: normalizing configured paths, computing parent folders up
//! to `/`, and building clickable breadcrumb segments.

use crate::language::Said;
use crate::language::messages::files;
use crate::model::machines::MachineId;
use std::path::{Component, Path};
use yori_client::PinId;

/// Maximum length of a configured default folder path, in bytes.
pub const MAX_DEFAULT_FOLDER: usize = 4096;

/// One clickable segment in the Browse-mode navigation bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breadcrumb {
    /// Display label (`"~"`, `"/"`, or a single folder name).
    pub label: String,
    /// Path in tree notation (`""` for `~`, relative under `~`, or absolute).
    pub path: String,
}

/// Interactive controls inside the sidebar's folder breadcrumb bar (and
/// missing-folder recovery row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderNavHit {
    /// Jump directly to a breadcrumb path segment.
    Segment {
        /// The machine.
        machine: MachineId,
        /// The open pin, if navigating inside a pin.
        pin: Option<PinId>,
        /// Target path in tree notation.
        path: String,
    },
    /// Recovery action when a configured default folder is missing: go to `~`.
    GoHome {
        /// The machine.
        machine: MachineId,
        /// The open pin, if navigating inside a pin.
        pin: Option<PinId>,
    },
}

impl FolderNavHit {
    /// The machine this hit belongs to.
    pub fn machine(&self) -> &MachineId {
        match self {
            FolderNavHit::Segment { machine, .. } | FolderNavHit::GoHome { machine, .. } => machine,
        }
    }

    /// The open pin this hit belongs to, if any.
    pub fn pin(&self) -> Option<PinId> {
        match self {
            FolderNavHit::Segment { pin, .. } | FolderNavHit::GoHome { pin, .. } => *pin,
        }
    }
}

/// Normalize a user-entered default folder path for a machine.
///
/// Empty string, `"~"`, or `"."` normalizes to `""` (the machine's OS home).
/// Leading `"~/"` is stripped so relative paths use tree notation. Trailing
/// slashes are removed except for `"/"`. Control characters and paths over
/// [`MAX_DEFAULT_FOLDER`] bytes are rejected.
pub fn normalize_default_folder(raw: &str) -> Result<String, Said> {
    let trimmed = raw.trim();
    if trimmed.len() > MAX_DEFAULT_FOLDER || trimmed.chars().any(char::is_control) {
        return Err(files::invalid_folder_path().into());
    }
    if matches!(trimmed, "" | "~" | ".") {
        return Ok(String::new());
    }
    Ok(clean_folder_path(trimmed))
}

fn clean_folder_path(trimmed: &str) -> String {
    if let Some(rest) = trimmed.strip_prefix("~/") {
        let rest = rest.trim_matches('/');
        return if matches!(rest, "" | ".") { String::new() } else { rest.to_string() };
    }
    if trimmed.starts_with('/') {
        let stripped = trimmed.trim_end_matches('/');
        return if stripped.is_empty() { "/".to_string() } else { stripped.to_string() };
    }
    trimmed.trim_end_matches('/').to_string()
}

/// Rewrite `path` as relative to `home` when it equals or sits under `home`,
/// otherwise as an absolute path string.
pub fn relative_if_in_home(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home
        && let Ok(rest) = path.strip_prefix(home)
    {
        return path_str(rest);
    }
    path_str(path)
}

/// Build the clickable breadcrumb trail for `path` (in tree notation).
pub fn breadcrumbs(path: &str, home: Option<&Path>) -> Vec<Breadcrumb> {
    let canonical = match home {
        Some(h) if Path::new(path).is_absolute() => relative_if_in_home(Path::new(path), Some(h)),
        _ => path.to_string(),
    };
    if canonical.is_empty() {
        return vec![Breadcrumb { label: "~".into(), path: String::new() }];
    }
    if Path::new(&canonical).is_relative() {
        return relative_breadcrumbs(&canonical);
    }
    absolute_breadcrumbs(&canonical)
}

fn relative_breadcrumbs(rel: &str) -> Vec<Breadcrumb> {
    let mut out = vec![Breadcrumb { label: "~".into(), path: String::new() }];
    let mut acc = String::new();
    for comp in Path::new(rel).components() {
        if let Component::Normal(seg) = comp {
            let name = seg.to_string_lossy().into_owned();
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(&name);
            out.push(Breadcrumb { label: name, path: acc.clone() });
        }
    }
    out
}

fn absolute_breadcrumbs(abs: &str) -> Vec<Breadcrumb> {
    let mut out = vec![Breadcrumb { label: "/".into(), path: "/".into() }];
    let mut acc = String::new();
    for comp in Path::new(abs).components() {
        if let Component::Normal(seg) = comp {
            let name = seg.to_string_lossy().into_owned();
            acc.push('/');
            acc.push_str(&name);
            out.push(Breadcrumb { label: name, path: acc.clone() });
        }
    }
    out
}

/// Display `path` with a leading `~/` when it is relative, `"~"` when empty,
/// or as-is when absolute.
pub fn display_folder(path: &str) -> String {
    if path.is_empty() {
        "~".to_string()
    } else if Path::new(path).is_absolute() {
        path.to_string()
    } else {
        format!("~/{path}")
    }
}

fn path_str(path: &Path) -> String {
    let s = path.display().to_string();
    if s == "." { String::new() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_default_folder_handles_home_relative_absolute_and_invalid() {
        assert_eq!(normalize_default_folder("").unwrap(), "");
        assert_eq!(normalize_default_folder("  ~  ").unwrap(), "");
        assert_eq!(normalize_default_folder(".").unwrap(), "");
        assert_eq!(normalize_default_folder("~/").unwrap(), "");
        assert_eq!(normalize_default_folder("~/projects/yori/").unwrap(), "projects/yori");
        assert_eq!(normalize_default_folder("code/app/").unwrap(), "code/app");
        assert_eq!(normalize_default_folder("/").unwrap(), "/");
        assert_eq!(normalize_default_folder("/srv/data/").unwrap(), "/srv/data");
        assert!(normalize_default_folder("bad\npath").is_err());
        assert!(normalize_default_folder("bad\0path").is_err());
        assert!(normalize_default_folder(&"a".repeat(MAX_DEFAULT_FOLDER + 1)).is_err());
    }

    #[test]
    fn breadcrumbs_format_home_relative_and_outside_home_paths() {
        let home = Some(Path::new("/Users/alice"));
        assert_eq!(breadcrumbs("", home), vec![Breadcrumb { label: "~".into(), path: String::new() }]);
        assert_eq!(
            breadcrumbs("projects/yori", home),
            vec![
                Breadcrumb { label: "~".into(), path: String::new() },
                Breadcrumb { label: "projects".into(), path: "projects".into() },
                Breadcrumb { label: "yori".into(), path: "projects/yori".into() },
            ]
        );
        assert_eq!(
            breadcrumbs("/Users/alice/projects", home),
            vec![
                Breadcrumb { label: "~".into(), path: String::new() },
                Breadcrumb { label: "projects".into(), path: "projects".into() },
            ]
        );
        assert_eq!(
            breadcrumbs("/srv/logs", home),
            vec![
                Breadcrumb { label: "/".into(), path: "/".into() },
                Breadcrumb { label: "srv".into(), path: "/srv".into() },
                Breadcrumb { label: "logs".into(), path: "/srv/logs".into() },
            ]
        );
        assert_eq!(breadcrumbs("/", home), vec![Breadcrumb { label: "/".into(), path: "/".into() }]);
    }
}
