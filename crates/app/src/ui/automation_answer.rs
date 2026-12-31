//! The automation socket's requests answered on the window's thread:
//! `state`, shots, and the window a request acts in. Its own module as the
//! socket's way in, apart from its input.

use super::{App, text};
use crate::automation::{self, Request};
use crate::language::Languages;
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::model::settings::OptionAsAlt;
use crate::model::state::{self, UiFacts};
use serde_json::{Value, json};
use std::time::Instant;

impl App {
    fn facts(&self) -> UiFacts {
        let mut times: Vec<f64> = self.frame_ms.iter().copied().collect();
        times.sort_by(|a, b| a.total_cmp(b));
        let at = |q: f64| times[((times.len() - 1) as f64 * q).round() as usize];
        let mut keys: Vec<f64> = self.key_ms.iter().copied().collect();
        keys.sort_by(|a, b| a.total_cmp(b));
        let key_at = |q: f64| keys[((keys.len() - 1) as f64 * q).round() as usize];
        let mut predicted: Vec<f64> = self.predicted_ms.iter().copied().collect();
        predicted.sort_by(|a, b| a.total_cmp(b));
        let predicted_at = |q: f64| predicted[((predicted.len() - 1) as f64 * q).round() as usize];
        let atlas = self.gpu.as_ref().map(|g| g.atlas_stats()).unwrap_or_default();
        UiFacts {
            focused: self.ui().focused,
            scale: self.ui().scale,
            frames: self.frames,
            frame_ms: (!times.is_empty()).then(|| (at(0.5), at(0.95), times[times.len() - 1])),
            rows_drawn: self.ui().scene.rows_drawn,
            rows_shaped: self.terminals.shaped_last,
            rows_shaped_total: self.terminals.shaped_total,
            key_ms: (!keys.is_empty()).then(|| (key_at(0.5), key_at(0.95), keys[keys.len() - 1], keys.len())),
            predicted_key_ms: (!predicted.is_empty())
                .then(|| (predicted_at(0.5), predicted_at(0.95), predicted[predicted.len() - 1], predicted.len())),
            torn_frames: self.terminals.torn,
            frame_wanted: self.ui().frame_asked || self.ui().frame_due.is_some(),
            wakes_in_ms: self.wakes_at.map(|t| t.saturating_duration_since(Instant::now()).as_secs_f64() * 1000.0),
            resizes_sent: self.resizes_sent,
            frame_causes: self.frame_causes.iter().cloned().collect(),
            refresh_ms: self.refresh.as_secs_f64() * 1000.0,
            atlas: (atlas.0, atlas.1),
            hover: self
                .ui()
                .hover
                .as_ref()
                .and_then(|t| self.ui().scene.hits.iter().find(|h| &h.target == t))
                .map(|h| h.label.text().to_string()),
            members: self.window_theme().members,
            accent: self.window_theme().ui.accent,
            notifier: self.notifier.shows_with(),
            sound_player: self.sound.plays_with(),
            hover_link: self.ui().link.clone(),
            links: self.links_done(),
            reopens: self.reopen.asked,
            raises: self.raises,
            raised: self.raised,
        }
    }

    pub(super) fn automation(&mut self, request: Request) {
        // In the window it names, else the focused one, else the one acted
        // in last.
        if let Err(why) = self.automation_window(&request.body["window"]) {
            let _ = request.reply.send(automation::error(&why));
            return;
        }
        if request.body["cmd"] == "shot" {
            self.measure();
            // On a narrow window the panel can cover a pane crop too.
            if self.workspace.win().panel.visible && !crate::panel::fixture() {
                let _ = request.reply.send(automation::error("Hide the extension before taking a shot"));
                return;
            }
            if self.ui().dressing.waiting() {
                // A deferred request must survive focus changes, never a change of window.
                let window = self.ui_current;
                self.ui_mut().dressing.defer_shot(window, request);
                return;
            }
            // Answered from a thread of its own once the PNG is written.
            self.shot(&request.body, request.reply);
            return;
        }
        if let Some(reply) = self.listing_hook(&request.body) {
            let _ = request.reply.send(reply);
            return;
        }
        let prev_auto = self.automation_request;
        self.automation_request = !cfg!(feature = "harness");
        let reply = self.answer(&request.body);
        self.automation_request = prev_auto;
        let _ = request.reply.send(reply);
    }

    fn answer(&mut self, body: &Value) -> Value {
        match body["cmd"].as_str() {
            Some("state") => self.state_answer(body),
            Some("layouts") => super::automation_layouts::list(&self.paths.config, &self.workspace),
            Some("do") => self.answer_do(body),
            Some("input") => {
                let Some(events) = body["events"].as_array() else {
                    return automation::error("`input` needs `events`");
                };
                for event in events {
                    if let Err(why) = self.input_event(event) {
                        return automation::error(&why);
                    }
                    self.sync_extensions();
                    self.update_cursor();
                }
                json!({"ok": true})
            }
            Some("raise") => self.raise_answer(body),
            Some("quit") => {
                self.quit_asked = true;
                json!({"ok": true})
            }
            other => automation::error(&format!("no request called {other:?}")),
        }
    }

    fn answer_do(&mut self, body: &Value) -> Value {
        let Some(id) = body["command"].as_str() else { return automation::error("`do` needs `command`") };
        let Some(command) = Command::from_id(id) else {
            return automation::error(&format!("no command called `{id}`"));
        };
        if command == Command::MicToggle && !cfg!(feature = "harness") {
            return automation::error("microphone can only be toggled directly by the user");
        }
        let args: Vec<String> = body["args"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        match self.run_command(command, &args) {
            Ok(()) => json!({"ok": true}),
            Err(why) => automation::error(&Languages::english(&why)),
        }
    }

    /// The reply to `state`.
    fn state_answer(&mut self, body: &Value) -> Value {
        let mut s = state::state(&self.workspace, &self.facts());
        s["ok"] = json!(true);
        s["fonts"] = json!({
            "ui": self.fonts.family(text::Face::Ui),
            "mono": self.fonts.family(text::Face::Mono),
            "fallbacks": self.fonts.fallbacks(),
            "uncovered": self.fonts.uncovered.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
        });
        let (width, height) = self.keyboard_cell();
        s["cell"] = json!({"width": width, "height": height});
        let now = Instant::now();
        #[cfg(feature = "harness")]
        {
            s["window"]["ime_allowed"] = json!(self.ui().ime_allowed);
            s["window"]["focus_reported"] = json!(self.focus_reported.is_some());
            s["window"]["files_over"] = json!(self.ui().os_over);
            s["window"]["pictures"] = json!(self.ui().picture_frames);
            s["window"]["pictures"]["playing"] = json!(self.ui().dressing.playback.playing);
            s["window"]["viewer_preedit"] =
                json!(self.workspace.shown_viewer().is_some_and(|(_, v)| v.marked().is_some()));
            s["window"]["clear_alpha"] = json!(self.ui().scene.clear.a);
            s["window"]["resize_handles"] =
                json!(self.ui().scene.hits.iter().any(|h| matches!(h.target, super::scene::Target::ResizeWindow(_))));
            s["window"]["pictures"]["font_blocked"] = json!(self.reader_blocked());
            s["window"]["pictures"]["waiting"] = json!(self.ui().dressing.waiting());
        }
        let native = &self.ui().native;
        s["window"]["requested"] = json!(native.requested.kind);
        s["window"]["granted"] = json!(native.granted.kind);
        s["window"]["reason"] = json!(native.granted.reason);
        s["window"]["cursor_blink"] = json!({"blinking": self.blink_wanted(now), "on": self.blink_on(now)});
        s["adapter"] = json!(self.gpu.as_ref().map(|g| g.adapter_name()));
        s["problems"] =
            self.workspace.problems.iter().map(|why| self.workspace.languages.show(why).text().to_string()).collect();
        s["window"]["option_as_alt"] = json!(self.told_option_as_alt.map(OptionAsAlt::as_str));
        s["settings"]["values"] = self.settings.to_json();
        s["settings"]["file"] = json!(self.paths.config.join("settings.toml"));
        s["settings"]["status"] = json!(self.settings_status.as_ref().map(|how| match how {
            super::form::SaveOutcome::Saved => "saved".to_string(),
            super::form::SaveOutcome::NotSaved(why) => self.workspace.languages.show(why).text().to_string(),
        }));
        s["settings"]["saving"] = json!(self.saving > 0);
        s["settings"]["editing"] = json!(self.font_field);
        s["settings"]["themes"] =
            self.workspace.themes.iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
        let mut theme = self.window_theme().to_json();
        theme["choice"] = json!(self.settings.theme.id());
        theme["system"] = json!(self.system_dark.map(|d| if d { "dark" } else { "light" }));
        s["theme"] = theme;
        self.add_pane_fonts(&mut s, body["styles"] == true);
        self.add_rects(&mut s);
        if cfg!(feature = "harness") && body["texts"] == true {
            s["texts"] = self.texts_drawn();
        }
        s["sidebar"]["pin_drag"] = self.pin_drag();
        s
    }

    /// Each pane's fonts as drawn, what they lack and, with `styles`, its
    /// rows' runs of one style.
    fn add_pane_fonts(&self, s: &mut Value, styles: bool) {
        if let Some(panes) = s["panes"].as_array_mut() {
            for p in panes.iter_mut() {
                let Some(pane) = p["id"].as_str().and_then(PaneId::parse).and_then(|id| self.workspace.seen_pane(id))
                else {
                    continue;
                };
                #[cfg(feature = "harness")]
                {
                    p["size_events"] = json!(pane.counts.size_events);
                }
                let set = self.pane_set(pane.id).map_or(0, |s| s.id);
                let (fonts, missing) = self.terminals.fonts_of(&pane, set);
                let mut families: Vec<&str> = fonts.iter().map(|f| self.fonts.family_of(*f)).collect();
                families.sort_unstable();
                families.dedup();
                p["drawn"]["fonts"] = json!(families);
                p["drawn"]["missing"] = json!(missing);
                if styles {
                    p["drawn"]["runs"] = state::styled_rows(&pane);
                }
            }
        }
    }

    /// The test hook holding a machine's listings aside (`hold-listing`)
    /// or taking in the latest (`take-listing`), refused by the workspace
    /// in an app a test didn't start; `None` for any other request.
    fn listing_hook(&mut self, body: &Value) -> Option<Value> {
        let cmd = body["cmd"].as_str().filter(|c| ["hold-listing", "take-listing"].contains(c))?;
        let Some(machine) = body["machine"].as_str() else {
            return Some(automation::error(&format!("`{cmd}` needs `machine`")));
        };
        let done = match cmd {
            "hold-listing" => self.workspace.hold_listing(machine),
            _ => self.workspace.take_listing(machine),
        };
        Some(match done {
            Ok(()) => json!({"ok": true}),
            Err(why) => automation::error(&Languages::english(&why)),
        })
    }

    /// Act in the window `named` (`"w2"`), else the focused one, else the
    /// one focused last (or brought forward last).
    pub(super) fn automation_window(&mut self, named: &Value) -> Result<(), String> {
        let window = match named.as_str() {
            Some(name) => {
                let w = crate::model::layout::WindowId::parse(name)
                    .filter(|w| self.workspace.layout.windows().contains(w))
                    .ok_or_else(|| format!("there's no window `{name}`"))?;
                Some(w)
            }
            None => self
                .workspace
                .windows()
                .into_iter()
                .find(|(_, v)| v.window_focused)
                .map(|(w, _)| w)
                .or_else(|| self.workspace.layout.recent().first().copied()),
        };
        if let Some(w) = window {
            self.enter_window(w);
        }
        Ok(())
    }

    /// Draw a shot on the window's thread, then read it back, encode it
    /// and write it on a thread of its own, which sends the reply.
    fn shot(&mut self, body: &Value, reply: std::sync::mpsc::Sender<Value>) {
        // The terminals as they are now, drawn as the window draws them.
        self.prepare();
        let deferred = self.fonts.deferred();
        let scene = self.build();
        let region = match body["pane"].as_str() {
            None => None,
            Some(id) => {
                match PaneId::parse(id).and_then(|p| self.workspace.pane_rects().into_iter().find(|(q, _)| *q == p)) {
                    Some((_, rect)) => Some(rect),
                    None => {
                        let _ = reply.send(automation::error(&format!("no pane `{id}` is shown")));
                        return;
                    }
                }
            }
        };
        let path = self.shot_path(body);
        let scale = self.ui().scale;
        let Some(gpu) = &mut self.gpu else {
            let _ = reply.send(automation::error("the window isn't open yet"));
            return;
        };
        let started = Instant::now();
        let shot = gpu.shot(&scene, &mut self.fonts, scale as f32, region);
        // UI text in it drew a box for now: the window draws it again
        // once the character is answered, as after a frame.
        if self.fonts.deferred() != deferred {
            self.provisional = true;
            self.redraw();
        }
        self.shooting.retain(|t| !t.is_finished());
        let spawned = std::thread::Builder::new().name("yori-app-shot".into()).spawn(move || {
            let written = shot.finish().and_then(|(png, w, h)| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
                }
                std::fs::write(&path, png).map_err(|e| format!("writing {}: {e}", path.display()))?;
                Ok((w, h))
            });
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            let _ = reply.send(match written {
                Ok((w, h)) => json!({"ok": true, "path": path, "width": w, "height": h, "ms": ms}),
                Err(why) => automation::error(&why),
            });
        });
        if let Ok(thread) = spawned {
            self.shooting.push(thread);
        }
    }

    fn shot_path(&mut self, body: &Value) -> std::path::PathBuf {
        if let Some(path) = body["path"].as_str() {
            return path.into();
        }
        self.shots += 1;
        self.paths.app_home.join("shots").join(format!("shot-{}.png", self.shots))
    }
}
