//! Who is in a pane, as its bar and its driver's card draw them: one
//! avatar per person, in their colours, and the colour of who drives.

use crate::model::pane::Pane;
use crate::model::presence::{self, Avatar};
use crate::model::workspace::Workspace;

/// The avatars `pane`'s bar draws: everyone watching its terminal, one
/// avatar per person, you last; none when only you are there.
pub fn people(w: &Workspace, pane: &Pane) -> Vec<Avatar> {
    shown_people(watching(w, pane))
}

/// The first asker on `pane`'s driver's card, as the card draws them.
pub fn asker(w: &Workspace, pane: &Pane) -> Option<Avatar> {
    let first = pane.askers().first().map(|m| (*m).clone())?;
    let session = session_people(w, pane);
    presence::avatars(&[first], &[], &session, &pane.machine, w.machines.local_id()).into_iter().next()
}

/// Everyone watching `pane`'s terminal, one avatar per person, you last.
pub(super) fn watching(w: &Workspace, pane: &Pane) -> Vec<Avatar> {
    let session = session_people(w, pane);
    presence::avatars(&pane.presence.watchers, &pane.presence.looking, &session, &pane.machine, w.machines.local_id())
}

/// `people` as a bar draws them: none when only you are there.
pub(super) fn shown_people(people: Vec<Avatar>) -> Vec<Avatar> {
    if people.iter().any(|a| !a.you) { people } else { Vec::new() }
}

/// Everyone in `pane`'s session, as its machine's listing has them: whom
/// colours and initials are worked out among.
pub fn session_people(w: &Workspace, pane: &Pane) -> Vec<(yori_client::Fingerprint, String)> {
    let session = pane.session.as_ref().and_then(|id| w.sessions_of(&pane.machine).iter().find(|s| &s.id == id));
    session.map(|s| presence::session_people(s, &pane.machine)).unwrap_or_default()
}

/// The colour of who drives `pane`, when it isn't you: theirs as their
/// avatar among `people` has it (the driver watches it).
pub(super) fn driver_colour(
    pane: &Pane,
    people: &[Avatar],
    session: &[(yori_client::Fingerprint, String)],
) -> Option<usize> {
    let driver_key = pane
        .presence
        .driver
        .as_ref()
        .filter(|d| !d.is_you)
        .and_then(|d| d.fingerprint.or_else(|| yori_client::Fingerprint::parse(pane.machine.as_str())));
    driver_key.map(|k| match people.iter().find(|a| a.key == Some(k)) {
        Some(a) => a.colour,
        None => presence::colour_of(&k, session),
    })
}
