//! Dedicated native review window lifecycle and event dispatch (M10e B3/B4).
//!
//! Each review owns its own OS window created with `with_ime_allowed(true)` and
//! a lifetime-safe `WindowId` that never aliases ordinary terminal windows or
//! closed reviews. Its events never fall through to ordinary terminal dispatch.

use super::super::scene::{Scene, Target};
use super::super::surface::Surface;
use super::super::{App, input, platform};
use crate::model::handover::ownership::ReviewId;
use crate::model::layout::Rect;
use crate::model::workspace::Workspace;
use std::collections::HashMap;
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId as WinitId;

#[derive(Default)]
pub(in crate::ui) struct ReviewWindows {
    pub(super) by_review: HashMap<ReviewId, ReviewWindow>,
    pub(super) by_winit: HashMap<WinitId, ReviewId>,
    pub(super) focus_asked: Option<ReviewId>,
}

impl ReviewWindows {
    pub(in crate::ui) fn review_for(&self, id: WinitId) -> Option<ReviewId> {
        self.by_winit.get(&id).copied()
    }

    pub(in crate::ui) fn contains(&self, review: ReviewId) -> bool {
        self.by_review.contains_key(&review)
    }

    pub(in crate::ui) fn focused(&self, review: ReviewId) -> bool {
        self.by_review.get(&review).is_some_and(|win| win.focused)
    }

    pub(in crate::ui) fn os_windows(&self) -> impl Iterator<Item = &std::sync::Arc<winit::window::Window>> {
        self.by_review.values().map(|win| &win.surface.window)
    }

    pub(super) fn get(&self, review: ReviewId) -> Option<&ReviewWindow> {
        self.by_review.get(&review)
    }

    pub(super) fn get_mut(&mut self, review: ReviewId) -> Option<&mut ReviewWindow> {
        self.by_review.get_mut(&review)
    }
}

pub(super) struct ReviewWindow {
    pub(super) surface: Surface,
    pub(super) scene: Scene,
    pub(super) size: (f32, f32),
    pub(super) scale: f64,
    pub(super) pointer: (f32, f32),
    pub(super) hover: Option<Target>,
    pub(super) focused: bool,
    pub(super) occluded: bool,
    pub(super) composing: bool,
    pub(super) selecting: bool,
    pub(super) scroll: super::EditorScroll,
    pub(super) wheel: crate::ui::wheel::Wheel,
    pub(super) ime_area: Option<Rect>,
    pub(super) drawn: u64,
}

impl App {
    /// Open dedicated review windows for active handover drafts, close those
    /// whose draft or source window is gone, and redraw stale review scenes.
    pub(in crate::ui) fn sync_review_windows(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() || self.quitting {
            return;
        }
        let wanted = active_reviews(&self.workspace);
        self.close_stale_reviews(&wanted);
        for (review, shown) in wanted {
            self.ensure_review_window(event_loop, review, shown);
        }
        self.redraw_stale_reviews();
    }

    fn close_stale_reviews(&mut self, wanted: &[(ReviewId, bool)]) {
        let gone: Vec<ReviewId> =
            self.reviews.by_review.keys().copied().filter(|id| !wanted.iter().any(|(r, _)| r == id)).collect();
        for review in gone {
            if let Some(win) = self.reviews.by_review.remove(&review) {
                self.reviews.by_winit.remove(&win.surface.window.id());
            }
        }
    }

    fn ensure_review_window(&mut self, event_loop: &ActiveEventLoop, review: ReviewId, shown: bool) {
        if self.reviews.contains(review) {
            if shown && self.reviews.focus_asked.take() == Some(review) {
                self.raise_review_os_window(review);
            }
            return;
        }
        match self.open_review_window(event_loop) {
            Ok(win) => {
                let winit_id = win.surface.window.id();
                win.surface.window.request_redraw();
                self.reviews.by_winit.insert(winit_id, review);
                self.reviews.by_review.insert(review, win);
            }
            Err(why) => {
                self.workspace.with_handover_window(review, |workspace| workspace.close_handover());
                self.workspace.say_in(review.window(), crate::language::Said::AsSent(why));
                self.workspace.version += 1;
                self.redraw_in(review.window());
            }
        }
    }

    pub(in crate::ui) fn focus_review_window(&mut self, review: ReviewId) {
        if let Some(draft) = self.workspace.handover_draft_mut(review) {
            draft.shown = true;
            self.workspace.version += 1;
        }
        self.reviews.focus_asked = Some(review);
        self.raise_review_os_window(review);
        self.redraw_review(review);
    }

    pub(in crate::ui) fn raise_source_window(&mut self, review: ReviewId) {
        if let Some(ui) = self.wins.get(&review.window())
            && let Some(surface) = &ui.surface
        {
            surface.window.set_minimized(false);
            if !self.background {
                surface.window.focus_window();
            }
        }
    }

    pub(in crate::ui) fn redraw_review(&mut self, review: ReviewId) {
        if let Some(win) = self.reviews.get(review)
            && !win.occluded
        {
            win.surface.window.request_redraw();
        }
    }

    pub(in crate::ui) fn redraw_all_reviews(&mut self) {
        for win in self.reviews.by_review.values().filter(|win| !win.occluded) {
            win.surface.window.request_redraw();
        }
    }

    pub(in crate::ui) fn redraw_stale_reviews(&mut self) {
        let version = self.workspace.version;
        for win in self.reviews.by_review.values().filter(|win| !win.occluded) {
            if win.drawn < version {
                win.surface.window.request_redraw();
            }
        }
    }

    /// Dispatch a native winit event belonging to a dedicated review window.
    /// Never routes into ordinary terminal windows or `Workspace::type_bytes`.
    pub(in crate::ui) fn review_window_event(&mut self, review: ReviewId, event: WindowEvent) {
        if !self.reviews.contains(review) || self.workspace.handover_draft(review).is_none() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => self.close_review(review),
            WindowEvent::Resized(size) => self.review_resized(review, size),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => self.review_scaled(review, scale_factor),
            WindowEvent::ThemeChanged(theme) => self.system_appearance(Some(theme == winit::window::Theme::Dark)),
            WindowEvent::Focused(focused) => self.review_focused(review, focused),
            WindowEvent::Occluded(occluded) => self.review_occluded(review, occluded),
            WindowEvent::RedrawRequested => self.draw_review_window(review),
            other => self.review_input_event(review, other),
        }
    }

    fn review_occluded(&mut self, review: ReviewId, occluded: bool) {
        if let Some(win) = self.reviews.get_mut(review) {
            win.occluded = occluded;
            if !occluded {
                win.surface.window.request_redraw();
            }
        }
    }

    fn review_input_event(&mut self, review: ReviewId, event: WindowEvent) {
        match event {
            WindowEvent::ModifiersChanged(m) => self.modifiers_changed_for_review(&m),
            WindowEvent::CursorMoved { position, .. } => self.review_pointer_move(review, position),
            WindowEvent::CursorLeft { .. } => self.review_pointer_left(review),
            WindowEvent::MouseWheel { delta, .. } => self.review_mouse_wheel(review, delta),
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                self.review_mouse_pressed(review, button);
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                if let Some(win) = self.reviews.get_mut(review) {
                    win.selecting = false;
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => self.review_keyboard_input(review, &event),
            WindowEvent::Ime(ime) => self.review_native_ime(review, ime),
            _ => {}
        }
    }

    fn review_mouse_wheel(&mut self, review: ReviewId, delta: winit::event::MouseScrollDelta) {
        let cell = self.personal_cell();
        let Some(win) = self.reviews.get_mut(review) else { return };
        let delta = win.wheel.convert(delta, win.scale, cell, None);
        let (h_cols, v_rows) = wheel_axes(delta, self.modifiers.held.shift);
        if h_cols == 0 && v_rows == 0 {
            return;
        }
        let lines = self.workspace.handover_draft(review).map_or(1, |d| d.editor.line_count());
        let cell_width = cell.0;
        let max_top = lines.saturating_sub(win.scroll.rows.max(1));
        let next_top = (win.scroll.top as isize + v_rows).clamp(0, max_top as isize) as usize;
        let next_left = (win.scroll.left + h_cols as f32 * cell_width).max(0.0);
        if next_top != win.scroll.top || (next_left - win.scroll.left).abs() > f32::EPSILON || win.scroll.follow {
            win.scroll.top = next_top;
            win.scroll.left = next_left;
            win.scroll.follow = false;
            self.redraw_review(review);
        }
    }

    fn review_keyboard_input(&mut self, review: ReviewId, event: &winit::event::KeyEvent) {
        if event.state == ElementState::Pressed
            && let winit::keyboard::PhysicalKey::Code(code) = event.physical_key
        {
            self.modifiers.pressed(input::vt_key(code));
        }
        if let Some(locks) = self.locks.as_mut() {
            self.modifiers.locks = locks.now();
        }
        let press = input::from_winit(event, self.modifiers.mods());
        self.review_key(review, &press);
    }

    fn review_scaled(&mut self, review: ReviewId, scale_factor: f64) {
        if let Some(win) = self.reviews.get_mut(review) {
            win.scale = scale_factor;
        }
        self.redraw_review(review);
    }

    fn review_pointer_left(&mut self, review: ReviewId) {
        if let Some(win) = self.reviews.get_mut(review)
            && win.hover.take().is_some()
        {
            win.surface.window.request_redraw();
        }
    }

    pub(in crate::ui) fn review_scene_mut(&mut self, review: ReviewId) -> Option<&Scene> {
        self.rebuild_review_scene(review);
        self.reviews.get(review).map(|win| &win.scene)
    }

    pub(in crate::ui) fn active_shown_review(&self) -> Option<ReviewId> {
        let draft = self.workspace.win().handover.as_ref()?;
        (draft.shown && self.reviews.contains(draft.review_id())).then(|| draft.review_id())
    }

    fn raise_review_os_window(&self, review: ReviewId) {
        if let Some(win) = self.reviews.get(review) {
            win.surface.window.set_minimized(false);
            if !self.background {
                win.surface.window.focus_window();
            }
        }
    }

    pub(in crate::ui) fn review_focused(&mut self, review: ReviewId, focused: bool) {
        let mut had_composition = false;
        if let Some(win) = self.reviews.get_mut(review) {
            win.focused = focused;
            if !focused {
                win.selecting = false;
                had_composition = std::mem::take(&mut win.composing);
            }
        }
        if !focused
            && let Some(draft) = self.workspace.handover_draft_mut(review)
            && draft.editor.marked.take().is_some()
        {
            had_composition = true;
            self.workspace.version += 1;
        }
        if !focused && had_composition {
            self.reset_review_ime(review);
        }
        self.redraw_review(review);
    }

    pub(in crate::ui) fn reset_review_ime(&mut self, review: ReviewId) {
        if let Some(win) = self.reviews.get_mut(review) {
            win.composing = false;
            win.surface.window.set_ime_allowed(false);
            win.surface.window.set_ime_allowed(true);
        }
    }

    fn modifiers_changed_for_review(&mut self, m: &winit::event::Modifiers) {
        let s = m.state();
        self.modifiers.held = crate::model::keymap::Mods {
            ctrl: s.control_key(),
            shift: s.shift_key(),
            alt: s.alt_key(),
            logo: s.super_key(),
        };
        platform::modifier_sides(m, &mut self.modifiers);
    }

    fn review_pointer_move(&mut self, review: ReviewId, position: winit::dpi::PhysicalPosition<f64>) {
        let Some(win) = self.reviews.get_mut(review) else { return };
        let logical = position.to_logical::<f64>(win.scale);
        win.pointer = (logical.x as f32, logical.y as f32);
        let hit = win.scene.hit(win.pointer.0, win.pointer.1).map(|h| h.target.clone());
        let selecting = win.selecting;
        let hover_changed = win.hover != hit;
        if hover_changed {
            win.hover = hit.clone();
        }
        let mut dragged = false;
        if selecting
            && let Some(Target::Handover(crate::model::handover::Hit::EditorPosition { line, column })) = hit
            && let Some(draft) = self.workspace.handover_draft_mut(review)
        {
            draft.editor.drag_to(line, column);
            self.workspace.version += 1;
            dragged = true;
        }
        if hover_changed || dragged {
            self.redraw_review(review);
        }
    }

    fn review_mouse_pressed(&mut self, review: ReviewId, button: MouseButton) {
        let button = match button {
            MouseButton::Left => yori_vt::MouseButton::Left,
            MouseButton::Middle => yori_vt::MouseButton::Middle,
            MouseButton::Right => yori_vt::MouseButton::Right,
            _ => return,
        };
        let target = self
            .reviews
            .get(review)
            .and_then(|win| win.scene.hit(win.pointer.0, win.pointer.1))
            .map(|h| h.target.clone());
        if let Some(target) = target {
            self.review_click(review, &target, button);
        }
    }

    fn review_native_ime(&mut self, review: ReviewId, ime: Ime) {
        match ime {
            Ime::Preedit(text, _) => self.review_ime(review, super::super::ime::ImeEvent::Preedit(text)),
            Ime::Commit(text) => self.review_ime(review, super::super::ime::ImeEvent::Commit(text)),
            Ime::Disabled => {
                if let Some(win) = self.reviews.get_mut(review) {
                    win.composing = false;
                }
                if let Some(draft) = self.workspace.handover_draft_mut(review)
                    && draft.editor.marked.take().is_some()
                {
                    self.workspace.version += 1;
                }
                self.redraw_review(review);
            }
            Ime::Enabled => {}
        }
    }
}

fn wheel_axes((cols, rows): (isize, isize), shift: bool) -> (isize, isize) {
    if cols != 0 {
        (cols, rows)
    } else if shift {
        (rows, 0)
    } else {
        (0, rows)
    }
}

fn active_reviews(workspace: &Workspace) -> Vec<(ReviewId, bool)> {
    workspace
        .layout
        .windows()
        .iter()
        .filter_map(|window| workspace.view_of(*window)?.handover.as_ref())
        .map(|draft| (draft.review_id(), draft.shown))
        .collect()
}
