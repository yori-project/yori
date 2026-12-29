//! The compositing manager owns a selection per screen. KWin advertises
//! its optional blur effect with a property on that screen's root.
use crate::model::layouts::window::Behind;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, EventMask, InputFocus, PropMode, VisualClass};
use x11rb::wrapper::ConnectionExt as _;

const BLUR: &[u8] = b"_KDE_NET_WM_BLUR_BEHIND_REGION";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn id(window: &winit::window::Window) -> Option<u32> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(x) => Some(x.window as u32),
        RawWindowHandle::Xcb(x) => Some(x.window.get()),
        _ => None,
    }
}

pub(super) fn support() -> Result<Behind> {
    let (conn, screen) = x11rb::connect(None)?;
    if !selection_owned(&conn, &format!("_NET_WM_CM_S{screen}"))? {
        return Ok(Behind::Solid);
    }
    let screen = &conn.setup().roots[screen];
    // winit silently uses the ordinary visual if it cannot find this one.
    // An inherited GPU alpha mode alone would then promise a solid window
    // could show the desktop.
    let alpha = screen
        .allowed_depths
        .iter()
        .any(|depth| depth.depth == 32 && depth.visuals.iter().any(|visual| visual.class == VisualClass::TRUE_COLOR));
    if !alpha {
        return Err("no 32-bit TrueColor visual".into());
    }
    Ok(if blur_announced(&conn, screen.root)? { Behind::Blur } else { Behind::SeeThrough })
}

fn selection_owned(conn: &impl Connection, name: &str) -> Result<bool> {
    let selection = conn.intern_atom(true, name.as_bytes())?.reply()?.atom;
    Ok(selection != x11rb::NONE && conn.get_selection_owner(selection)?.reply()?.owner != x11rb::NONE)
}

fn blur_announced(conn: &impl Connection, root: u32) -> Result<bool> {
    let blur = conn.intern_atom(true, BLUR)?.reply()?.atom;
    Ok(blur != x11rb::NONE && conn.get_property(false, root, blur, AtomEnum::ANY, 0, 0)?.reply()?.type_ != x11rb::NONE)
}

pub(super) fn blur(window: u32, enabled: bool) -> Result<()> {
    let (conn, _) = x11rb::connect(None)?;
    let atom = conn.intern_atom(true, BLUR)?.reply()?.atom;
    if enabled {
        conn.change_property32(PropMode::REPLACE, window, atom, AtomEnum::CARDINAL, &[])?.check()?;
    } else if atom != x11rb::NONE {
        conn.delete_property(window, atom)?.check()?;
    }
    Ok(())
}

// EWMH asks the manager to map without activating. A separate activation
// request follows only if the original still owns keyboard focus.
pub(super) fn inactive(window: u32) -> Result<()> {
    let (conn, _) = x11rb::connect(None)?;
    let atom = conn.intern_atom(false, b"_NET_WM_USER_TIME")?.reply()?.atom;
    conn.change_property32(PropMode::REPLACE, window, atom, AtomEnum::CARDINAL, &[0])?.check()?;
    Ok(())
}

// Without a window manager nobody answers winit's activation request.
// Only move focus if this very window still owns it.
pub(super) fn transfer_focus(before: u32, after: u32, new: &winit::window::Window) -> Result<()> {
    let (conn, screen) = x11rb::connect(None)?;
    if conn.get_input_focus()?.reply()?.focus != before {
        return Ok(());
    }
    if screen_managed(&conn, screen)? {
        new.focus_window();
    } else {
        conn.set_input_focus(InputFocus::PARENT, after, x11rb::CURRENT_TIME)?.check()?;
    }
    Ok(())
}

fn screen_managed(conn: &impl Connection, screen: usize) -> Result<bool> {
    // Some managers redirect map requests without owning WM_Sn. The
    // redirect is exclusive, so it also identifies a managed screen.
    let root = conn.setup().roots[screen].root;
    let masks = conn.get_window_attributes(root)?.reply()?.all_event_masks;
    Ok(masks.contains(EventMask::SUBSTRUCTURE_REDIRECT) || selection_owned(conn, &format!("WM_S{screen}"))?)
}
