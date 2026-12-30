//! Every pane as `state` says it (`panes[]`): where it is, its terminal's
//! status, who drives and asks, its screen and what it last drew.

use super::super::layout::{PaneId, Rect, TabId};
use super::super::pane::{Pane, SeenPane, Status};
use super::super::workspace::Workspace;
use super::{UiFacts, bar_json};
use crate::language::Said;
use serde_json::{Value, json};
use std::collections::HashMap;

/// Where a pane is in the window: its tab, whether that tab is shown and
/// the pane focused, and its rectangles while it is laid out.
struct PanePlace {
    tab: Option<TabId>,
    id: PaneId,
    shown: bool,
    focused: bool,
    rect: Option<Rect>,
    terminal_rect: Option<Rect>,
}

/// Every pane of every tab, in strip order and each tab's tree order.
pub(super) fn panes_json(w: &Workspace, ui: &UiFacts) -> Vec<Value> {
    let active = w.layout.active().map(|t| t.id);
    let rects: HashMap<_, _> = w.pane_copies().into_iter().rev().map(|(id, rect, node)| (id, (rect, node))).collect();
    w.layout
        .tabs()
        .iter()
        .flat_map(|t| t.root.panes().into_iter().map(move |p| (Some(t.id), p)))
        .chain(w.placement().views().blocks.iter().map(|(pane, _)| (None, *pane)))
        .filter_map(|(tab, id)| {
            let p = &w.seen_pane(id)?;
            let place = PanePlace {
                tab,
                id,
                shown: tab.is_none() || tab == active || tab.is_some_and(|id| w.shown_in_another_group(id)),
                focused: w.keyboard_pane() == Some(id),
                rect: rects.get(&id).map(|(rect, _)| *rect),
                terminal_rect: rects
                    .get(&id)
                    .zip(w.win().geometry)
                    .map(|((rect, node), g)| g.at_node(w.win(), node).terminal_rect(*rect)),
            };
            Some(pane_json(w, ui, p, &place))
        })
        .collect()
}

/// One pane: where it is, its terminal's status, who drives, its screen,
/// its bar and find, its names and its typed guesses.
fn pane_json(w: &Workspace, ui: &UiFacts, p: &SeenPane, place: &PanePlace) -> Value {
    let mut pane =
        joined([place_json(p, place), status_json(w, p), control_json(w, p), screen_json(w, p, place.terminal_rect)]);
    pane["bar"] = bar_json(w, ui, p);
    // Its find: null while its field is closed.
    pane["find"] = p.find_state(&w.languages);
    // Its terminal's and session's names, as last listed (kept when
    // the session's row has gone).
    pane["name"] = json!(p.name);
    pane["session_name"] = json!(p.session.as_ref().and_then(|id| w.session_name(&p.machine, id)));
    // Typed text drawn before its echo, null when none, and how many
    // times every guess was dropped.
    pane["predicted"] = json!(p.predict.text());
    pane["rollbacks"] = json!(p.predict.rollbacks);
    pane
}

/// The keys of `parts`, each a `json!` object, in one object.
fn joined<const N: usize>(parts: [Value; N]) -> Value {
    let keys = parts.into_iter().flat_map(|part| match part {
        Value::Object(keys) => keys,
        // Every part is a `json!({…})` literal.
        other => unreachable!("a part of a pane that isn't an object: {other}"),
    });
    Value::Object(keys.collect())
}

/// Which pane, its terminal, and where it is.
fn place_json(p: &SeenPane, place: &PanePlace) -> Value {
    json!({
        "id": place.id.to_string(),
        "tab": place.tab.map(|tab|tab.to_string()),
        "terminal": p.terminal.as_ref().map(|t| t.as_str().to_string()),
        "session": p.session.as_ref().map(|s| s.as_str().to_string()),
        "machine": p.machine.as_str(),
        "focused": place.focused,
        "shown": place.shown,
        "rect": place.rect.map(rect_json),
        "cells": {"cols": p.cells.cols, "rows": p.cells.rows},
        "size": {"cols": p.terminal_size.cols, "rows": p.terminal_size.rows},
    })
}

/// A rectangle as `state` says one.
fn rect_json(r: Rect) -> Value {
    json!({"x": r.x, "y": r.y, "width": r.w, "height": r.h})
}

/// How its terminal is doing, and what runs there.
fn status_json(w: &Workspace, p: &Pane) -> Value {
    let say = |said: &Said| w.languages.show(said).text().to_string();
    json!({
        "state": p.status.as_str(),
        "attachments": p.counts.attachments,
        "note": p.note().as_ref().map(say),
        "refused": p.refusal().map(say),
        "exit_code": match p.status { Status::Exited(code) => code.map(Value::from), _ => None },
        "title": say(&p.shown_title()),
        // Whether its machine lists its terminal kept.
        "kept": p.terminal.as_ref().and_then(|t| w.listed(&p.machine, t)).map(|t| t.keep),
        // The catalog program running there, by its id.
        "program": match super::super::panebar::icon(w, p) {
            super::super::panebar::Icon::Mark { id, .. } => Some(id),
            super::super::panebar::Icon::Terminal => None,
        },
        "folder": p.folder.as_deref().map(|f| w.short_folder(&p.machine, f)),
    })
}

/// Who drives its terminal, who asks to, and what the pane says of it.
fn control_json(w: &Workspace, p: &Pane) -> Value {
    json!({
        "driving": p.is_driving(),
        "driver": p.presence.driver.as_ref().map(|d| d.name.clone()),
        // Asks to drive: whether this pane asks,
        // who asks (everyone watching sees), the driver's card, the
        // note shown for 3 s (whom ⌘J hands back to is the daemon's).
        "asking": p.is_asking(),
        "askers": p.presence.asking.iter().filter(|m| !m.is_you).map(|m| m.name.clone()).collect::<Vec<_>>(),
        "card": (!p.askers().is_empty()).then(|| json!({
            "asker": p.askers()[0].name,
            "fingerprint": p.askers()[0].fingerprint.map(|f| f.short()),
            "others": p.askers()[1..].iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
        })),
        "announced": p.announcement().map(|a| json!({"text": w.languages.show(&a.says.whole()).text(), "needs_you": a.needs_you})),
        // How many others watch its terminal: closing it while any
        // do leaves it running.
        "others": p.presence.others().count(),
    })
}

/// Its own screen: bells, its agent, selection, cursor and scroll, and
/// what it last drew.
fn screen_json(w: &Workspace, p: &SeenPane, terminal_rect: Option<Rect>) -> Value {
    let (cursor_col, cursor_row) = p.screen.cursor();
    let scroll = p.screen.scrollbar();
    json!({
        "cropped": p.is_cropped(),
        "marked_text": p.marked,
        "error": p.error.as_ref().map(|why| w.languages.show(&why.words()).text().to_string()),
        "bells": p.bells,
        "replies_dropped": p.replies_dropped,
        "bell_shown": p.bell_shown(),
        "bell_unseen": p.bell_unseen,
        // Its program's own status as the daemon last said it: the
        // state's word (`null`: no record) and its turns; `null` until
        // the daemon has said one.
        "agent": p.agent.as_ref().map(|a| json!({
            "state": a.state.map(|s| format!("{s:?}").to_lowercase()),
            "turn": a.turn,
        })),
        // The pane's own selection, as ⌘C would copy it.
        "selection": p.screen.selection_text().filter(|t| !t.is_empty()),
        "mouse_tracking": p.screen.mouse_tracking(),
        "alternate_screen": p.screen.alternate_screen(),
        "cursor": {"col": cursor_col, "row": cursor_row},
        "rows": p.screen.rows(),
        "terminal_rect": terminal_rect.map(rect_json),
        "scroll": {"offset": scroll.offset, "total": scroll.total, "len": scroll.len, "at_bottom": p.screen.viewport_at_bottom()},
        // What the pane last drew: its frame, cropped to the pane.
        "drawn": drawn_json(p),
    })
}

/// What the pane last drew: its frame, cropped to the pane.
fn drawn_json(p: &SeenPane) -> Value {
    let hex = |c: yori_vt::Rgb| format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b);
    let (left, top) = p.crop();
    let c = p.frame.cursor;
    json!({
        "rows": p.drawn_rows(),
        "size": {"cols": p.frame.size.0, "rows": p.frame.size.1},
        "crop": {"col": left, "row": top},
        "held": p.frame.held,
        "cursor": {
            "position": c.position.map(|(x, y)| json!({"col": x, "row": y})),
            "visible": c.visible,
            "blinking": c.blinking,
            "shape": format!("{:?}", c.shape).to_lowercase(),
        },
        "rows_changed": p.frame.changed_total,
        "colors": {
            "foreground": hex(p.frame.colors.foreground),
            "background": hex(p.frame.colors.background),
            "cursor": p.frame.colors.cursor.map(hex),
        },
    })
}
