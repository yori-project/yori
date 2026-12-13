//! What a pane's bar says of who drives it (D26): the words, the word
//! that is a link (what ⌘J does), and whether they are said in the
//! needs-you colour.

use super::super::pane::{Announced, Pane, Status};
use super::super::workspace::Workspace;

/// What `pane`'s bar says of who drives (D26), with
/// `shared`: anyone else watches it. The words, and the link's word.
pub(super) fn control(
    w: &Workspace,
    pane: &Pane,
    shared: bool,
) -> (Option<String>, Option<String>, bool, Option<String>) {
    let live = matches!(pane.status, Status::Live);
    let viewer = w.watches_only(pane);
    if let Some(a) = pane.announcement().filter(|a| a.needs_you && live) {
        return announced(a, viewer);
    }
    if !live {
        return (None, None, false, None);
    }
    who_drives(w, pane, shared, viewer)
}

/// What the bar says of who drives `pane`, live: nothing while you drive
/// it alone.
fn who_drives(
    w: &Workspace,
    pane: &Pane,
    shared: bool,
    viewer: bool,
) -> (Option<String>, Option<String>, bool, Option<String>) {
    match &pane.presence.driver {
        Some(d) if d.is_you && shared => linked("you drive".into(), "hand back"),
        Some(d) if d.is_you => (None, None, false, None),
        Some(d) => someone_drives(w, pane, &d.name, viewer),
        None if viewer => (Some("nobody drives".into()), None, false, None),
        None => (Some("nobody drives · type to drive".into()), None, false, None),
    }
}

/// What the bar says while keys typed went nowhere: `a`, in the needs-you
/// colour.
fn announced(a: &Announced, viewer: bool) -> (Option<String>, Option<String>, bool, Option<String>) {
    // Its last word ("ask", "take") is still the link: the way out.
    let link = ["ask", "take"].into_iter().find(|l| !viewer && a.text.ends_with(&format!(" {l}")));
    (Some(a.text.clone()), link.map(str::to_string), true, a.short.clone())
}

/// What the bar says while someone else, `name`, drives `pane`: what this
/// person may do about it is its link.
fn someone_drives(
    w: &Workspace,
    pane: &Pane,
    name: &str,
    viewer: bool,
) -> (Option<String>, Option<String>, bool, Option<String>) {
    let name = someone(name);
    if pane.is_asking() {
        return linked(format!("asked {name}"), "cancel");
    }
    if viewer {
        return (Some(format!("{name} drives")), None, false, None);
    }
    if w.role_in_pane(pane) == Some(yori_client::Role::Editor) {
        return linked(format!("{name} drives"), "ask");
    }
    linked(format!("{name} drives"), "take")
}

/// A person's name, or "someone" for one not known.
fn someone(name: &str) -> String {
    if name.is_empty() { "someone".to_string() } else { name.to_string() }
}

/// `words`, then " · " and `link`, the link's word.
fn linked(words: String, link: &str) -> (Option<String>, Option<String>, bool, Option<String>) {
    (Some(format!("{words} · {link}")), Some(link.to_string()), false, None)
}
