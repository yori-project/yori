//! Pointer, scroll, and host-event routing between `App` and embedded Browser panes.

use super::App;
use super::browser_host::BrowserHostEvent;
use super::pane_pointer::double_click;
use super::scene::Target;
use crate::model::browser::Hit;
use crate::model::browser::protocol::HostMsg;
use crate::model::layout::{PaneId, Rect};
use std::time::Instant;
use yori_vt::MouseButton;

pub(super) const EVENTFLAG_SHIFT_DOWN: u32 = 1 << 1;
pub(super) const EVENTFLAG_CONTROL_DOWN: u32 = 1 << 2;
pub(super) const EVENTFLAG_ALT_DOWN: u32 = 1 << 3;
pub(super) const EVENTFLAG_LEFT_MOUSE_BUTTON: u32 = 1 << 4;
pub(super) const EVENTFLAG_MIDDLE_MOUSE_BUTTON: u32 = 1 << 5;
pub(super) const EVENTFLAG_RIGHT_MOUSE_BUTTON: u32 = 1 << 6;
pub(super) const EVENTFLAG_COMMAND_DOWN: u32 = 1 << 7;

impl App {
    /// Handle an asynchronous event arriving from [`super::browser_host::BrowserHost`].
    pub(super) fn on_browser_host_event(&mut self, event: BrowserHostEvent) {
        match event {
            BrowserHostEvent::Notice(notice) => {
                self.workspace.on_browser_notice(notice);
                self.redraw();
            }
            BrowserHostEvent::Frame { id, width, height, bgra } => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.upload_surface(id, width, height, &bgra);
                }
                self.redraw();
            }
            BrowserHostEvent::Installed => {
                self.browser_host.on_installed();
                self.redraw();
            }
            BrowserHostEvent::Closed(id) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.remove_surface(id);
                }
            }
        }
    }

    /// Left-click on a Browser toolbar button, address bar, install button, or viewport.
    pub(super) fn press_browser(&mut self, hit: Hit, at: (f32, f32), _double: bool) {
        self.workspace.browser_click(hit);
        if let Hit::Viewport(pane) = hit {
            self.send_browser_mouse_down(pane, 0, at);
        }
        self.redraw();
    }

    /// Middle- or right-click inside a Browser viewport.
    pub(super) fn press_browser_button(&mut self, pane: PaneId, button: MouseButton, at: (f32, f32)) {
        self.workspace.browser_click(Hit::Viewport(pane));
        let btn = mouse_button_code(button);
        self.send_browser_mouse_down(pane, btn, at);
        self.redraw();
    }

    fn send_browser_mouse_down(&mut self, pane: PaneId, btn: u8, at: (f32, f32)) {
        let Some((id, vx, vy)) = self.browser_viewport_coords(pane, at) else { return };
        let clicks = if btn == 0 { self.next_browser_clicks(pane, at) } else { 1 };
        self.browser_pressed = Some((pane, btn));
        let mods = self.cef_pointer_modifiers();
        self.browser_host.send_msg(&HostMsg::Focus { id, focused: true });
        self.browser_host.send_msg(&HostMsg::MouseButton { id, x: vx, y: vy, button: btn, up: false, clicks, mods });
    }

    fn next_browser_clicks(&mut self, pane: PaneId, at: (f32, f32)) -> i32 {
        let now = Instant::now();
        let next = match self.browser_clicks {
            Some((prev, p, prev_at, count))
                if p == pane
                    && prev.elapsed() < double_click()
                    && (at.0 - prev_at.0).abs() <= 6.0
                    && (at.1 - prev_at.1).abs() <= 6.0 =>
            {
                (count % 3) + 1
            }
            _ => 1,
        };
        self.browser_clicks = Some((now, pane, at, next));
        next
    }

    /// Forward mouse button release to the Browser pane if one captured the press.
    pub(super) fn browser_pointer_up(&mut self, button: MouseButton) -> bool {
        let Some((pane, btn)) = self.browser_pressed.take() else { return false };
        if mouse_button_code(button) != btn {
            self.browser_pressed = Some((pane, btn));
            return false;
        }
        if let Some((id, vx, vy)) = self.browser_viewport_coords(pane, self.ui().pointer) {
            self.browser_host.send_msg(&HostMsg::MouseButton {
                id,
                x: vx,
                y: vy,
                button: btn,
                up: true,
                clicks: 1,
                mods: self.cef_pointer_modifiers(),
            });
        }
        true
    }

    /// Forward pointer hover/drag motion over a Browser viewport.
    pub(super) fn browser_pointer_move(&mut self, x: f32, y: f32) {
        let target_pane = self.browser_pressed.map(|(p, _)| p).or_else(|| {
            self.ui().scene.hit(x, y).and_then(|h| match h.target {
                Target::Browser(Hit::Viewport(p)) => Some(p),
                _ => None,
            })
        });
        let Some(pane) = target_pane else { return };
        if let Some((id, vx, vy)) = self.browser_viewport_coords(pane, (x, y)) {
            self.browser_host.send_msg(&HostMsg::MouseMove {
                id,
                x: vx,
                y: vy,
                mods: self.cef_pointer_modifiers(),
                leave: false,
            });
        }
    }

    /// Forward wheel scrolling when the pointer is over a Browser viewport.
    pub(super) fn browser_scroll_at(&mut self, x: f32, y: f32, rows: isize) -> bool {
        let pane = self.ui().scene.hits.iter().rev().find_map(|h| match h.target {
            Target::Browser(Hit::Viewport(p)) if h.rect.contains(x, y) => Some(p),
            _ => None,
        });
        let Some(pane) = pane else { return false };
        if let Some((id, vx, vy)) = self.browser_viewport_coords(pane, (x, y)) {
            self.browser_host.send_msg(&HostMsg::MouseWheel {
                id,
                x: vx,
                y: vy,
                dx: 0,
                dy: -(rows as i32) * 48,
                mods: self.cef_pointer_modifiers(),
            });
        }
        true
    }

    fn browser_viewport_coords(&self, pane: PaneId, at: (f32, f32)) -> Option<(u64, i32, i32)> {
        let id = self.workspace.browsers.panes.get(&pane)?.id.0;
        let rect: Rect =
            self.ui().scene.hits.iter().rev().find(|h| h.target == Target::Browser(Hit::Viewport(pane)))?.rect;
        let vx = (at.0 - rect.x).round().clamp(0.0, rect.w) as i32;
        let vy = (at.1 - rect.y).round().clamp(0.0, rect.h) as i32;
        Some((id, vx, vy))
    }

    fn cef_pointer_modifiers(&self) -> u32 {
        let m = &self.modifiers.held;
        let held_btn = self.browser_pressed.map(|(_, b)| b);
        pack_cef_modifiers(m.shift, m.ctrl, m.alt, m.logo, held_btn)
    }
}

fn mouse_button_code(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
        _ => 0,
    }
}

/// Pack keyboard and held mouse button states into a CEF `cef_event_flags_t` bitmask.
pub(super) fn pack_cef_modifiers(shift: bool, ctrl: bool, alt: bool, cmd: bool, held_button: Option<u8>) -> u32 {
    let mut bits = 0u32;
    if shift {
        bits |= EVENTFLAG_SHIFT_DOWN;
    }
    if ctrl {
        bits |= EVENTFLAG_CONTROL_DOWN;
    }
    if alt {
        bits |= EVENTFLAG_ALT_DOWN;
    }
    if cmd {
        bits |= EVENTFLAG_COMMAND_DOWN;
    }
    match held_button {
        Some(0) => bits |= EVENTFLAG_LEFT_MOUSE_BUTTON,
        Some(1) => bits |= EVENTFLAG_MIDDLE_MOUSE_BUTTON,
        Some(2) => bits |= EVENTFLAG_RIGHT_MOUSE_BUTTON,
        _ => {}
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_modifiers_include_held_mouse_button_flags_for_drag_selection() {
        assert_eq!(pack_cef_modifiers(false, false, false, false, Some(0)), EVENTFLAG_LEFT_MOUSE_BUTTON);
        assert_eq!(
            pack_cef_modifiers(true, false, false, true, Some(0)),
            EVENTFLAG_SHIFT_DOWN | EVENTFLAG_COMMAND_DOWN | EVENTFLAG_LEFT_MOUSE_BUTTON
        );
        assert_eq!(pack_cef_modifiers(false, false, false, false, Some(1)), EVENTFLAG_MIDDLE_MOUSE_BUTTON);
        assert_eq!(pack_cef_modifiers(false, false, false, false, Some(2)), EVENTFLAG_RIGHT_MOUSE_BUTTON);
        assert_eq!(pack_cef_modifiers(false, false, false, false, None), 0);
    }
}
