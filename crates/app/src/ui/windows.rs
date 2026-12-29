//! The app's windows: one OS window for each of the
//! model's ([`crate::model::layout::Layout::windows`]), up to 8.
//!
//! Each window's own is a [`WinUi`] in [`App::wins`], keyed by its id:
//! what draws in it (its surface, its last scene, its frames' pacing) and
//! what the pointer and keyboard do in it (a drag, what is hovered, its
//! focus, its input method). Nothing of one window is another's. The
//! window acted in is only an id, set to the window each event came from
//! ([`App::enter_window`], the model's with it); moving it copies or closes
//! nothing. A frame is asked of the windows a change shows in: output in a
//! pane of the window showing it, a key or click of the window it was in,
//! a machine's, a session's or a setting's change of every window.
//! [`App::sync_windows`] opens an OS window for each window the model
//! opened, closes the ones it closed, and brings forward the one it asked
//! for.

use super::*;
use crate::language::Theirs;
use crate::language::messages::refusals;
use crate::model::layout::WindowId as Win;

/// What each window has of the app's own, in
/// [`App::wins`]: what draws in it, and what the pointer and keyboard do in
/// it.
pub(super) struct WinUi {
    pub(super) native: super::window_kind::Native,
    #[cfg(feature = "harness")]
    pub(super) picture_frames: super::surface::PictureFrames,
    pub(super) dressing: super::dressed::Dressing,
    pub(super) surface: Option<Surface>,
    pub(super) scene: Scene,
    pub(super) scale: f64,
    pub(super) pointer: (f32, f32),
    pub(super) drag: Option<Drag>,
    pub(super) last_click: Option<super::pointer_down::Click>,
    pub(super) hover: Option<Target>,
    /// The node of the window what the pointer is over is in.
    pub(super) hover_in: Option<crate::model::blocks::NodeId>,
    pub(super) focused: bool,
    pub(super) occluded: bool,
    /// Whether the window takes input methods now: only while the focused
    /// pane drives. `None` until the window opens.
    pub(super) ime_allowed: Option<bool>,
    pub(super) panel_composition: panel::Compositions,
    /// The cursor cell last given the input method (its candidate window).
    pub(super) ime_area: Option<crate::model::layout::Rect>,
    /// The last click in a pane: when, where, and how many in a row.
    pub(super) clicks: Option<(Instant, PaneId, (u16, u16), u8)>,
    /// The viewer's find field or a group's name, while it's open.
    pub(super) field: Option<Field>,
    /// What a dragged pin is over, and would join.
    pub(super) pin_over: Option<yori_client::PinItem>,
    /// Where a pin or group dragged would go between rows: its line.
    pub(super) pin_line: Option<crate::model::layout::Rect>,
    /// The sidebar folder currently highlighted for a sidebar entry drag.
    pub(super) entry_drop: Option<super::sidebar_drop::DropFolder>,
    /// The sidebar folder currently highlighted for an OS file drag hover.
    pub(super) os_drop: Option<super::sidebar_drop::DropFolder>,
    /// Files dragged from the OS are over the window.
    pub(super) os_over: bool,
    /// What was dropped from the OS in this turn of events.
    pub(super) os_dropped: Option<super::sidebar_drop::OsDrop>,
    /// A Control-click on macOS is held: it went down as a right click,
    /// and comes up as one.
    pub(super) ctrl_click: bool,
    pub(super) wheel: super::wheel::Wheel,
    pub(super) frame_due: Option<Instant>,
    pub(super) last_frame: Option<Instant>,
    /// The pane the mouse encoder last reported for.
    pub(super) mouse_pane: Option<PaneId>,
    /// The title the current window was last given.
    pub(super) title: String,
    /// The model's version this window last drew: it
    /// draws again of itself once the model is newer.
    pub(super) drawn: u64,
    pub(super) presented_layout: u64,
    /// A frame has been asked of the window and not drawn yet.
    pub(super) frame_asked: bool,
    /// The pointer it was last given.
    pub(super) cursor: Option<CursorIcon>,
    /// The pane a lifted pane would be dropped on, and where.
    pub(super) pane_onto: Option<(PaneId, crate::model::workspace::Side)>,
    /// A tab being dragged from this window: out of the strip, over
    /// another window (`dragout.rs`).
    pub(super) drag_out: Option<super::dragout::DragOut>,
    /// Another window's tab dragged over this one, where.
    pub(super) foreign: Option<(TabId, f32, f32)>,
    /// The link marked under the pointer.
    pub(super) link: Option<crate::model::link::Link>,
}

impl Default for WinUi {
    fn default() -> WinUi {
        WinUi {
            native: Default::default(),
            surface: None,
            scene: Scene::default(),
            #[cfg(feature = "harness")]
            picture_frames: Default::default(),
            dressing: Default::default(),
            scale: 1.0,
            pointer: (-1.0, -1.0),
            drag: None,
            last_click: None,
            hover: None,
            hover_in: None,
            focused: false,
            occluded: false,
            ime_allowed: None,
            panel_composition: Default::default(),
            ime_area: None,
            clicks: None,
            field: None,
            pin_over: None,
            pin_line: None,
            entry_drop: None,
            os_drop: None,
            os_over: false,
            os_dropped: None,
            ctrl_click: false,
            wheel: Default::default(),
            frame_due: None,
            last_frame: None,
            mouse_pane: None,
            title: String::new(),
            drawn: 0,
            presented_layout: 0,
            frame_asked: false,
            cursor: None,
            pane_onto: None,
            drag_out: None,
            foreign: None,
            link: None,
        }
    }
}

impl App {
    /// The window the person acts in now: the one the event being handled
    /// came from.
    pub(super) fn ui(&self) -> &WinUi {
        static GONE: std::sync::OnceLock<WinUi> = std::sync::OnceLock::new();
        self.wins.get(&self.ui_current).unwrap_or_else(|| GONE.get_or_init(WinUi::default))
    }

    /// The window the person acts in now, to change.
    pub(super) fn ui_mut(&mut self) -> &mut WinUi {
        self.wins.entry(self.ui_current).or_default()
    }

    /// Act in window `window` from now on, the model with it: only which
    /// window is meant changes.
    pub(super) fn enter_window(&mut self, window: Win) {
        if self.wins.contains_key(&window) && self.workspace.enter(window) {
            self.ui_current = window;
        }
    }

    /// The model acts in another window now (a window closed, a tab gone
    /// to elsewhere): the app acts there too.
    pub(super) fn follow_model(&mut self) {
        let now = self.workspace.layout.current();
        if self.wins.contains_key(&now) {
            self.ui_current = now;
        }
    }

    /// The model's window an OS window is.
    pub(super) fn window_for(&self, id: winit::window::WindowId) -> Option<Win> {
        self.winit_ids.get(&id).copied()
    }

    /// Every OS window (ordinary workspace windows and dedicated review windows).
    pub(super) fn os_windows(&self) -> impl Iterator<Item = &Arc<Window>> {
        self.wins.values().filter_map(|w| w.surface.as_ref()).map(|s| &s.window).chain(self.reviews.os_windows())
    }

    /// Ask window `window` for a frame: now, or once a display refresh has
    /// passed since its last.
    pub(super) fn redraw_in(&mut self, window: Win) {
        self.asks += 1;
        let refresh = self.refresh;
        let Some(ui) = self.wins.get_mut(&window) else { return };
        let Some(s) = &ui.surface else { return };
        match ui.last_frame {
            Some(last) if last.elapsed() < refresh => {
                let at = last + refresh;
                if ui.frame_due.is_none_or(|due| due > at) {
                    ui.frame_due = Some(at);
                }
            }
            _ => {
                s.window.request_redraw();
                ui.frame_asked = true;
            }
        }
    }

    /// Ask window `window` for a frame now, whatever the pacing (a
    /// keypress's echo there).
    pub(super) fn redraw_now_in(&mut self, window: Win) {
        self.asks += 1;
        if let Some(ui) = self.wins.get_mut(&window) {
            ui.frame_due = None;
            if let Some(s) = &ui.surface {
                s.window.request_redraw();
                ui.frame_asked = true;
            }
        }
    }

    /// Ask every window for a frame: what changed shows in each (a
    /// machine's state, an agent's, a setting).
    pub(super) fn redraw_all(&mut self) {
        for w in self.wins.keys().copied().collect::<Vec<_>>() {
            self.redraw_in(w);
        }
        self.redraw_all_reviews();
    }

    /// The windows whose frames are due by now get them; when the next is
    /// due (each window paces its own frames).
    pub(super) fn frames_due(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        for ui in self.wins.values_mut() {
            match ui.frame_due {
                Some(t) if t <= now => {
                    ui.frame_due = None;
                    if let Some(s) = &ui.surface {
                        s.window.request_redraw();
                        ui.frame_asked = true;
                    }
                }
                Some(t) => next = Some(next.map_or(t, |n| n.min(t))),
                None => {}
            }
        }
        next
    }

    /// Each window keeps itself up to date: one that drew
    /// an older model than there is now asks for a frame of its own, so a
    /// change made in one window (a tab moved out of it, a tab closed, a
    /// session started) shows in every window it touches.
    pub(super) fn redraw_stale(&mut self) {
        let version = self.workspace.version;
        // A window nobody can see (covered, minimised) draws once it shows
        // again (`Occluded`), not before.
        let stale: Vec<Win> =
            self.wins.iter().filter(|(_, u)| u.drawn < version && !u.occluded).map(|(w, _)| *w).collect();
        for w in stale {
            self.redraw_in(w);
        }
    }

    /// Bring the OS windows in line with the model's: one opened for each
    /// window it opened, the ones it closed gone, the one it asked for
    /// forward, each titled by the tab it shows.
    pub(super) fn sync_windows(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() || self.quitting {
            return;
        }
        let raise = self.workspace.take_raise();
        let open: Vec<Win> = self.workspace.layout.windows().to_vec();
        self.close_gone_windows(&open);
        // Opened by the model: each window's own OS window.
        for w in open {
            if self.wins.get(&w).is_some_and(|u| u.surface.is_some()) {
                self.sync_window_kind(event_loop, w);
                continue;
            }
            if let Err(why) = self.open_os_window(event_loop, w) {
                eprintln!("yori-app: {why}");
                self.workspace.say(refusals::window_not_opened(Theirs::error(why)));
            }
        }
        self.follow_model();
        if let Some(w) = raise {
            self.enter_window(w);
            if let Some(s) = &self.ui().surface {
                s.window.set_minimized(false);
                if !self.background {
                    s.window.focus_window();
                }
            }
        }
        self.retitle();
        self.redraw_stale();
        self.sync_review_windows(event_loop);
    }

    fn close_gone_windows(&mut self, open: &[Win]) {
        // Closed by the model: its OS window goes with what it had.
        let gone: Vec<Win> = self.wins.keys().copied().filter(|w| !open.contains(w)).collect();
        for w in gone {
            let Some(ui) = self.wins.remove(&w) else { continue };
            ui.dressing.window_closed(w);
            self.release_fonts();
            if let Some(gpu) = &mut self.gpu {
                gpu.forget_window(Some(w));
            }
            if let Some(s) = &ui.surface {
                self.winit_ids.remove(&s.window.id());
            }
            // A tab it was dragging goes with it: the window it was over
            // draws no gap for it any more.
            if let Some(over) = ui.drag_out.and_then(|d| d.over)
                && let Some(o) = self.wins.get_mut(&over)
            {
                o.foreign = None;
                if let Some(s) = &o.surface {
                    s.window.request_redraw();
                    o.frame_asked = true;
                    self.asks += 1;
                }
            }
        }
    }

    /// Each window's title, for the Dock's list, Mission Control and
    /// taskbars, is its selected tab's.
    fn retitle(&mut self) {
        // Only when something changed: a wake with nothing new is cheap.
        if self.titled == Some(self.workspace.version) {
            return;
        }
        self.titled = Some(self.workspace.version);
        let titles: Vec<(Win, String)> = self
            .wins
            .keys()
            .map(|w| {
                let t = self.workspace.layout.active_in(*w);
                let t = t.map(|t| self.workspace.languages.show(&self.workspace.tab_title(t.id)).text().to_string());
                (*w, t.filter(|t| !t.is_empty()).unwrap_or_else(|| "Yori".into()))
            })
            .collect();
        for (w, t) in titles {
            if let Some(ui) = self.wins.get_mut(&w)
                && ui.title != t
                && let Some(s) = &ui.surface
            {
                s.window.set_title(&t);
                ui.title = t;
            }
        }
    }

    /// Open window `window`'s OS window, at its size and place. The window
    /// acted in stays the one it was.
    fn open_os_window(&mut self, event_loop: &ActiveEventLoop, window: Win) -> Result<(), String> {
        let back = self.ui_current;
        self.wins.entry(window).or_default();
        self.workspace.enter(window);
        self.ui_current = window;
        let result = self.create_surface(event_loop);
        if result.is_err() {
            // The model's window goes with it: nothing would show it.
            self.wins.remove(&window);
            if self.workspace.layout.windows().len() > 1 {
                self.workspace.layout.close_window(window);
                self.workspace.windows.remove(&window);
            }
        }
        if self.wins.contains_key(&back) {
            self.enter_window(back);
        } else {
            self.follow_model();
        }
        result
    }

    /// The current window's OS window was closed by the person (its close
    /// button): the last one quits; another closes with its
    /// tabs, asking first when a terminal would end.
    pub(super) fn close_requested(&mut self) {
        if self.workspace.layout.windows().len() < 2 {
            self.quit_asked = true;
            return;
        }
        if let Err(why) = self.workspace.close_window(None) {
            self.workspace.say(why);
        }
        self.redraw();
    }
}
