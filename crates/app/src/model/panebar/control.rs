//! What a pane's bar says of who drives it (D26), and what may be done
//! about it (what ⌘J does).

use super::super::pane::{DriveAction, Pane, Remark, Status, called};
use super::super::workspace::Workspace;
use crate::language::messages::{panes, words};

/// That keys just typed into `pane` went nowhere, while it says so.
pub(super) fn lost_keys(pane: &Pane) -> Option<Remark> {
    let note = pane.announcement().filter(|note| note.needs_you)?;
    matches!(pane.status, Status::Live).then(|| note.says.clone())
}

/// Who drives `pane`, with `shared`: anyone else watches it. Nothing while
/// you drive it alone, or it doesn't run.
pub(super) fn who_drives(w: &Workspace, pane: &Pane, shared: bool) -> Option<Remark> {
    if !matches!(pane.status, Status::Live) {
        return None;
    }
    let viewer = w.watches_only(pane);
    match &pane.presence.driver {
        Some(d) if d.is_you && shared => Some(Remark::offering(panes::you_drive(), DriveAction::HandBack)),
        Some(d) if d.is_you => None,
        Some(d) => Some(someone_drives(w, pane, &d.name, viewer)),
        None if viewer => Some(Remark::plain(panes::nobody_drives())),
        None => Some(Remark::plain(words::joined(panes::nobody_drives(), panes::type_to_drive()))),
    }
}

/// That someone else, `name`, drives `pane`, and what this person may do
/// about it.
fn someone_drives(w: &Workspace, pane: &Pane, name: &str, viewer: bool) -> Remark {
    let name = called(Some(name));
    if pane.is_asking() {
        return Remark::offering(panes::asked(name), DriveAction::Cancel);
    }
    let drives = panes::drives(name);
    if viewer {
        return Remark::plain(drives);
    }
    if w.role_in_pane(pane) == Some(yori_client::Role::Editor) {
        return Remark::offering(drives, DriveAction::Ask);
    }
    Remark::offering(drives, DriveAction::Take)
}
