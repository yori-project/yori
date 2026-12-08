//! A chat panel in one window: for each session whose panel the person opened
//! there, how it shows, which view, and how far its list is scrolled; and
//! whether the composer has the keyboard. A panel is open or closed: closed, it
//! is nothing here, and its session's panes keep their chat button and count
//! ([`Button`]). This window's own, in memory only.

use super::super::layout::Rect;
use super::ChatKey;
use std::collections::BTreeMap;

/// How an open panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// Beside the panes, 360 px.
    Open,
    /// The chat takes the room; the panes keep 360 px.
    Expanded,
}

impl Shows {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Shows::Open => "open",
            Shows::Expanded => "expanded",
        }
    }
}

/// Where the UI put the panel shown (`Geometry::chat`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelPlace {
    /// Beside the panes, drawn as `Shows` says.
    Beside(Rect, Shows),
    /// The window has no room for it beside 360 px of panes: it closes.
    NoRoom,
}

/// A pane's chat button, in its bar's action group: on every pane of a
/// session whose chat this home is in, waits for or is offered, or whose
/// machine this home is an owner of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    /// The session's unread count, the same on each of its panes: its
    /// pill shows while it is above 0.
    pub unread: u64,
    /// The session's panel is open in this window: the button is pressed.
    pub pressed: bool,
}

/// What an open panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The chat.
    Chat,
    /// People and devices.
    People,
}

impl View {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            View::Chat => "chat",
            View::People => "people",
        }
    }
}

/// One session's panel in a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    /// How it shows.
    pub shows: Shows,
    /// What it shows.
    pub view: View,
    /// How far the list is scrolled up from its newest entry, in logical
    /// pixels (0: the newest is in view, and new ones keep it there).
    pub scroll: f32,
}

impl Panel {
    fn opened() -> Panel {
        Panel { shows: Shows::Open, view: View::Chat, scroll: 0.0 }
    }

    /// The newest entry is in view.
    pub fn at_newest(&self) -> bool {
        self.scroll <= 0.5
    }
}

/// A window's chat panels.
#[derive(Debug, Clone, Default)]
pub struct Panels {
    by_key: BTreeMap<ChatKey, Panel>,
    /// The composer of the panel shown has the keyboard.
    pub typing: bool,
}

impl Panels {
    /// The panel of `key`, if the person opened it in this window.
    pub fn get(&self, key: &ChatKey) -> Option<&Panel> {
        self.by_key.get(key)
    }

    /// The panel of `key`, opened if it wasn't, shown open.
    pub fn open(&mut self, key: &ChatKey) -> &mut Panel {
        let panel = self.by_key.entry(key.clone()).or_insert_with(Panel::opened);
        panel.shows = Shows::Open;
        panel
    }

    /// The panel of `key`, to change, if it was opened.
    pub fn get_mut(&mut self, key: &ChatKey) -> Option<&mut Panel> {
        self.by_key.get_mut(key)
    }

    /// Close the panel of `key`.
    pub fn close(&mut self, key: &ChatKey) {
        self.by_key.remove(key);
        self.typing = false;
    }

    /// Set how `key`'s panel shows (opening it if it wasn't).
    pub fn show(&mut self, key: &ChatKey, shows: Shows) {
        self.open(key).shows = shows;
    }

    /// Scroll `key`'s panel by `by` pixels (up is positive), held at 0 and
    /// at `most`, the furthest its list scrolls, as last drawn.
    pub fn scroll(&mut self, key: &ChatKey, by: f32, most: f32) {
        if let Some(p) = self.by_key.get_mut(key) {
            p.scroll = (p.scroll + by).clamp(0.0, most.max(0.0));
        }
    }
}

/// Something clickable in a chat panel (the UI's `Target::Chat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Expand, or back beside the panes.
    Expand,
    /// Collapse: the panel closes.
    Collapse,
    /// "5 devices ›": people and devices.
    People,
    /// "‹ back to the chat".
    Back,
    /// The composer: it takes the keyboard.
    Composer,
    /// Send.
    Send,
    /// The list: the wheel scrolls it.
    List,
    /// "Add to chat" on a waiting device's card, or Add on its row.
    Add(yori_client::chat::DeviceKey),
    /// "Not now" on a waiting device's card.
    NotNow(yori_client::chat::DeviceKey),
    /// Accept on an offer's card.
    Accept(yori_client::chat::DeviceKey),
    /// "Drop this chat" on a stuck chat's card.
    Drop,
}
