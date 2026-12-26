//! winit's events: the app resumed, the window's events, and the events
//! other threads send, each taken as one turn of the event loop. Its own
//! module as the window system's way in.

use super::ime::{ImeEvent, Source};
use super::user_event::UserEvent;
use super::{App, input, platform};
use crate::model::keymap::Platform;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

impl ApplicationHandler<UserEvent> for App {
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Its Wayland keyboard lives on winit's connection, which ends
        // with the event loop.
        self.locks = None;
        // A click on one could no longer go to a pane.
        self.notifier.withdraw_all();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui().surface.is_some() {
            return;
        }
        // The front window first, then every other one `layout.json` kept; the
        // front one ends up current.
        let front = self.ui_current;
        platform::no_os_tabs(event_loop);
        if self.quit_menu.is_none() {
            let proxy = self.proxy.clone();
            self.quit_menu = platform::intercept_quit(move || {
                super::event_loop::send(&proxy, UserEvent::QuitAsked);
            });
        }
        if let Err(why) = self.create_surface(event_loop) {
            eprintln!("yori-app: {why}");
            event_loop.exit();
            return;
        }
        self.sync_windows(event_loop);
        self.enter_window(front);
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: winit::event::StartCause) {
        // A pane's queue held more than a turn: the next turn, now that
        // the window has drawn and heard its input since the last.
        if self.bridge.more() {
            self.take_notices();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        // The settings, the fonts, a notification clicked: every window
        // shows what they change. Notices redraw what they change themselves.
        let everywhere = !matches!(
            event,
            UserEvent::Wake | UserEvent::Paste { .. } | UserEvent::Automation(_) | UserEvent::GatherUsage(_)
        );
        self.turn(event_loop, event.reason(), |app| {
            app.user_event_in(event);
            if everywhere {
                app.redraw_all();
            }
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // Every event of a window happens in it.
        let Some(window) = self.window_for(id) else { return };
        self.enter_window(window);
        let why = match &event {
            WindowEvent::Resized(_) => "the window resized",
            WindowEvent::ScaleFactorChanged { .. } => "the window's scale",
            WindowEvent::ThemeChanged(_) => "the system's appearance",
            WindowEvent::Focused(true) => "the window focused",
            WindowEvent::Focused(false) => "the window unfocused",
            WindowEvent::Occluded(_) => "the window shown again",
            WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_) => "a key",
            WindowEvent::CursorMoved { .. }
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. } => "the pointer",
            _ => "a window event",
        };
        self.turn(event_loop, why, |app| {
            app.window_event_in(event);
            // The pointer as a press, a move or a release left it: set only
            // when it changes.
            app.update_cursor();
        });
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // What's done between events is the focused window's: its focus
        // report, its input method (else the current one stays).
        if let Some(w) = self.workspace.focused_window() {
            self.enter_window(w);
        }
        self.turn(event_loop, "between events", |app| app.about_to_wait_in(event_loop));
    }
}

impl App {
    fn user_event_in(&mut self, event: UserEvent) {
        match event {
            UserEvent::Automation(request) => {
                let why = automation_reason(&request);
                self.noting(&why, |app| app.automation(request));
            }
            UserEvent::Paste { to, text } => self.pasted(to, text),
            UserEvent::Notification(heard) => self.heard_notification(heard),
            UserEvent::QuitAsked => self.quit_asked = true,
            UserEvent::IconFilePicked(draft, path) => self.icon_file_picked(draft, path),
            other => self.worker_event(other),
        }
    }

    fn icon_file_picked(&mut self, draft: u64, path: Option<std::path::PathBuf>) {
        if self.workspace.quick_actions.icon_chooser_draft == Some(draft) {
            self.workspace.quick_actions.icon_chooser_draft = None;
        }
        let Some(path) = path else { return };
        if self.workspace.quick_actions.draft.as_ref().is_none_or(|d| d.number != draft) {
            return;
        }
        self.workspace.quick_actions.pending_icon_draft = Some(draft);
        if let Err(why) = self.config.add_icon(path) {
            self.workspace.quick_actions.pending_icon_draft = None;
            self.workspace.on_action_icon_added(Err(why), Some(draft));
            self.redraw();
        }
    }

    fn worker_event(&mut self, event: UserEvent) {
        match event {
            UserEvent::Wake => self.take_notices(),
            UserEvent::Panel(window, reply) => self.panel_replied(window, reply),
            UserEvent::Extensions(installed) => {
                self.workspace.extensions = installed;
                self.workspace.refresh_jump();
            }
            // More of the installed fonts is known: rows drawn with boxes for now again.
            UserEvent::Fonts if self.provisional => self.redraw(),
            UserEvent::Fonts => {}
            UserEvent::Config(notice) => self.heard_config(notice),
            UserEvent::Mono(faces) => self.mono_loaded(faces),
            UserEvent::GatherUsage(round) => self.reporting.gather(round),
            _ => unreachable!("handled in user_event_in"),
        }
    }

    /// The modifiers held changed, as the OS says: the link's mark follows
    /// them.
    fn modifiers_changed(&mut self, m: &winit::event::Modifiers) {
        let s = m.state();
        self.modifiers.held = crate::model::keymap::Mods {
            ctrl: s.control_key(),
            shift: s.shift_key(),
            alt: s.alt_key(),
            logo: s.super_key(),
        };
        platform::modifier_sides(m, &mut self.modifiers);
        self.mark_link();
    }

    /// The pointer left the window: nothing is under it.
    fn pointer_left(&mut self) {
        let hovered = self.ui_mut().hover.take().is_some();
        let marked = self.ui_mut().link.take().is_some();
        let had_group = self.workspace.win().quick_group.as_ref().is_some_and(|g| !g.pinned);
        self.workspace.close_hover_group_menu();
        if hovered || marked || had_group {
            self.redraw();
        }
    }

    fn window_event_in(&mut self, event: WindowEvent) {
        match event {
            // Its close button.
            WindowEvent::CloseRequested => self.close_requested(),
            WindowEvent::Resized(size) => self.resized(size),
            WindowEvent::Moved(position) => {
                self.workspace.set_window(self.workspace.win().window, Some((position.x, position.y)));
                // Perhaps onto another display, of another refresh rate.
                self.measure_refresh();
            }
            WindowEvent::MouseWheel { delta, .. } if self.over_strip() => {
                self.forget_panel_input();
                // Over the strip, the wheel or trackpad scrolls it sideways,
                // either way the wheel turns.
                let along = |x: f32, y: f32| if x != 0.0 { x } else { y };
                let pixels = match delta {
                    winit::event::MouseScrollDelta::LineDelta(x, y) => -along(x, y) * 40.0,
                    winit::event::MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f64>(self.ui().scale);
                        -along(p.x as f32, p.y as f32)
                    }
                };
                self.workspace.win_mut().strip_scroll += pixels;
                self.redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => self.mouse_wheel(delta),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.ui_mut().scale = scale_factor;
                // The cell in device pixels, for programs that ask.
                self.workspace.set_screen_setup(self.screen_setup());
                self.redraw();
            }
            WindowEvent::ThemeChanged(theme) => self.system_appearance(Some(theme == winit::window::Theme::Dark)),
            WindowEvent::Focused(focused) => {
                self.ui_mut().focused = focused;
                self.workspace.win_mut().window_focused = focused;
                if focused {
                    // The window focused last.
                    self.workspace.layout.touch(self.ui_current);
                }
                self.note_shown();
                if !focused {
                    self.panel_blur();
                    // Close transient controls with the window's focus.
                    self.workspace.win_mut().pane_menu = None;
                    self.workspace.win_mut().dropdown = None;
                    // And a lifted tab or pane goes back.
                    self.cancel_drag();
                }
                if focused {
                    self.workspace.on_focus();
                    self.check_build();
                    // Settings edited where no notification reaches (a backstop).
                    self.config.reload();
                    self.active();
                }
                self.redraw();
            }
            WindowEvent::Occluded(occluded) => {
                self.ui_mut().occluded = occluded;
                self.note_shown();
                if occluded {
                    self.workspace.win_mut().panel.cancel_paste();
                } else {
                    self.redraw();
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers_changed(&m),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                if event.state == ElementState::Pressed
                    && let winit::keyboard::PhysicalKey::Code(code) = event.physical_key
                {
                    // Before reading the modifiers: this key may be one.
                    self.modifiers.pressed(input::vt_key(code));
                }
                // The locks as the platform has them now (winit's modifiers
                // don't carry them).
                if let Some(locks) = self.locks.as_mut() {
                    self.modifiers.locks = locks.now();
                }
                let press = input::from_winit(&event, self.modifiers.mods());
                self.key_from(Source::Native, press);
            }
            WindowEvent::Ime(ime) => self.ime_event(ime),
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f64>(self.ui().scale);
                self.pointer_move(p.x as f32, p.y as f32);
            }
            WindowEvent::CursorLeft { .. } => self.pointer_left(),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => yori_vt::MouseButton::Left,
                    MouseButton::Middle => yori_vt::MouseButton::Middle,
                    MouseButton::Right => yori_vt::MouseButton::Right,
                    _ => return,
                };
                // A Control-click on macOS is a right click, down and up.
                let pressed = state == ElementState::Pressed;
                let ctrl = self.platform == Platform::Mac && self.modifiers.held.ctrl;
                let button = match button {
                    yori_vt::MouseButton::Left if pressed && ctrl => {
                        self.ui_mut().ctrl_click = true;
                        yori_vt::MouseButton::Right
                    }
                    yori_vt::MouseButton::Left if !pressed && std::mem::take(&mut self.ui_mut().ctrl_click) => {
                        yori_vt::MouseButton::Right
                    }
                    other => other,
                };
                match state {
                    ElementState::Pressed => self.pointer_down_from(Source::Native, button, self.modifiers.held.shift),
                    ElementState::Released => self.pointer_up(button),
                }
            }
            WindowEvent::RedrawRequested => {
                // Given: drawn now, or nothing while hidden. One the app
                // didn't ask for is the display server's: the window
                // uncovered or shown (X11's Expose), which no other event says.
                if !std::mem::take(&mut self.ui_mut().frame_asked) {
                    self.because("the display server (exposed)");
                }
                if !self.ui().occluded {
                    // Exposed again after being minimised: shown again.
                    if !self.workspace.win().window_shown {
                        self.note_shown();
                    }
                    self.frame();
                }
            }
            _ => {}
        }
    }

    fn ime_event(&mut self, ime: Ime) {
        match ime {
            Ime::Preedit(text, _) => self.ime(Source::Native, ImeEvent::Preedit(text)),
            Ime::Commit(text) => self.ime(Source::Native, ImeEvent::Commit(text)),
            Ime::Disabled => self.ime_disabled(),
            Ime::Enabled => {}
        }
    }

    /// Handle vertical and horizontal wheel/trackpad scrolling over panes.
    fn mouse_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        let (cols, rows) = self.wheel_delta(delta);
        let (x, y) = self.ui().pointer;
        let shift = self.modifiers.held.shift;
        let h_cols = if cols != 0 {
            cols
        } else if shift {
            rows
        } else {
            0
        };
        let v_rows = if shift && cols == 0 { 0 } else { rows };
        if h_cols != 0 && self.scroll_viewer_horizontal(x, y, h_cols) {
            return;
        }
        if v_rows != 0 {
            self.scroll_at(x, y, v_rows);
        }
    }

    fn wheel_delta(&mut self, delta: winit::event::MouseScrollDelta) -> (isize, isize) {
        match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => {
                // Fractions of a notch add up, never each rounded.
                self.ui_mut().scroll_rows -= y * 3.0;
                let rows = self.ui().scroll_rows.trunc();
                self.ui_mut().scroll_rows -= rows;
                ((-x * 4.0).round() as isize, rows as isize)
            }
            winit::event::MouseScrollDelta::PixelDelta(p) => {
                let logical = p.to_logical::<f64>(self.ui_mut().scale);
                self.ui_mut().scroll_pixels -= logical.y as f32;
                let rows = (self.ui().scroll_pixels / self.cell.1).trunc();
                self.ui_mut().scroll_pixels -= rows * self.cell.1;
                ((-logical.x as f32 / self.cell.0.max(1.0)).round() as isize, rows as isize)
            }
        }
    }

    /// The current window is now `size`: its surface, the model's window
    /// and the frame follow.
    pub(super) fn resized(&mut self, size: winit::dpi::PhysicalSize<u32>) {
        let cur = self.ui_current;
        if let (Some(s), Some(gpu)) = (self.wins.get_mut(&cur).and_then(|u| u.surface.as_mut()), &self.gpu) {
            s.config.width = size.width.max(1);
            s.config.height = size.height.max(1);
            s.surface.configure(&gpu.device, &s.config);
        }
        let logical = size.to_logical::<f64>(self.ui().scale);
        self.workspace.set_window((logical.width as f32, logical.height as f32), None);
        // Going into full screen takes macOS's window buttons off the
        // window (`None` then), and coming out brings them back.
        if let Some(s) = &self.ui().surface {
            self.workspace.win_mut().window_buttons = platform::window_buttons(&s.window);
        }
        self.measure();
        self.note_shown();
        // Resizing draws at once: no frame shows the old size stretched.
        if let Some(s) = &self.ui().surface {
            s.window.request_redraw();
            self.ui_mut().frame_asked = true;
            self.because("the window resized");
        }
    }
}

fn automation_reason(request: &crate::automation::Request) -> String {
    match (request.body["cmd"].as_str(), request.body["command"].as_str()) {
        (Some("do"), Some(command)) => format!("automation: do {command}"),
        (Some(cmd), _) => format!("automation: {cmd}"),
        _ => "automation".to_string(),
    }
}
