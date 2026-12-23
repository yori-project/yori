//! What wakes the event loop besides the OS: the client thread's notices,
//! automation requests, a paste's text, fonts, the config folder and the
//! desktop's notifications. Its own module as the one channel other
//! threads reach the window through.

use super::{notify, text};
use crate::automation::Request;
use crate::config;
use crate::model::layout::PaneId;

/// What wakes the event loop besides the OS.
pub enum UserEvent {
    /// The client thread has notices waiting (`Bridge::notices`).
    Wake,
    /// A private reply for the originating window.
    Panel(crate::model::layout::WindowId, crate::panel::Delivery),
    /// The installed extensions, read for Jump anywhere.
    Extensions(Vec<crate::panel::Extension>),
    /// An automation request.
    Automation(Request),
    /// The clipboard's text, read for a paste (or why not).
    Paste {
        /// Where it goes.
        to: PasteTo,
        /// What the clipboard held.
        text: Result<String, crate::language::Said>,
    },
    /// The fonts thread knows more of the installed fonts.
    Fonts,
    /// The config folder was read again, or a change written (`config.rs`).
    Config(config::Notice),
    /// The terminal font the settings name, found and read on a thread of its own.
    Mono(text::MonoFaces),
    /// What the desktop said of an agent's notification.
    Notification(notify::Heard),
}

/// Where a paste goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteTo {
    /// A single request in the host's repository editor.
    Repository(crate::model::layout::WindowId, u64),
    /// The program of the pane that was focused when it was asked for.
    Pane(PaneId),
    /// Jump anywhere's query, or the settings form's field.
    Field,
    /// The chat panel's composer, every line of it.
    Chat,
    /// An editable file viewer tab, multi-cursor aware.
    Viewer(PaneId),
}
