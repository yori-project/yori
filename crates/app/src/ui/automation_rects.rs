//! Where the tabs, sidebar rows and what is dragged are, from what was last
//! drawn, for `state`: so a test finds what to click. Its own module as the
//! geometry the socket reports.

use super::drag::Drag;
use super::{App, dragout, files, form, scene, sidebar, update_pill};
use crate::model::blocks::Places;
use crate::model::layout::Rect;
use crate::model::person_card::Place;
use crate::model::workspace::Workspace;
use hit_rects::rect;
use serde_json::{Value, json};

mod hit_rects;
mod texts;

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
            _ => self.quick_drag_view(),
        }
    }

    /// Where the tabs and sidebar rows are, from what was last drawn, so a
    /// test can click and drag them.
    pub(super) fn add_rects(&mut self, s: &mut Value) {
        self.measure();
        self.rebuild();
        s["blocks"] = blocks_json(&self.workspace, &self.ui().scene.places);
        self.add_strip_rects(s);
        self.add_window_rects(s);
        // What's being dragged, and where it would land.
        s["drag"] = self.drag_json();
        s["sidebar"]["field"] = self.sidebar_field_json();
        s["sidebar"]["drop"] = self.sidebar_drop_json();
        // The pointer.
        s["window"]["cursor"] = json!(format!("{:?}", self.cursor_now()).to_lowercase());
        self.add_words_drawn(s);
        update_pill::add_drawn(s, &self.ui().scene.update_pill);
        sidebar::add_machine_rows_drawn(s, &self.ui().scene.machine_rows);
        self.add_agents_view_drawn(s);
        if crate::panel::fixture() {
            s["panel"] = self.workspace.win().panel.fixture_view(&self.workspace.languages);
            s["reading_clipboard"] = json!(self.paste_reading);
        }
        hit_rects::add_hit_rects(s, &self.ui().scene);
        person_rects(&self.ui().scene, s);
        let mut buttons: Vec<Value> = {
            let scene = &self.ui().scene;
            scene.hits.iter().filter_map(|hit| button(scene, hit)).collect()
        };
        if let Some(review) = self.workspace.win().handover.as_ref().map(|d| d.review_id())
            && let Some(handover) = s["handover"].as_object_mut()
        {
            handover.insert("review_id".into(), json!(review.id()));
            handover.insert("window_open".into(), json!(self.reviews.contains(review)));
            handover.insert("window_focused".into(), json!(self.reviews.focused(review)));
        }
        if let Some(review) = self.active_shown_review()
            && let Some(review_scene) = self.review_scene_mut(review)
        {
            for mut b in review_scene.hits.iter().filter_map(|hit| button(review_scene, hit)) {
                b["target"] = json!("handover");
                buttons.push(b);
            }
        }
        s["buttons"] = Value::Array(buttons);
    }

    /// Every tab where it's drawn, in view or scrolled out of it, each
    /// group's label, the strip, its scroll, Jump anywhere's box at its
    /// right end, and what's being dragged in it: a tab, or a group by its
    /// first tab (its label's).
    fn add_strip_rects(&self, s: &mut Value) {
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
        s["strip"]["jump"] = self
            .ui()
            .scene
            .jump
            .map(|(r, compact)| json!({"rect": rect(&r), "compact": compact}))
            .unwrap_or(Value::Null);
        s["strip"]["scroll"] = json!(self.ui().scene.strip_scroll);
        s["strip"]["drag"] = match self.ui().drag {
            Some(Drag::Tab { tab, moved: true, .. }) => json!({"tab": tab.to_string()}),
            Some(Drag::Group(first)) => json!({"group": first.to_string()}),
            _ => Value::Null,
        };
    }

    /// Each window covered wholly by others, as the OS says (it draws again
    /// once it shows), and its inner area on the screen, where the platform
    /// says (not on Wayland): how a check aims a drag at another window.
    fn add_window_rects(&self, s: &mut Value) {
        let Some(windows) = s["windows"].as_array_mut() else { return };
        for w in windows.iter_mut() {
            let id = w["id"].as_str().and_then(crate::model::layout::WindowId::parse);
            let ui = id.and_then(|id| self.wins.get(&id));
            w["occluded"] = json!(ui.is_some_and(|u| u.occluded));
            if id.is_none() {
                continue;
            }
            let surface = ui.and_then(|u| u.surface.as_ref());
            w["screen"] =
                surface.and_then(|s| dragout::screen_rect(&s.window)).map(|r| rect(&r)).unwrap_or(Value::Null);
        }
    }

    /// What each drawn pane bar left out, the words of who drives and the
    /// notes as drawn, shortened where narrow, the footer's, and the
    /// settings tab's rows as drawn: none cut.
    fn add_words_drawn(&self, s: &mut Value) {
        let scene = &self.ui().scene;
        for (id, dropped) in &scene.bars {
            if let Some(p) = pane_of(s, id) {
                p["bar"]["dropped"] = json!(dropped);
            }
        }
        for (id, words) in &scene.bar_words {
            if let Some(p) = pane_of(s, id) {
                p["bar"]["drawn_driver"] = json!(words);
            }
        }
        for (id, lines) in &scene.notes {
            if let Some(p) = pane_of(s, id).filter(|p| p["announced"].is_object()) {
                p["announced"]["drawn"] = json!(lines);
            }
        }
        s["snippets"]["file"] = json!(self.paths.config.join(crate::model::snippets::FILE));
        s["quick_actions"]["file"] = json!(self.paths.config.join(crate::model::quick_actions::FILE));
        if let Some(form) = s["snippets"]["form"].as_object_mut() {
            let rects = scene.snippet_fields.iter().map(|f| (f.field.as_str().to_string(), rect(&f.text)));
            form.insert("rects".into(), Value::Object(rects.collect()));
        }
        s["footer_drawn"] = json!(scene.footer);
        let row = |r: &form::RowDrawn| json!({"label": r.label, "help": r.help, "drawn": {"label": r.drawn_label, "help": r.drawn_help}});
        s["settings"]["rows"] = scene.settings_rows.iter().map(row).collect();
    }

    /// What a narrow Agents view left out of its rows, and its scroll.
    fn add_agents_view_drawn(&self, s: &mut Value) {
        let Some(drawn) = &self.ui().scene.agents else { return };
        if !s["agents_view"].is_object() {
            return;
        }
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
}

/// `state`'s `blocks`: the window's rows, columns and blocks where they were
/// drawn, in that order. In a folded column, no slot.
fn blocks_json(w: &Workspace, places: &Places) -> Value {
    let placement = w.placement();
    let keyboard = placement.keyboard_node();
    let node = |place: &crate::model::blocks::Place| {
        json!({
            "id": place.id.as_str(),
            "kind": place.kind,
            "slot": place.spot.map(|spot| rect(&spot.slot)),
            "content": place.spot.map(|spot| rect(&spot.content)),
            "folded": place.folded,
            "scroll": place.block.filter(|block| block.is_list()).map(|_| w.win().scroll_of(&place.id)),
            "keyboard": keyboard == Some(&place.id) || (place.open().is_some() && w.focused_group(&place.id) && w.tab_shown_by(&place.id).is_none()),
        })
    };
    places.drawn.iter().map(node).collect()
}

/// The pane `id`'s entry in `state`'s `panes`.
fn pane_of<'s>(s: &'s mut Value, id: &crate::model::layout::PaneId) -> Option<&'s mut Value> {
    s["panes"].as_array_mut()?.iter_mut().find(|p| p["id"] == json!(id.to_string()))
}

/// Where each pane bar's avatars and "+N" are drawn
/// (`panes[].bar.members[].rect`, `panes[].bar.more_rect`): what opens a
/// person card from there.
fn person_rects(scene: &scene::Scene, s: &mut Value) {
    for hit in &scene.hits {
        let scene::Target::Person(place) = &hit.target else { continue };
        let Some(pane) = place.pane_bar() else { continue };
        let Some(bar) = pane_of(s, &pane) else { continue };
        match place {
            Place::PaneBar { key, .. } => {
                let fingerprint = json!(key.to_string().replace(' ', ""));
                let members = bar["bar"]["members"].as_array_mut().into_iter().flatten();
                for m in members.filter(|m| m["fingerprint"] == fingerprint) {
                    m["rect"] = rect(&hit.rect);
                }
            }
            _ => bar["bar"]["more_rect"] = rect(&hit.rect),
        }
    }
}

/// Tests click the centre of the reported rectangle. Keep offscreen buttons
/// so a test can scroll to them, but exclude buttons covered by menus.
fn button(scene: &scene::Scene, hit: &scene::Hit) -> Option<Value> {
    if hit.label.text().is_empty() || hit.target == scene::Target::FooterNote {
        return None;
    }
    let area = target_rect(scene, hit);
    let (x, y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    if area.contains(x, y) && scene.hit(x, y).is_some_and(|top| top.target != hit.target) {
        return None;
    }
    Some(json!({"label": hit.label.text(), "message": hit.label.message(), "rect": rect(&area)}))
}

/// The star follows the machine name and can straddle the row's centre.
/// Both the machine row and its button must point to the name beside it.
fn target_rect(scene: &scene::Scene, hit: &scene::Hit) -> Rect {
    use scene::Target;
    let mut area = hit.rect;
    if let Target::Machine(machine) = &hit.target
        && let Some(top) = scene.hit(area.x + area.w / 2.0, area.y + area.h / 2.0)
        && matches!(&top.target, Target::Star(id) if id == machine)
        && top.rect.x > area.x
    {
        area.w = top.rect.x - area.x;
    }
    area
}
#[cfg(test)]
mod tests {
    use super::{button, hit_rects, target_rect};
    use crate::language::Theirs;
    use crate::model::changes::Hit as ChangesHit;
    use crate::model::git_menu::Hit as MenuHit;
    use crate::model::layout::{PaneId, Rect};
    use crate::ui::scene::{Scene, Target};

    #[test]
    fn a_star_over_the_centre_leaves_the_machine_name_clickable() {
        let mut s = Scene::default();
        let id = crate::model::machines::MachineId::new("studio");
        let name = Target::Machine(id.clone());
        s.hit_area(Rect::new(12., 40., 156., 30.), name.clone(), Theirs::name("direct"));
        s.hit_area(Rect::new(82., 46., 18., 18.), Target::Star(id), Theirs::name("star"));
        let area = target_rect(&s, &s.hits[0]);
        let mut state = serde_json::json!({"sidebar": {"machines": [{"id":"studio"}]}});
        hit_rects::add_hit_rects(&mut state, &s);
        assert_eq!(state["sidebar"]["machines"][0]["rect"], button(&s, &s.hits[0]).unwrap()["rect"]);
        assert_eq!(area.right(), 82.);
        assert_eq!(s.hit(area.x + area.w / 2., 55.).unwrap().target, name);
    }

    #[test]
    fn a_button_under_an_open_menu_isnt_clickable_and_one_out_of_view_is() {
        let mut s = Scene::default();
        let pane = PaneId(1);
        s.hit_area(
            Rect::new(200.0, 230.0, 22.0, 22.0),
            Target::Changes(pane, ChangesHit::UnstageAll),
            Theirs::name("Unstage all"),
        );
        s.hit_area(
            Rect::new(0.0, 0.0, 0.0, 0.0),
            Target::Changes(pane, ChangesHit::StageAll),
            Theirs::name("Stage all"),
        );
        s.unnamed_area(Rect::new(150.0, 100.0, 200.0, 300.0), Target::GitMenu(MenuHit::Card));
        s.hit_area(
            Rect::new(150.0, 236.0, 200.0, 24.0),
            Target::GitMenu(MenuHit::Row { sub: false, index: 4, dimmed: false }),
            Theirs::name("Unstage all"),
        );
        assert!(button(&s, &s.hits[0]).is_none(), "under the menu");
        assert!(button(&s, &s.hits[1]).is_some(), "out of view, still found to scroll to");
        assert!(button(&s, &s.hits[2]).is_none(), "no name");
        assert!(button(&s, &s.hits[3]).is_some(), "the menu's own row");
    }
}
