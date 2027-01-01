//! Plain file names that mean the same thing on every supported system.
use crate::model::layouts::is_unseen;

pub(crate) fn valid(path: &str) -> bool {
    let parts = path.split('/');
    parts.clone().count() <= 4 && parts.into_iter().all(plain)
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['.', '~'])
        && !name.ends_with(['.', ' '])
        && name.chars().count() <= 64
        && !name.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
        && !name.chars().any(is_unseen)
        && !device(name)
}

fn device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return true;
    }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    matches!(port, Some("0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}
