//! Pointer, scroll, and host-event routing between `App` and embedded Browser panes.

use super::App;
use super::browser_host::BrowserHostEvent;
use super::pane_pointer::double_click;
use super::scene::Target;
use crate::model::browser::Hit;
use crate::model::browser::protocol::HostMsg;
use crate::model::browser::state::BrowserNotice;
use crate::model::layout::{PaneId, Rect};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;
use yori_vt::{Key, MouseButton};

pub(super) const EVENTFLAG_SHIFT_DOWN: u32 = 1 << 1;
pub(super) const EVENTFLAG_CONTROL_DOWN: u32 = 1 << 2;
pub(super) const EVENTFLAG_ALT_DOWN: u32 = 1 << 3;
pub(super) const EVENTFLAG_LEFT_MOUSE_BUTTON: u32 = 1 << 4;
pub(super) const EVENTFLAG_MIDDLE_MOUSE_BUTTON: u32 = 1 << 5;
pub(super) const EVENTFLAG_RIGHT_MOUSE_BUTTON: u32 = 1 << 6;
pub(super) const EVENTFLAG_COMMAND_DOWN: u32 = 1 << 7;

/// Key-down parameters remembered so key-up or focus loss sends a matching release.
#[derive(Clone, Copy)]
pub(super) struct HeldBrowserKey {
    pub(super) id: u64,
    pub(super) key_code: i32,
    pub(super) native_key_code: i32,
    pub(super) char_code: u32,
    pub(super) unmodified_char: u32,
}

/// Pointer press, hover, focus, held-key, and multi-click state for embedded Browser viewports.
#[derive(Default)]
pub(super) struct BrowserPointerState {
    pressed: BTreeMap<(PaneId, u8), i32>,
    hovered: Option<PaneId>,
    pub(super) focused_browser: Option<(PaneId, u64)>,
    pub(super) held_keys: HashMap<(PaneId, Key), HeldBrowserKey>,
    clicks: Option<(Instant, PaneId, (f32, f32), i32)>,
}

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
            BrowserHostEvent::InstallFailed(err) => {
                self.browser_host.on_install_failed();
                self.workspace
                    .on_browser_notice(BrowserNotice::Runtime(crate::model::browser::RuntimeStatus::Failed(err)));
                self.redraw();
            }
            BrowserHostEvent::Closed(id) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.remove_surface(id);
                }
            }
            BrowserHostEvent::HelperExited { is_agent } => self.on_browser_helper_exited(is_agent),
        }
    }

    fn on_browser_helper_exited(&mut self, is_agent: bool) {
        self.browser_host.on_helper_exited(is_agent);
        let dead: Vec<(PaneId, Vec<u64>)> = self
            .workspace
            .browsers
            .panes
            .iter()
            .filter(|(_, b)| b.uses_agent_helper() == is_agent)
            .map(|(pane, b)| (*pane, b.tabs.iter().map(|t| t.id.0).collect()))
            .collect();
        for (pane, ids) in dead {
            if let Some(gpu) = self.gpu.as_mut() {
                for id in ids {
                    gpu.remove_surface(id);
                }
            }
            self.browser_pointer.pressed.retain(|(p, _), _| *p != pane);
            self.browser_pointer.held_keys.retain(|(p, _), _| *p != pane);
            if self.browser_pointer.focused_browser.is_some_and(|(p, _)| p == pane) {
                self.browser_pointer.focused_browser = None;
            }
        }
        self.workspace.on_browser_notice(BrowserNotice::HelperExited { is_agent });
        self.redraw();
    }

    /// Left-click on a Browser toolbar button, address bar, install button, or viewport.
    pub(super) fn press_browser(&mut self, hit: Hit, at: (f32, f32), _double: bool) {
        self.workspace.browser_click(hit);
        if let Hit::Viewport(pane) = hit {
            self.send_browser_mouse_down(pane, 0, at);
        } else {
            self.release_browser_inputs();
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

    /// Ensure CEF focuses `(pane, id)` (releasing any previously focused browser tab first).
    pub(super) fn focus_browser_pane(&mut self, pane: PaneId, id: u64) {
        if self.browser_pointer.focused_browser == Some((pane, id)) {
            return;
        }
        self.release_browser_inputs();
        self.browser_pointer.focused_browser = Some((pane, id));
        self.browser_host.send_msg(&HostMsg::Focus { id, focused: true });
    }

    /// Release all held keys/buttons and blur the active browser viewport on focus loss.
    pub(super) fn release_browser_inputs(&mut self) {
        let held_keys: Vec<HeldBrowserKey> = self.browser_pointer.held_keys.drain().map(|(_, k)| k).collect();
        for k in held_keys {
            self.browser_host.send_msg(&HostMsg::Key {
                id: k.id,
                kind: "up".into(),
                key_code: k.key_code,
                native_key_code: k.native_key_code,
                char_code: k.char_code,
                unmodified_char: k.unmodified_char,
                mods: 0,
            });
        }
        let pressed: Vec<((PaneId, u8), i32)> = std::mem::take(&mut self.browser_pointer.pressed).into_iter().collect();
        let at = self.ui().pointer;
        for ((pane, btn), clicks) in pressed {
            if let Some((id, vx, vy)) = self.browser_viewport_coords(pane, at) {
                self.browser_host.send_msg(&HostMsg::MouseButton {
                    id,
                    x: vx,
                    y: vy,
                    button: btn,
                    up: true,
                    clicks,
                    mods: 0,
                });
            }
        }
        if let Some((_, id)) = self.browser_pointer.focused_browser.take() {
            self.browser_host.send_msg(&HostMsg::Focus { id, focused: false });
        }
    }

    /// Notify the currently hovered Browser viewport when the cursor leaves the OS window.
    pub(super) fn browser_pointer_leave(&mut self) {
        if let Some(prev) = self.browser_pointer.hovered.take()
            && let Some(id) = self.workspace.browsers.panes.get(&prev).map(|b| b.active_id().0)
        {
            self.browser_host.send_msg(&HostMsg::MouseMove { id, x: -1, y: -1, mods: 0, leave: true });
        }
    }

    fn send_browser_mouse_down(&mut self, pane: PaneId, btn: u8, at: (f32, f32)) {
        let Some((id, vx, vy)) = self.browser_viewport_coords(pane, at) else { return };
        let clicks = if btn == 0 { self.next_browser_clicks(pane, at) } else { 1 };
        self.focus_browser_pane(pane, id);
        let pre_mods = self.cef_pointer_modifiers();
        self.browser_pointer.hovered = Some(pane);
        self.browser_pointer.pressed.insert((pane, btn), clicks);
        let mods = self.cef_pointer_modifiers();
        self.browser_host.send_msg(&HostMsg::MouseMove { id, x: vx, y: vy, mods: pre_mods, leave: false });
        self.browser_host.send_msg(&HostMsg::MouseButton { id, x: vx, y: vy, button: btn, up: false, clicks, mods });
    }

    fn next_browser_clicks(&mut self, pane: PaneId, at: (f32, f32)) -> i32 {
        let now = Instant::now();
        let next = match self.browser_pointer.clicks {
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
        self.browser_pointer.clicks = Some((now, pane, at, next));
        next
    }

    /// Forward mouse button release to the Browser pane if one captured the press.
    pub(super) fn browser_pointer_up(&mut self, button: MouseButton) -> bool {
        let btn = mouse_button_code(button);
        let Some(&key) = self.browser_pointer.pressed.keys().find(|(_, b)| *b == btn) else { return false };
        let Some(clicks) = self.browser_pointer.pressed.remove(&key) else { return false };
        let pane = key.0;
        if let Some((id, vx, vy)) = self.browser_viewport_coords(pane, self.ui().pointer) {
            self.browser_host.send_msg(&HostMsg::MouseButton {
                id,
                x: vx,
                y: vy,
                button: btn,
                up: true,
                clicks,
                mods: self.cef_pointer_modifiers(),
            });
        }
        true
    }

    /// Forward pointer hover/drag motion over a Browser viewport.
    pub(super) fn browser_pointer_move(&mut self, x: f32, y: f32) {
        let target_pane = self.browser_pointer.pressed.keys().next().map(|(p, _)| *p).or_else(|| {
            self.ui().scene.hit(x, y).and_then(|h| match h.target {
                Target::Browser(Hit::Viewport(p)) => Some(p),
                _ => None,
            })
        });
        if self.browser_pointer.hovered != target_pane {
            self.browser_pointer_leave();
            self.browser_pointer.hovered = target_pane;
        }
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
        let id = self.workspace.browsers.panes.get(&pane)?.active_id().0;
        let rect: Rect =
            self.ui().scene.hits.iter().rev().find(|h| h.target == Target::Browser(Hit::Viewport(pane)))?.rect;
        let max_x = (rect.w - 1.0).max(0.0);
        let max_y = (rect.h - 1.0).max(0.0);
        let vx = (at.0 - rect.x).round().clamp(0.0, max_x) as i32;
        let vy = (at.1 - rect.y).round().clamp(0.0, max_y) as i32;
        Some((id, vx, vy))
    }

    fn cef_pointer_modifiers(&self) -> u32 {
        let m = &self.modifiers.held;
        let btn_flags = self.browser_pointer.pressed.keys().fold(0u32, |acc, &(_, b)| acc | mouse_button_flag(b));
        pack_cef_modifiers(m.shift, m.ctrl, m.alt, m.logo, btn_flags)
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

fn mouse_button_flag(button: u8) -> u32 {
    match button {
        0 => EVENTFLAG_LEFT_MOUSE_BUTTON,
        1 => EVENTFLAG_MIDDLE_MOUSE_BUTTON,
        2 => EVENTFLAG_RIGHT_MOUSE_BUTTON,
        _ => 0,
    }
}

/// Pack keyboard modifiers and extra CEF button/lock bits into a `cef_event_flags_t` bitmask.
pub(super) fn pack_cef_modifiers(shift: bool, ctrl: bool, alt: bool, cmd: bool, extra_flags: u32) -> u32 {
    let mut bits = extra_flags;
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
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_modifiers_include_held_mouse_button_flags_for_drag_selection() {
        assert_eq!(pack_cef_modifiers(false, false, false, false, mouse_button_flag(0)), EVENTFLAG_LEFT_MOUSE_BUTTON);
        assert_eq!(
            pack_cef_modifiers(true, false, false, true, mouse_button_flag(0) | mouse_button_flag(2)),
            EVENTFLAG_SHIFT_DOWN | EVENTFLAG_COMMAND_DOWN | EVENTFLAG_LEFT_MOUSE_BUTTON | EVENTFLAG_RIGHT_MOUSE_BUTTON
        );
        assert_eq!(pack_cef_modifiers(false, false, false, false, mouse_button_flag(1)), EVENTFLAG_MIDDLE_MOUSE_BUTTON);
        assert_eq!(pack_cef_modifiers(false, false, false, false, 0), 0);
    }
}
