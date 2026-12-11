//! Where the tabs, sidebar rows and what is dragged are, from what was last
//! drawn, for `state`: so a test finds what to click. Its own module as the
//! geometry the socket reports.

use super::drag::Drag;
use super::scene::Target;
use super::{App, dragout, files, form, scene, sidebar, update_pill};
use serde_json::{Value, json};

impl App {
    /// The pin being dragged, once it has moved, and the pin or group it
    /// would join if let go now, where the pointer is over the rows as
    /// drawn now (`sidebar.pin_drag`): a test lets go only over what it
    /// meant, as a person watches the outline, even when a row listed
    /// meanwhile moved the rest under the pointer.
    pub(super) fn pin_drag(&self) -> Value {
        let Some(Drag::Pin(machine, pin, _, true)) = &self.ui().drag else { return Value::Null };
        let (x, y) = self.ui().pointer;
        let over = files::drop_target(&self.ui().scene, machine, x, y)
            .and_then(|t| files::joins(&t))
            .filter(|o| *o != yori_client::PinItem::Pin(*pin))
            .map(|o| match o {
                yori_client::PinItem::Pin(p) => p.to_string(),
                yori_client::PinItem::Group(g) => g.to_string(),
            });
        json!({"machine": machine.as_str(), "pin": pin.to_string(), "over": over})
    }

    /// `state`'s `drag`: `null`, or what is lifted, where it
    /// is drawn, and where it would land: `{"strip": before}` (a tab's id,
    /// or `null` for its group's end), `"back"`, `{"pane", "side"}`, or
    /// `null` for nowhere.
    fn drag_json(&self) -> Value {
        let rect = |r: &crate::model::layout::Rect| json!({"x": r.x, "y": r.y, "width": r.w, "height": r.h});
        let at_strip = |d: Option<scene::StripDrop>| match d {
            Some(scene::StripDrop::At(before)) => json!({"strip": before.map(|t| t.to_string())}),
            // A new group, for a private session: before this tab's.
            Some(scene::StripDrop::Group(before)) => json!({"private": true, "before": before.map(|t| t.to_string())}),
            Some(scene::StripDrop::Away) => json!("back"),
            None => Value::Null,
        };
        let lifted = self.ui().scene.lifted.as_ref().map(rect).unwrap_or(Value::Null);
        match &self.ui().drag {
            Some(Drag::Tab { tab, moved: true, .. }) => {
                // Out: into the window it is over, else a new
                // one (a window's only tab, nowhere: it goes back).
                let d = self.ui().drag_out.unwrap_or_default();
                let target = match (d.out, d.over) {
                    (false, _) => at_strip(self.ui().scene.strip_drop),
                    (true, Some(w)) => {
                        let before = self.wins.get(&w).and_then(|ui| match ui.scene.strip_drop {
                            Some(scene::StripDrop::At(b)) => Some(b.map(|t| t.to_string())),
                            _ => None,
                        });
                        json!({"window": w.to_string(), "strip": before.is_some(), "before": before.flatten()})
                    }
                    (true, None) if self.workspace.layout.window_tabs().len() < 2 => Value::Null,
                    (true, None) => json!("new_window"),
                };
                json!({"kind": "tab", "id": tab.to_string(), "rect": lifted, "out": d.out, "target": target})
            }
            Some(Drag::PaneBar { pane, moved: true, .. }) => {
                let (x, y) = self.ui().pointer;
                let target = if self.ui().scene.strip_row.is_some_and(|r| r.contains(x, y)) {
                    match self.ui().scene.strip_drop {
                        None => json!({"strip": null}),
                        d => at_strip(d),
                    }
                } else {
                    match self.ui().pane_onto {
                        Some((p, side)) => json!({"pane": p.to_string(), "side": side.as_str()}),
                        None => Value::Null,
                    }
                };
                json!({"kind": "pane", "id": pane.to_string(), "rect": lifted, "target": target})
            }
            _ => Value::Null,
        }
    }

    /// Where the tabs and sidebar rows are, from what was last drawn, so a
    /// test can click and drag them.
    pub(super) fn add_rects(&mut self, s: &mut Value) {
        self.measure();
        self.rebuild();
        let rect = |r: &crate::model::layout::Rect| json!({"x": r.x, "y": r.y, "width": r.w, "height": r.h});
        // Every tab where it's drawn, in view or scrolled out of it.
        for (id, r, in_view) in &self.ui().scene.tabs {
            if let Some(tabs) = s["tabs"].as_array_mut()
                && let Some(t) = tabs.iter_mut().find(|t| t["id"] == json!(id.to_string()))
            {
                t["rect"] = rect(r);
                t["in_view"] = json!(in_view);
            }
        }
        for (first, r, text) in &self.ui().scene.labels {
            if let Some(groups) = s["strip"]["groups"].as_array_mut()
                && let Some(g) = groups.iter_mut().find(|g| g["tabs"][0] == json!(first.to_string()))
            {
                g["rect"] = rect(r);
                g["drawn"] = json!(text);
            }
        }
        s["strip"]["rect"] = self.ui().scene.strip.as_ref().map(rect).unwrap_or(Value::Null);
        // Each window covered wholly by others, as the OS says: it draws
        // again once it shows.
        if let Some(windows) = s["windows"].as_array_mut() {
            for w in windows.iter_mut() {
                let id = w["id"].as_str().and_then(crate::model::layout::WindowId::parse);
                w["occluded"] = json!(id.and_then(|id| self.wins.get(&id)).is_some_and(|u| u.occluded));
            }
        }
        // What's being dragged, and where it would land.
        s["drag"] = self.drag_json();
        // The pointer.
        s["window"]["cursor"] = json!(format!("{:?}", self.cursor_now()).to_lowercase());
        // Each window's inner area on the screen, where the platform says
        // (not on Wayland): how a check aims a drag at another window.
        if let Some(windows) = s["windows"].as_array_mut() {
            for w in windows.iter_mut() {
                let Some(id) = w["id"].as_str().and_then(crate::model::layout::WindowId::parse) else { continue };
                let surface = self.wins.get(&id).and_then(|u| u.surface.as_ref());
                w["screen"] =
                    surface.and_then(|s| dragout::screen_rect(&s.window)).map(|r| rect(&r)).unwrap_or(Value::Null);
            }
        }
        // Jump anywhere's box at the strip's right end (the owner, 2026-11-12).
        s["strip"]["jump"] = self
            .ui()
            .scene
            .jump
            .map(|(r, compact)| json!({"rect": rect(&r), "compact": compact}))
            .unwrap_or(Value::Null);
        // What each drawn pane bar left out.
        for (id, dropped) in &self.ui().scene.bars {
            if let Some(panes) = s["panes"].as_array_mut()
                && let Some(p) = panes.iter_mut().find(|p| p["id"] == json!(id.to_string()))
            {
                p["bar"]["dropped"] = json!(dropped);
            }
        }
        // The words of who drives and the notes as drawn, shortened where
        // narrow, and the footer's.
        for (id, words) in &self.ui().scene.bar_words {
            if let Some(panes) = s["panes"].as_array_mut()
                && let Some(p) = panes.iter_mut().find(|p| p["id"] == json!(id.to_string()))
            {
                p["bar"]["drawn_driver"] = json!(words);
            }
        }
        for (id, lines) in &self.ui().scene.notes {
            if let Some(panes) = s["panes"].as_array_mut()
                && let Some(p) = panes.iter_mut().find(|p| p["id"] == json!(id.to_string()))
                && p["announced"].is_object()
            {
                p["announced"]["drawn"] = json!(lines);
            }
        }
        s["footer_drawn"] = json!(self.ui().scene.footer);
        // The settings tab's rows as drawn: none cut.
        let row = |r: &form::RowDrawn| json!({"label": r.label, "help": r.help, "drawn": {"label": r.drawn_label, "help": r.drawn_help}});
        s["settings"]["rows"] = self.ui().scene.settings_rows.iter().map(row).collect();
        update_pill::add_drawn(s, &self.ui().scene.update_pill);
        sidebar::add_machine_rows_drawn(s, &self.ui().scene.machine_rows);
        // What a narrow Agents view left out of its rows.
        if let Some(drawn) = &self.ui().scene.agents
            && s["agents_view"].is_object()
        {
            let mut dropped = Vec::new();
            if drawn.dropped.who {
                dropped.push("who");
            }
            if drawn.dropped.age {
                dropped.push("age");
            }
            s["agents_view"]["dropped"] = json!(dropped);
            s["agents_view"]["scroll"] = json!(drawn.scroll);
        }
        s["strip"]["scroll"] = json!(self.ui().scene.strip_scroll);
        // What's being dragged in the strip: a tab, or a group by its
        // first tab (its label's).
        s["strip"]["drag"] = match self.ui().drag {
            Some(Drag::Tab { tab, moved: true, .. }) => json!({"tab": tab.to_string()}),
            Some(Drag::Group(first)) => json!({"group": first.to_string()}),
            _ => Value::Null,
        };
        for hit in &self.ui().scene.hits {
            match &hit.target {
                // A terminal's row: its own rect, and its session's the first
                // of its rows.
                Target::SessionTerminal { machine, session, terminal } => {
                    if let Some(rows) = s["sidebar"]["sessions"].as_array_mut()
                        && let Some(r) = rows
                            .iter_mut()
                            .find(|r| r["id"] == json!(session.as_str()) && r["machine"] == json!(machine.as_str()))
                    {
                        if !r["rect"].is_object() {
                            r["rect"] = rect(&hit.rect);
                        }
                        if let Some(t) = r["terminals"]
                            .as_array_mut()
                            .and_then(|ts| ts.iter_mut().find(|t| t["id"] == json!(terminal.as_str())))
                        {
                            t["rect"] = rect(&hit.rect);
                        }
                    }
                }
                Target::Session { machine, session } | Target::Shared { machine, session } => {
                    let list = if matches!(hit.target, Target::Shared { .. }) { "shared" } else { "sessions" };
                    if let Some(rows) = s["sidebar"][list].as_array_mut()
                        && let Some(r) = rows
                            .iter_mut()
                            .find(|r| r["id"] == json!(session.as_str()) && r["machine"] == json!(machine.as_str()))
                    {
                        r["rect"] = rect(&hit.rect);
                    }
                }
                Target::Machine(id) | Target::RailMachine(id) => {
                    let key = if matches!(hit.target, Target::Machine(_)) { "rect" } else { "rail_rect" };
                    if let Some(rows) = s["sidebar"]["machines"].as_array_mut()
                        && let Some(r) = rows.iter_mut().find(|r| r["id"] == json!(id.as_str()))
                    {
                        r[key] = rect(&hit.rect);
                    }
                }
                Target::Agent { machine, terminal, .. } => {
                    if let Some(rows) = s["sidebar"]["agents"].as_array_mut()
                        && let Some(r) = rows.iter_mut().find(|r| {
                            r["terminal"] == json!(terminal.as_str()) && r["machine"] == json!(machine.as_str())
                        })
                    {
                        r["rect"] = rect(&hit.rect);
                    }
                }
                // The Agents view's rows and their buttons.
                Target::AgentsRow { machine, terminal, .. } | Target::AgentsButton { machine, terminal, .. } => {
                    let key = if matches!(hit.target, Target::AgentsRow { .. }) { "rect" } else { "button_rect" };
                    let rows = s["agents_view"]["groups"]
                        .as_array_mut()
                        .into_iter()
                        .flatten()
                        .flat_map(|g| g["rows"].as_array_mut().into_iter().flatten());
                    for r in rows {
                        if r["terminal"] == json!(terminal.as_str()) && r["machine"] == json!(machine.as_str()) {
                            r[key] = rect(&hit.rect);
                        }
                    }
                }
                Target::JumpItem(i) => {
                    if let Some(item) = s["jump"]["items"].as_array_mut().and_then(|items| items.get_mut(*i)) {
                        item["rect"] = rect(&hit.rect);
                    }
                }
                Target::Pin { machine, pin } => {
                    if let Some(rows) = s["sidebar"]["pins"].as_array_mut()
                        && let Some(r) = rows
                            .iter_mut()
                            .find(|r| r["id"] == json!(pin.to_string()) && r["machine"] == json!(machine.as_str()))
                    {
                        r["rect"] = rect(&hit.rect);
                    }
                }
                Target::Entry { machine: m, path, .. } => {
                    if let Some(rows) = s["sidebar"]["files"].as_array_mut()
                        && let Some(r) = rows.iter_mut().find(|r| {
                            r["machine"] == json!(m.as_str()) && r["path"] == json!(path) && r["kind"] != "more"
                        })
                    {
                        r["rect"] = rect(&hit.rect);
                    }
                }
                _ => {}
            }
        }
        let scene = &self.ui().scene;
        s["buttons"] = scene
            .hits
            .iter()
            .filter(|h| clickable(scene, h))
            .map(|h| json!({"label": h.label, "rect": rect(&h.rect)}))
            .collect();
    }
}

/// Whether `hit` is a button a test may click: it has a name, and a
/// click at its centre, where a test clicks, doesn't land on something
/// drawn over it (an open menu's rows over the view's own buttons of the
/// same name), which a person couldn't click there either. One out of
/// view (no size) is still listed, so a test finds it to scroll to.
fn clickable(scene: &scene::Scene, hit: &scene::Hit) -> bool {
    let r = &hit.rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let covered = r.contains(x, y) && scene.hit(x, y).is_some_and(|top| top.target != hit.target);
    !hit.label.is_empty() && !covered
}

#[cfg(test)]
mod tests {
    use super::clickable;
    use crate::model::changes::Hit as ChangesHit;
    use crate::model::git_menu::Hit as MenuHit;
    use crate::model::layout::{PaneId, Rect};
    use crate::ui::scene::{Scene, Target};

    #[test]
    fn a_button_under_an_open_menu_isnt_clickable_and_one_out_of_view_is() {
        let mut s = Scene::default();
        let pane = PaneId(1);
        s.hit_area(Rect::new(200.0, 230.0, 22.0, 22.0), Target::Changes(pane, ChangesHit::UnstageAll), "Unstage all");
        s.hit_area(Rect::new(0.0, 0.0, 0.0, 0.0), Target::Changes(pane, ChangesHit::StageAll), "Stage all");
        s.hit_area(Rect::new(150.0, 100.0, 200.0, 300.0), Target::GitMenu(MenuHit::Card), "");
        s.hit_area(
            Rect::new(150.0, 236.0, 200.0, 24.0),
            Target::GitMenu(MenuHit::Row { sub: false, index: 4, dimmed: false }),
            "Unstage all",
        );
        assert!(!clickable(&s, &s.hits[0]), "under the menu");
        assert!(clickable(&s, &s.hits[1]), "out of view, still found to scroll to");
        assert!(!clickable(&s, &s.hits[2]), "no name");
        assert!(clickable(&s, &s.hits[3]), "the menu's own row");
    }
}
