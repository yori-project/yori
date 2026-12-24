//! The automation socket's `input` events: keys, text, input methods, the
//! pointer, the wheel and focus, each handled as the OS's would be. Its own
//! module as the socket's input.

use super::ime::{ImeEvent, Source};
use super::{App, input};
use crate::language::Languages;
use serde_json::Value;

impl App {
    pub(super) fn input_event(&mut self, event: &Value) -> Result<(), String> {
        // Each event in the window it names.
        if !event["window"].is_null() {
            self.automation_window(&event["window"])?;
        }
        match event["type"].as_str() {
            // As the OS's own: its close button, minimising, restoring, and
            // resizing.
            Some("window") => match event["action"].as_str() {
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
                    // As the OS will say: not waiting on it to.
                    self.workspace.win_mut().window_shown = !minimised;
                    if minimised {
                        self.panel_blur();
                    }
                    self.redraw();
                    Ok(())
                }
                Some("resize") => self.resize_asked(event),
                _ => Err("a window event's `action` is `close`, `minimise`, `restore` or `resize`".into()),
            },
            Some("focus") => {
                // As the OS says the window gained or lost the keyboard focus.
                self.ui_mut().focused = event["focused"].as_bool().ok_or("a focus event needs `focused`")?;
                self.workspace.win_mut().window_focused = self.ui().focused;
                if self.ui().focused {
                    self.workspace.layout.touch(self.ui_current);
                    self.workspace.on_focus();
                    self.check_build();
                } else {
                    self.panel_blur();
                    self.workspace.win_mut().pane_menu = None;
                    self.workspace.win_mut().dropdown = None;
                }
                self.redraw();
                Ok(())
            }
            Some("echo") => {
                // As the voice says it has finished what it was reading: a
                // harness build's never does by itself.
                match event["action"].as_str() {
                    Some("finish") => {
                        self.workspace.echo_finished();
                        self.redraw();
                        Ok(())
                    }
                    _ => Err("an echo event's `action` is `finish`".into()),
                }
            }
            Some("notification") => {
                // As the OS says the person clicked one of the app's
                // notifications, by its number in `state`.
                let id = event["id"].as_u64().ok_or("a notification event needs `id`")?;
                match event["action"].as_str() {
                    Some("click") => self.notification_clicked(id, None).map_err(|why| Languages::english(&why)),
                    _ => Err("a notification event's `action` is `click`".into()),
                }
            }
            Some("pointer") => self.automation_pointer(event),
            Some("modifiers") => self.automation_modifiers(event),
            Some("appearance") => {
                // As the OS says its appearance changed (dark or light).
                let dark = event["dark"].as_bool().ok_or("an appearance event needs `dark`")?;
                self.system_appearance(Some(dark));
                Ok(())
            }
            Some("scroll") => {
                // The wheel or trackpad over the pane at (x, y), by rows (up is negative).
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
                    // Over the tab strip, sideways: a row a notch's 40 px.
                    self.workspace.win_mut().strip_scroll += rows as f32 * 40.0;
                    self.rebuild();
                    self.redraw();
                    return Ok(());
                }
                // Shift held for this event as the OS would say it, then as it was.
                let held = self.modifiers.held;
                self.modifiers.held.shift = mods.contains(&"shift");
                self.scroll_at(x as f32, y as f32, rows as isize);
                self.modifiers.held = held;
                Ok(())
            }
            Some("ime") => {
                // What an input method sends: delivered as winit's are.
                if let Some(text) = event["preedit"].as_str() {
                    self.ime(Source::Automation, ImeEvent::Preedit(text.to_string()));
                } else if let Some(text) = event["commit"].as_str() {
                    self.ime(Source::Automation, ImeEvent::Commit(text.to_string()));
                } else {
                    return Err("an ime event needs `preedit` or `commit`".into());
                }
                Ok(())
            }
            _ => {
                for press in input::from_json(event, self.platform)? {
                    self.key_from(Source::Automation, press);
                }
                Ok(())
            }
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
