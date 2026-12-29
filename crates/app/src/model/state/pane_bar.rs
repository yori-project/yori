//! What a pane's bar says, as `state` says it.

use super::super::pane::SeenPane;
use super::super::panebar::ports::{self, PortChip};
use super::super::workspace::Workspace;
use super::{UiFacts, avatar_json};
use crate::language::Said;
use serde_json::{Value, json};

/// What `pane`'s bar says (`panes[].bar`): `dropped`, what
/// a narrow pane left out, is the window's, which measures it, and is
/// empty here.
pub(super) fn bar_json(w: &Workspace, ui: &UiFacts, pane: &SeenPane) -> Value {
    let bar = super::super::panebar::bar(w, pane);
    let say = |said: &Said| w.languages.show(said).text().to_string();
    json!({
        "icon": match &bar.icon {
            super::super::panebar::Icon::Terminal => json!({"kind": "terminal"}),
            super::super::panebar::Icon::Mark { id, name, mark } => json!({
                "kind": "mark",
                "program": id,
                "name": name,
                "letters": mark.letters,
                "svg": mark.icon.as_ref().map(|s| s.name()),
            }),
        },
        "title": say(&bar.title),
        "note": bar.note.as_ref().map(say),
        "folder": bar.folder,
        "branch": bar.branch,
        "diff": bar.diff.map(|(added, removed)| json!({"added": added, "removed": removed, "text": bar.diff_text()})),
        "ahead": bar.ahead_behind.map(|(a, _)| a),
        "behind": bar.ahead_behind.map(|(_, b)| b),
        "stale": bar.stale,
        // Its port chips, drawn or in "+N"'s menu, and "+N" itself.
        "ports": port_chips_json(&bar.ports),
        "more_ports": ports::more_text(&bar.ports),
        "driver": bar.driver.as_ref().map(|driver| say(&driver.whole())),
        // The link in it, and whether it says keys went nowhere.
        "link": bar.driver.as_ref().and_then(|driver| driver.offer.as_ref()).map(|offer| offer.action.as_str()),
        "needs_you": bar.needs_you,
        // Everyone watching it, you last, the first three drawn, then "+N".
        "members": bar.people.iter().enumerate().map(|(i, a)| {
            let mut m = avatar_json(w, a, ui);
            m["drawn"] = json!(i < super::super::panebar::MEMBERS_DRAWN);
            m
        }).collect::<Vec<_>>(),
        "more": bar.more(),
        "driver_colour": bar.driver_colour.map(|i| ui.members[i.min(super::super::presence::COLOURS - 1)].dulled.to_hex()),
        "ring": match bar.ring {
            Some(super::super::panebar::Ring::Driver(i)) => json!({
                "colour": ui.members[i.min(super::super::presence::COLOURS - 1)].colour.to_hex(), "alpha": 0.33, "driver": true,
            }),
            Some(super::super::panebar::Ring::You) => json!({"colour": ui.accent.to_hex(), "alpha": 0.4, "driver": false}),
            None => Value::Null,
        },
        "zoomed": bar.zoomed,
        "zoomable": bar.zoomable,
        // In the zoom button's place in a solo session's split, and whether its
        // bar lifts it.
        "to_tab": bar.to_tab,
        "movable": match &bar.movable {
            Ok(()) => json!(true),
            Err(why) => json!(w.languages.show(why).text()),
        },
        // Whether its bar, dragged onto a strip, takes its terminal to a
        // private session: a session's Owner's only.
        "private": bar.private,
        "invite": bar.invite,
        "mic": bar.mic.as_ref().map(|m| json!({"state": m.as_str(), "hot": m.is_hot()})),
        "dropped": Vec::<String>::new(),
    })
}

/// Each port chip: its port, where its forward listens here when that
/// differs, its words, and whether it is in "+N"'s menu.
fn port_chips_json(chips: &[PortChip]) -> Vec<Value> {
    let drawn = ports::drawn(chips).len();
    let chip =
        |(i, c): (usize, &PortChip)| json!({"port": c.port, "local": c.local, "text": c.text(), "in_menu": i >= drawn});
    chips.iter().enumerate().map(chip).collect()
}
