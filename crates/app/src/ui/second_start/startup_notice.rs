//! The end of X11's startup notice for a start that opens no window. The
//! launcher shows Yori as starting until it hears of one: the first window
//! says so by itself (`platform::as_the_launcher_expects`), and this start
//! has to instead.

use std::error::Error;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, WindowClass};

/// Where an X11 launcher leaves the notice's id.
const ID_VAR: &str = "DESKTOP_STARTUP_ID";

/// Tell the desktop that what it launched has started, if it waits to hear.
pub(super) fn complete() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("DISPLAY").is_none() {
        return Ok(());
    }
    match std::env::var(ID_VAR) {
        Ok(id) if !id.is_empty() => send(&over(&id)),
        _ => Ok(()),
    }
}

/// The message that ends notice `id`, as its specification writes one.
fn over(id: &str) -> Vec<u8> {
    let quoted = id.replace('\\', "\\\\").replace('"', "\\\"");
    format!("remove: ID=\"{quoted}\"\0").into_bytes()
}

/// Send `message` to every program that follows startup notices: in parts of
/// 20 bytes, all from one window, the first of its own type.
fn send(message: &[u8]) -> Result<(), Box<dyn Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let begin = conn.intern_atom(false, b"_NET_STARTUP_INFO_BEGIN")?.reply()?.atom;
    let more = conn.intern_atom(false, b"_NET_STARTUP_INFO")?.reply()?.atom;
    let from = conn.generate_id()?;
    let aux = CreateWindowAux::new().override_redirect(1);
    conn.create_window(0, from, root, -1, -1, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &aux)?;
    for (n, part) in message.chunks(20).enumerate() {
        let mut bytes = [0; 20];
        bytes[..part.len()].copy_from_slice(part);
        let event = ClientMessageEvent::new(8, from, if n == 0 { begin } else { more }, bytes);
        conn.send_event(false, root, EventMask::PROPERTY_CHANGE, event)?;
    }
    // Answered once the server has passed them all on.
    conn.get_input_focus()?.reply()?;
    Ok(())
}
