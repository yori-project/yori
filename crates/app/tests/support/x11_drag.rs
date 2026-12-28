//! Files dragged onto a window by another program on X11: the source's half
//! of XDND, spoken over a connection of its own.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

type Failed = Box<dyn std::error::Error>;

/// The version of XDND spoken.
const VERSION: u32 = 5;

/// How long the window dragged onto may take to answer.
const ANSWER: Duration = Duration::from_secs(5);

/// Files being dragged over a window.
pub struct Drag {
    conn: RustConnection,
    root: Window,
    source: Window,
    target: Window,
    uris: String,
}

impl Drag {
    /// Drag `files` into the window of process `pid` on `display`.
    pub fn onto(display: &str, pid: u32, files: &[PathBuf]) -> Result<Drag, Failed> {
        let (conn, screen) = x11rb::connect(Some(display))?;
        let root = conn.setup().roots[screen].root;
        let source = conn.generate_id()?;
        let none = CreateWindowAux::new();
        conn.create_window(0, source, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &none)?;
        let target = window_of(&conn, root, pid)?;
        let uris = files.iter().map(|file| uri(file)).collect();
        let drag = Drag { conn, root, source, target, uris };
        let selection = drag.atom("XdndSelection")?;
        drag.conn.set_selection_owner(source, selection, x11rb::CURRENT_TIME)?;
        drag.send("XdndEnter", [VERSION << 24, drag.atom("text/uri-list")?, 0, 0])?;
        Ok(drag)
    }

    /// Move them to `(x, y)` in the window, which takes them there.
    pub fn move_to(&self, x: f64, y: f64) -> Result<(), Failed> {
        let at = self.conn.translate_coordinates(self.target, self.root, x as i16, y as i16)?.reply()?;
        let packed = (at.dst_x as u32) << 16 | at.dst_y as u32 & 0xffff;
        self.send("XdndPosition", [0, packed, x11rb::CURRENT_TIME, self.atom("XdndActionCopy")?])?;
        let status = self.answered("XdndStatus")?;
        if status[1] & 1 == 0 { Err("the window doesn't take files there".into()) } else { Ok(()) }
    }

    /// Let go of them where they are.
    pub fn drop_them(self) -> Result<(), Failed> {
        self.send("XdndDrop", [0, x11rb::CURRENT_TIME, 0, 0])?;
        self.answered("XdndFinished").map(drop)
    }

    fn atom(&self, name: &str) -> Result<Atom, Failed> {
        Ok(self.conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }

    /// Send the window the message `name`, from the source.
    fn send(&self, name: &str, [a, b, c, d]: [u32; 4]) -> Result<(), Failed> {
        let message = ClientMessageEvent::new(32, self.target, self.atom(name)?, [self.source, a, b, c, d]);
        self.conn.send_event(false, self.target, EventMask::NO_EVENT, message)?;
        Ok(self.conn.flush()?)
    }

    /// Wait for the window's message `name`, giving it the files' addresses
    /// when it asks for them meanwhile.
    fn answered(&self, name: &str) -> Result<[u32; 5], Failed> {
        let kind = self.atom(name)?;
        let since = Instant::now();
        while since.elapsed() < ANSWER {
            match self.conn.poll_for_event()? {
                Some(Event::ClientMessage(message)) if message.type_ == kind => return Ok(message.data.as_data32()),
                Some(Event::SelectionRequest(request)) => self.give(request)?,
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        Err(format!("no {name} from the window within {ANSWER:?}").into())
    }

    fn give(&self, asked: SelectionRequestEvent) -> Result<(), Failed> {
        let (to, property) = (asked.requestor, asked.property);
        self.conn.change_property8(PropMode::REPLACE, to, property, asked.target, self.uris.as_bytes())?;
        let given = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: asked.time,
            requestor: to,
            selection: asked.selection,
            target: asked.target,
            property,
        };
        self.conn.send_event(false, to, EventMask::NO_EVENT, given)?;
        Ok(self.conn.flush()?)
    }
}

/// The window of process `pid` that takes drops.
fn window_of(conn: &RustConnection, root: Window, pid: u32) -> Result<Window, Failed> {
    let atom = |name: &str| -> Result<Atom, Failed> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let (pids, takes_drops) = (atom("_NET_WM_PID")?, atom("XdndAware")?);
    let first = |window, property| -> Result<Option<u32>, Failed> {
        let value = conn.get_property(false, window, property, AtomEnum::ANY, 0, 1)?.reply()?;
        Ok(value.value32().and_then(|mut v| v.next()))
    };
    let mut left = vec![root];
    while let Some(window) = left.pop() {
        if first(window, pids)? == Some(pid) && first(window, takes_drops)?.is_some() {
            return Ok(window);
        }
        left.extend(conn.query_tree(window)?.reply()?.children);
    }
    Err(format!("process {pid} has no window that takes drops").into())
}

/// `file`'s address, one line of a `text/uri-list`. The checks' own paths
/// need no escaping.
fn uri(file: &Path) -> String {
    format!("file://{}\r\n", file.display())
}
