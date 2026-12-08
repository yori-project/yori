//! What the app asked the desktop for, as `state` says it: the bell's
//! sounds, the app's voice and agents' notifications.

use super::super::workspace::Workspace;
use super::{UiFacts, note};
use serde_json::{Value, json};

/// The bell's sounds: what the app asked the OS for.
pub(super) fn sounds_json(w: &Workspace, ui: &UiFacts) -> Value {
    json!({
        "played": w.sounds.played,
        "last": w.sounds.last,
        "muted_until_seen": w.sounds.muted().map(|t| t.as_str()).collect::<Vec<_>>(),
        "plays_with": ui.sound_player,
        // The system sounds the sound rows offer.
        "system": w.system_sounds(),
    })
}

/// The app's voice: whether it has one here, what it
/// reads now and from which pane, and how many reads it was asked
/// for since the app opened (a harness build speaks none).
pub(super) fn echo_json(w: &Workspace) -> Value {
    json!({
        "available": w.echo_available(),
        "speaking": w.echo.echoing().is_some(),
        "text": w.echo.echoing().map(|r| r.text.clone()),
        "pane": w.echo.echoing().and_then(|r| r.pane).map(|p| p.to_string()),
        // The voices the settings tab offers, by identifier.
        "voices": w.echo.voices().iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        "echoes": w.echo.echoes,
    })
}

/// Agents' notifications: what the app asked the OS
/// for (a harness build shows none and counts them here).
pub(super) fn notifications_json(w: &Workspace, ui: &UiFacts) -> Value {
    json!({
        "setting": w.notifications.setting.as_str(),
        "shown": w.notifications.shown,
        "withdrawn": w.notifications.withdrawn,
        "clicked": w.notifications.clicked,
        "last": w.notifications.last.as_ref().map(note),
        "showing": w.notifications.showing().map(note).collect::<Vec<_>>(),
        "shows_with": ui.notifier,
    })
}
