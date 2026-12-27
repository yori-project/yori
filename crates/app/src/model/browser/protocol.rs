//! Line-framed JSON protocol between `yori-app` and `yori-browser` helper,
//! plus a deterministic in-process [`FakeEngine`] for offline tests.

use serde::{Deserialize, Serialize};

/// Command sent from `yori-app` to `yori-browser` over stdin (one JSON line).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum HostMsg {
    /// Create a new off-screen browser instance.
    Create {
        /// Stable browser id.
        id: u64,
        /// Initial URL.
        url: String,
        /// Logical width.
        width: u32,
        /// Logical height.
        height: u32,
        /// Device scale factor.
        scale: f32,
        /// Profile mode: `"browse"` or `"preview"`.
        profile: String,
        /// Optional origin lock (`https://host[:port]`) for frameless viewers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        locked_origin: Option<String>,
    },
    /// Navigate to a URL.
    Navigate {
        /// Browser id.
        id: u64,
        /// Target URL.
        url: String,
    },
    /// Reload current page.
    Reload {
        /// Browser id.
        id: u64,
    },
    /// Go back in history.
    Back {
        /// Browser id.
        id: u64,
    },
    /// Go forward in history.
    Forward {
        /// Browser id.
        id: u64,
    },
    /// Resize viewport.
    Resize {
        /// Browser id.
        id: u64,
        /// Logical width.
        width: u32,
        /// Logical height.
        height: u32,
        /// Scale factor.
        scale: f32,
    },
    /// Focus or blur page.
    Focus {
        /// Browser id.
        id: u64,
        /// Focused state.
        focused: bool,
    },
    /// Pointer motion.
    MouseMove {
        /// Browser id.
        id: u64,
        /// X in logical viewport pixels.
        x: i32,
        /// Y in logical viewport pixels.
        y: i32,
        /// CEF modifier bitmask.
        mods: u32,
        /// True when leaving the viewport.
        leave: bool,
    },
    /// Pointer button press or release.
    MouseButton {
        /// Browser id.
        id: u64,
        /// X in logical viewport pixels.
        x: i32,
        /// Y in logical viewport pixels.
        y: i32,
        /// 0 = left, 1 = middle, 2 = right.
        button: u8,
        /// True for release.
        up: bool,
        /// Click count.
        clicks: i32,
        /// CEF modifier bitmask.
        mods: u32,
    },
    /// Mouse wheel or trackpad scroll.
    MouseWheel {
        /// Browser id.
        id: u64,
        /// X in logical viewport pixels.
        x: i32,
        /// Y in logical viewport pixels.
        y: i32,
        /// Horizontal delta.
        dx: i32,
        /// Vertical delta.
        dy: i32,
        /// CEF modifier bitmask.
        mods: u32,
    },
    /// Keyboard event.
    Key {
        /// Browser id.
        id: u64,
        /// `"down"`, `"up"`, or `"char"`.
        kind: String,
        /// Windows virtual key code.
        key_code: i32,
        /// Platform native hardware keycode (macOS Carbon `kVK_*` / Linux X11).
        #[serde(default)]
        native_key_code: i32,
        /// UTF-16 character code.
        char_code: u32,
        /// UTF-16 unmodified character code.
        #[serde(default)]
        unmodified_char: u32,
        /// CEF modifier bitmask.
        mods: u32,
    },
    /// Execute a native frame editing command (`select_all`, `copy`, `cut`, `paste`, `undo`, `redo`, `delete`).
    Edit {
        /// Browser id.
        id: u64,
        /// Command name.
        command: String,
    },
    /// Commit composed IME text.
    ImeCommit {
        /// Browser id.
        id: u64,
        /// UTF-8 committed text.
        text: String,
    },
    /// Close one browser instance.
    Close {
        /// Browser id.
        id: u64,
    },
    /// Cleanly shut down the helper process.
    Quit,
}

/// Event emitted from `yori-browser` to `yori-app` over stdout (one JSON line).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum HelperMsg {
    /// Helper finished CEF initialization.
    Ready {
        /// CEF version string.
        version: String,
    },
    /// New composited BGRA8888 frame ready in POSIX shared memory.
    Frame {
        /// Browser id.
        id: u64,
        /// Physical width in pixels.
        width: u32,
        /// Physical height in pixels.
        height: u32,
        /// POSIX `shm_open` name.
        shm: String,
        /// Monotonic sequence number.
        seq: u64,
    },
    /// Navigation/title/loading state changed.
    State {
        /// Browser id.
        id: u64,
        /// Current URL.
        url: String,
        /// Page title.
        title: String,
        /// Currently loading.
        loading: bool,
        /// Can go back.
        back: bool,
        /// Can go forward.
        forward: bool,
    },
    /// Browser instance closed.
    Closed {
        /// Browser id.
        id: u64,
    },
    /// Helper or page error.
    Error {
        /// Browser id (0 for global).
        id: u64,
        /// Diagnostic message.
        message: String,
    },
}

/// Deterministic in-process fake engine for tests with zero CEF dependency.
#[derive(Debug, Default)]
pub struct FakeEngine {
    seq: u64,
    urls: std::collections::HashMap<u64, String>,
}

impl FakeEngine {
    /// Process one [`HostMsg`] and return the resulting [`HelperMsg`] events.
    pub fn handle(&mut self, msg: HostMsg) -> Vec<HelperMsg> {
        match msg {
            HostMsg::Create { id, url, .. } => {
                self.urls.insert(id, url.clone());
                self.seq += 1;
                vec![HelperMsg::State {
                    id,
                    url: url.clone(),
                    title: format!("Fake: {url}"),
                    loading: false,
                    back: false,
                    forward: false,
                }]
            }
            HostMsg::Navigate { id, url } => {
                self.urls.insert(id, url.clone());
                vec![HelperMsg::State {
                    id,
                    url: url.clone(),
                    title: format!("Fake: {url}"),
                    loading: false,
                    back: true,
                    forward: false,
                }]
            }
            HostMsg::Close { id } => {
                self.urls.remove(&id);
                vec![HelperMsg::Closed { id }]
            }
            _ => Vec::new(),
        }
    }
}
