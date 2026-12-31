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
    /// A picture read on the asset thread.
    Picture,
    /// A late animation frame or the desktop motion preference arrived.
    Animation,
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
    /// How finding or fetching the font a language needs goes.
    LanguageFont(crate::model::workspace::Attempt, super::language_font::Heard),
    /// What is wrong with saving the windows, now that it changed.
    Saving(Option<crate::language::Said>),
    /// What the desktop said of an agent's notification.
    Notification(notify::Heard),
    /// A usage report is due: the machines are to be gathered for this round.
    GatherUsage(u64),
    /// The OS's Quit menu item (⌘Q on macOS) was chosen.
    QuitAsked,
    /// The native file chooser returned a path (or none when cancelled) for a
    /// custom quick-action icon, tagged with the draft number that opened it.
    IconFilePicked(u64, Option<std::path::PathBuf>),
    /// Open the native OS folder picker on the main thread (macOS `NSOpenPanel`).
    OpenFolderPicker(super::folder_chooser::FolderPickPurpose, String),
    /// The native OS folder picker returned a directory (or `None` when cancelled).
    FolderPicked(super::folder_chooser::FolderPickPurpose, Option<std::path::PathBuf>),
    /// Event or decoded frame from the out-of-process `YoriBrowser` helper.
    Browser(super::browser_host::BrowserHostEvent),
    /// Event from the microphone capture or device discovery background thread.
    Mic(super::mic::MicUiEvent),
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
    /// This field of the snippets' form, while it is this draft's.
    Snippet {
        /// The draft's number.
        draft: u64,
        /// The field that had the keys.
        field: crate::model::snippets::Field,
    },
    /// The label field of the quick actions form, while it is this draft's.
    QuickAction {
        /// The draft's number.
        draft: u64,
    },
    /// The search of what can be added in Settings → Quick actions.
    QuickSearch,
    /// The original review lifetime and observation generation of an editor paste.
    Handover(crate::model::handover::ownership::ClipboardTarget),
    /// An embedded Browser pane (address bar or web page).
    Browser(PaneId),
}

impl UserEvent {
    /// What it is, in a few words, for what asked for a frame.
    pub(super) fn reason(&self) -> &'static str {
        if let Some(why) = self.worker_reason() {
            return why;
        }
        match self {
            UserEvent::Automation(_) => "automation",
            UserEvent::Paste { .. } => "a paste",
            UserEvent::Notification(_) => "a notification",
            UserEvent::QuitAsked => "quit asked",
            UserEvent::IconFilePicked(..) => "an icon picked",
            UserEvent::OpenFolderPicker(..) => "open folder picker",
            UserEvent::FolderPicked(..) => "a folder picked",
            UserEvent::Mic(_) => "microphone event",
            _ => unreachable!("handled in worker_reason"),
        }
    }

    /// Background-thread events' reasons.
    fn worker_reason(&self) -> Option<&'static str> {
        Some(match self {
            UserEvent::Wake => "a notice",
            UserEvent::Panel(..) => "a panel reply",
            UserEvent::Extensions(_) => "the installed extensions",
            UserEvent::Config(_) => "the settings",
            UserEvent::Saving(_) => "how saving goes",
            UserEvent::GatherUsage(_) => "a usage report due",
            UserEvent::Browser(_) => "a browser event",
            _ => return self.asset_reason(),
        })
    }

    fn asset_reason(&self) -> Option<&'static str> {
        Some(match self {
            UserEvent::Fonts => "the installed fonts read",
            UserEvent::Animation => "a moving picture",
            UserEvent::Picture => "a layout picture read",
            UserEvent::Mono(_) => "the terminal font found",
            UserEvent::LanguageFont(..) => "the language's font",
            _ => return None,
        })
    }
}

/// Short description of a window event for frame-cause accounting.
pub(super) fn window_event_reason(event: &winit::event::WindowEvent) -> &'static str {
    use winit::event::WindowEvent;
    match event {
        WindowEvent::Resized(_) => "the window resized",
        WindowEvent::ScaleFactorChanged { .. } => "the window's scale",
        WindowEvent::ThemeChanged(_) => "the system's appearance",
        WindowEvent::Focused(true) => "the window focused",
        WindowEvent::Focused(false) => "the window unfocused",
        WindowEvent::Occluded(_) => "the window shown again",
        WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_) => "a key",
        WindowEvent::CursorMoved { .. }
        | WindowEvent::CursorLeft { .. }
        | WindowEvent::MouseInput { .. }
        | WindowEvent::MouseWheel { .. } => "the pointer",
        _ => "a window event",
    }
}

/// Short description of an automation request for frame-cause accounting.
pub(super) fn automation_reason(request: &crate::automation::Request) -> String {
    match (request.body["cmd"].as_str(), request.body["command"].as_str()) {
        (Some("do"), Some(command)) => format!("automation: do {command}"),
        (Some(cmd), _) => format!("automation: {cmd}"),
        _ => "automation".to_string(),
    }
}
