//! The automation socket's `input` events: keys, text, input methods, the
//! pointer, the wheel and focus, each handled as the OS's would be. Its own
//! module as the socket's input.

use super::ime::{ImeEvent, Source};
use super::{App, input};
use crate::language::Languages;
use crate::model::handover::ownership::ReviewId;
use serde_json::Value;

const WINDOW_ACTIONS: &str = "a window event's `action` is `close`, `minimise`, `restore` or `resize`";

pub(super) enum AutomationReview {
    Live(ReviewId),
    Discarded,
    Ordinary,
}

impl App {
    pub(super) fn input_event(&mut self, event: &Value) -> Result<(), String> {
        // Each event in the window it names.
        if !event["window"].is_null() {
            self.automation_window(&event["window"])?;
        }
        match event["type"].as_str() {
            Some("window") => self.automation_window_action(event),
            Some("focus") => self.automation_focus(event),
            Some("echo" | "mic") => self.automation_audio(event),
            Some("notification") => self.automation_notification(event),
            Some("pointer") => self.automation_pointer(event),
            Some("modifiers") => self.automation_modifiers(event),
            Some("files") => self.automation_files(event),
            Some("appearance") => self.automation_appearance(event),
            Some("scroll") => self.automation_scroll(event),
            Some("ime") => self.automation_ime(event),
            _ => self.automation_keys(event),
        }
    }

    fn automation_appearance(&mut self, event: &Value) -> Result<(), String> {
        let dark = event["dark"].as_bool().ok_or("an appearance event needs `dark`")?;
        self.system_appearance(Some(dark));
        Ok(())
    }

    fn automation_window_action(&mut self, event: &Value) -> Result<(), String> {
        match event["action"].as_str() {
            Some("close") => {
                if self.workspace.layout.windows().len() < 2 {
                    self.quit_asked = true;
                } else if let Err(why) = self.workspace.close_window(None) {
                    self.workspace.say(why);
                }
                self.redraw();
                Ok(())
            }
            Some(action @ ("minimise" | "restore")) => {
                let minimised = action == "minimise";
                if let Some(s) = &self.ui().surface {
                    s.window.set_minimized(minimised);
                }
                self.workspace.win_mut().window_shown = !minimised;
                if minimised {
                    self.panel_blur();
                }
                self.redraw();
                Ok(())
            }
            Some("resize") => self.resize_asked(event),
            #[cfg(feature = "harness")]
            action => self.harness_window_action(action),
            #[cfg(not(feature = "harness"))]
            _ => Err(WINDOW_ACTIONS.into()),
        }
    }

    #[cfg(feature = "harness")]
    fn harness_window_action(&mut self, action: Option<&str>) -> Result<(), String> {
        match action {
            Some("occlude" | "reveal") => {
                self.occluded_changed(action == Some("occlude"));
                Ok(())
            }
            Some("recover-on-upload") => {
                self.ui_mut().picture_frames.recover_on_upload = true;
                Ok(())
            }
            Some("hold-fonts") => {
                self.assets.fonts.reader.paused = true;
                Ok(())
            }
            Some("release-fonts") => self.assets.fonts.reader.release(),
            Some("expire-fonts") => self.expire_fonts(),
            _ => Err(WINDOW_ACTIONS.into()),
        }
    }

    fn automation_focus(&mut self, event: &Value) -> Result<(), String> {
        let focused = event["focused"].as_bool().ok_or("a focus event needs `focused`")?;
        match self.automation_review_target(event) {
            AutomationReview::Live(review) => {
                self.review_focused(review, focused);
                return Ok(());
            }
            AutomationReview::Discarded => return Ok(()),
            AutomationReview::Ordinary => {}
        }
        self.ui_mut().focused = focused;
        self.workspace.win_mut().window_focused = self.ui().focused;
        if self.ui().focused {
            self.workspace.layout.touch(self.ui_current);
            self.workspace.on_focus();
            self.check_build();
        } else {
            self.panel_blur();
            self.workspace.close_menus();
        }
        self.redraw();
        Ok(())
    }

    fn automation_audio(&mut self, event: &Value) -> Result<(), String> {
        if event["type"].as_str() == Some("mic") {
            return self.automation_mic(event);
        }
        self.automation_echo(event)
    }

    fn automation_echo(&mut self, event: &Value) -> Result<(), String> {
        match event["action"].as_str() {
            Some("finish") => {
                self.workspace.echo_finished();
                self.redraw();
                Ok(())
            }
            _ => Err("an echo event's `action` is `finish`".into()),
        }
    }

    fn automation_mic(&mut self, event: &Value) -> Result<(), String> {
        match event["action"].as_str() {
            Some("sleep") if cfg!(feature = "harness") => {
                self.on_system_sleep_or_lock();
                Ok(())
            }
            Some("sleep") => Err("mic sleep event is only available in harness builds".into()),
            _ => Err("a mic event's `action` is `sleep`".into()),
        }
    }

    fn automation_notification(&mut self, event: &Value) -> Result<(), String> {
        let id = event["id"].as_u64().ok_or("a notification event needs `id`")?;
        match event["action"].as_str() {
            Some("click") => self.notification_clicked(id, None).map_err(|why| Languages::english(&why)),
            _ => Err("a notification event's `action` is `click`".into()),
        }
    }

    fn automation_scroll(&mut self, event: &Value) -> Result<(), String> {
        if matches!(self.automation_review_target(event), AutomationReview::Live(_) | AutomationReview::Discarded) {
            return Ok(());
        }
        let (x, y) = (
            event["x"].as_f64().ok_or("a scroll event needs `x`")?,
            event["y"].as_f64().ok_or("a scroll event needs `y`")?,
        );
        let rows = event["rows"].as_i64().ok_or("a scroll event needs `rows`")?;
        let mods: Vec<&str> =
            event["mods"].as_array().map(|a| a.iter().filter_map(|m| m.as_str()).collect()).unwrap_or_default();
        if let Some(m) = mods.iter().find(|m| **m != "shift") {
            return Err(format!("a scroll takes only `shift`, not `{m}`"));
        }
        self.pointer_move(x as f32, y as f32);
        if self.over_strip() {
            self.forget_panel_input();
            self.workspace.win_mut().strip_scroll += rows as f32 * 40.0;
            self.rebuild();
            self.redraw();
            return Ok(());
        }
        let held = self.modifiers.held;
        self.modifiers.held.shift = mods.contains(&"shift");
        self.scroll_at(x as f32, y as f32, rows as isize);
        self.modifiers.held = held;
        Ok(())
    }

    fn automation_ime(&mut self, event: &Value) -> Result<(), String> {
        let ime = if let Some(text) = event["preedit"].as_str() {
            ImeEvent::Preedit(text.to_string())
        } else if let Some(text) = event["commit"].as_str() {
            ImeEvent::Commit(text.to_string())
        } else {
            return Err("an ime event needs `preedit` or `commit`".into());
        };
        match self.automation_review_target(event) {
            AutomationReview::Live(review) => self.review_ime(review, ime),
            AutomationReview::Discarded => {}
            AutomationReview::Ordinary => self.ime(Source::Automation, ime),
        }
        Ok(())
    }

    fn automation_keys(&mut self, event: &Value) -> Result<(), String> {
        let target = self.automation_review_target(event);
        for press in input::from_json(event, self.platform)? {
            match target {
                AutomationReview::Live(review) => self.review_key(review, &press),
                AutomationReview::Discarded => {}
                AutomationReview::Ordinary => self.key_from(Source::Automation, press),
            }
        }
        Ok(())
    }

    pub(super) fn automation_review_target(&self, event: &Value) -> AutomationReview {
        let explicit = event["target"].as_str();
        if explicit == Some("ordinary") {
            return AutomationReview::Ordinary;
        }
        if explicit == Some("handover") {
            let wanted_id = event["review_id"].as_u64();
            return match self.workspace.win().handover.as_ref().map(|d| d.review_id()) {
                Some(review) if self.reviews.contains(review) && wanted_id.is_none_or(|id| id == review.id()) => {
                    AutomationReview::Live(review)
                }
                _ => AutomationReview::Discarded,
            };
        }
        match self.active_shown_review() {
            Some(review) => AutomationReview::Live(review),
            None => AutomationReview::Ordinary,
        }
    }

    /// A window event asking for the window `width` × `height` logical
    /// pixels, as a person dragging its edge would: what the windowing
    /// system applies at once is taken as its resize.
    fn resize_asked(&mut self, event: &Value) -> Result<(), String> {
        let size = |key: &str| event[key].as_f64().ok_or("a resize needs `width` and `height`");
        let asked = winit::dpi::LogicalSize::new(size("width")?, size("height")?);
        let applied = self.ui().surface.as_ref().and_then(|s| s.window.request_inner_size(asked));
        if let Some(size) = applied {
            self.resized(size);
        }
        self.redraw();
        Ok(())
    }
}
