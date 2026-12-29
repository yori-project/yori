//! Our own UI layer on winit and wgpu (D21): the window, its
//! event loop, drawing the model and turning the OS's events, and the
//! automation socket's, into the model's commands. Only this layer reaches
//! winit and wgpu.
//!
//! The event loop waits for events and never polls: output and input
//! ask for a frame, at most one per display refresh while output keeps
//! coming (and presented through wgpu's vsync'd FIFO queue); output within
//! 2 ms of a keypress in its pane is drawn in the next frame, never held
//! back. With nothing changing the app wakes for nothing. The only timers
//! run only while needed: `window-state.json`'s write (at most once a second,
//! while one is due), the cursor's blink (while the window has focus and
//! for 30 s after the last output or input), and the 1 s limit on a
//! program holding the frame (synchronized output).

mod about_to_wait;
mod agent_picker;
pub mod agents_view;
mod automation_answer;
mod automation_files;
mod automation_input;
mod automation_pointer;
mod automation_rects;
mod back_button;
pub mod boxdraw;
mod browser;
mod browser_agent_ui;
mod browser_chords;
mod browser_host;
mod browser_input;
mod browser_install;
mod browser_keycodes;
mod browser_keys;
mod browser_remote_ui;
mod browser_shm;
mod browser_tabs_ui;
mod canvas;
pub mod changes;
mod chat;
mod chosen_theme;
pub mod chrome;
pub mod clipboard;
pub mod connect;
mod drag;
mod dragout;
mod dropdown;
pub mod echo;
mod event_loop;
mod field_text;
pub mod files;
mod find_box;
mod footer;
pub mod form;
mod frame_pacing;
mod gitmenu;
mod gitmenu_input;
mod gitpicker;
pub mod gpu;
mod handover;
pub mod history;
mod icon_chooser;
mod ime;
pub mod input;
pub mod jump;
mod keep_end;
mod keys;
mod language_font;
mod layout_card;
pub mod link_opener;
mod links;
mod list_cards;
pub mod locks;
mod logo;
pub mod machines;
mod menu_keys;
mod menu_look;
pub mod mic;
mod mic_loop;
pub(crate) mod mic_pill;
mod model_effects;
pub mod newtab;
mod not_answering;
mod notices;
pub mod notify;
mod pane_find;
mod pane_pointer;
pub mod panebar;
mod panel;
pub mod panemenu;
mod paste;
mod path_mark;
mod person_card;
mod pin_drag;
pub mod platform;
mod pointer_down;
mod pointer_move;
mod pointer_shape;
mod pointer_up;
pub(crate) mod quick_actions;
pub(crate) mod quick_actions_group;
mod quick_actions_keys;
mod quick_actions_settings;
mod quick_start;
pub mod reopen;
mod row_look;
mod run_command;
pub mod scene;
mod scene_build;
mod scroll;
mod second_start;
mod section_label;
mod settings_apply;
pub mod share;
mod shells;
mod shutdown;
pub mod sidebar;
mod sidebar_card;
mod sidebar_drop;
pub(crate) mod sidebar_menu;
mod sidebar_ops;
mod sidebar_pointer;
mod snippets;
pub mod sound;
pub mod sshcard;
mod strip_dragging;
mod surface;
mod switcher_row;
mod system_sounds;
mod target_command;
pub mod terminal;
pub mod text;
mod tooltip;
pub(crate) mod top_bar_actions;
mod update_pill;
mod usage;
mod user_event;
mod view_keys;
pub mod viewer;
pub(crate) mod viewer_controls;
mod viewer_image;
mod viewer_keys;
mod viewer_markdown;
mod voice;
mod window_events;
mod windows;
pub mod worktrees;

use crate::automation;
use crate::bridge::Bridge;
use crate::config::{Config, UserTheme};
use crate::language::Said;
use crate::model::commands::Command;
use crate::model::jump::Target as JumpTarget;
use crate::model::keymap::Platform;
use crate::model::layout::{PaneId, TabId};
use crate::model::persist;
use crate::model::settings::{OptionAsAlt, Settings};
use crate::model::theme::Theme;
use crate::model::workspace::Workspace;
use crate::paths::Paths;
use input::KeyPress;
use scene::{Scene, Target};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use text::Fonts;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{CursorIcon, Window};
use yori_vt::{KeyAction, KeyEncoder, MouseEncoder};

use drag::Drag;
pub use event_loop::run;
pub use ime::ImeEvent;
use surface::Surface;
pub use user_event::{PasteTo, UserEvent};
use view_keys::{Field, FieldFor};

/// The app: the model and everything around it.
pub struct App {
    workspace: Workspace,
    theme: Theme,
    settings: Settings,
    fonts: Fonts,
    cell: (f32, f32),
    platform: Platform,
    paths: Paths,
    bridge: Bridge,
    instance: Option<wgpu::Instance>,
    gpu: Option<gpu::Gpu>,
    /// The modifiers held and the side last pressed of each, and the locks.
    modifiers: input::ModifierState,
    /// Caps Lock and Num Lock, read from the window's display while it's
    /// open (dropped before the event loop ends: `exiting`).
    locks: Option<locks::Locks>,
    /// Keys whose press ran an app command: their release goes nowhere.
    /// The reset key is held since it was pressed.
    reset_key_held: bool,
    app_keys: HashSet<yori_vt::Key>,
    /// libghostty-vt's encoders, set from the pane's screen before each use.
    key_encoder: KeyEncoder,
    mouse_encoder: MouseEncoder,
    /// The system clipboard, or why there's none.
    clipboard: Result<clipboard::Clipboard, crate::language::Said>,
    /// The bell's sounds.
    sound: sound::Sound,
    /// Opens links, and keeps what was done with them.
    links: link_opener::LinkOpener,
    /// "Reopen Yori".
    reopen: reopen::Reopen,
    /// Agents' notifications on the desktop.
    notifier: notify::Notifier,
    proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    /// A paste's clipboard read is under way.
    paste_reading: bool,
    /// The pane last told it has the focus (mode 1004), if any.
    focus_reported: Option<PaneId>,
    /// When a bell's mark next goes.
    bell_due: Option<Instant>,
    /// The app's voice.
    voice: echo::Voice,
    /// When to ask the voice whether it has finished: only while it reads.
    echo_due: Option<Instant>,
    /// Active OS microphone capture thread, if streaming or testing in Settings.
    mic_capture: Option<mic::CaptureSession>,
    /// Generation id of the current capture session (drops stale worker events).
    mic_capture_gen: u64,
    /// Keeps the OS sleep/screen-lock observer alive (auto-offs live mic).
    _mic_power: mic::power::PowerWatcher,
    /// True while answering a non-harness automation socket request (blocks
    /// programmatic microphone activation across `do` and `input`).
    automation_request: bool,
    /// When a machine's "seen N min ago" next changes by itself: a frame
    /// then.
    seen_due: Option<Instant>,
    /// When a row of the Agents view next says another "2m": a frame then, only
    /// while the view is shown.
    age_due: Option<Instant>,
    /// When Add a machine's window for anywhere next says another second
    /// left: a frame then, only while it is shown.
    window_due: Option<Instant>,
    /// The agents section's spinner's next turn, while an agent working is
    /// shown: eight a second, and none otherwise.
    spin_due: Option<Instant>,
    /// The strip's next step while a tab or a group is dragged with the
    /// pointer at or past one of its ends, and when its last one was: `None`
    /// otherwise.
    edge_due: Option<Instant>,
    edge_at: Option<Instant>,
    /// A program's clipboard write waiting for its turn, the last one made, and when it may go.
    copy_pending: Option<String>,
    last_copy: Option<Instant>,
    copy_due: Option<Instant>,
    frames: u64,
    frame_ms: VecDeque<f64>,
    /// How often a frame has been asked for since launch, drawn or not.
    asks: u64,
    /// [`App::asks`] when what asked was last noted ([`App::because`]).
    asks_noted: u64,
    /// What asked for a frame since the last one drawn (or, until the next
    /// ask, for that one: `asked_drawn`).
    asked_by: Vec<String>,
    asked_drawn: bool,
    /// The last frames drawn, each with what asked for it:
    /// `perf.frame_causes` (client.md, Idle).
    frame_causes: VecDeque<(u64, Vec<String>)>,
    /// When the event loop next wakes by itself (its timers' earliest),
    /// as `about_to_wait` last set it: `None` while it waits for the OS
    /// or the client only.
    wakes_at: Option<Instant>,
    save_due: Option<Instant>,
    last_save: Option<Instant>,
    background: bool,
    shots: u64,
    quitting: bool,
    saver: persist::Saver,
    /// Writes the launch cache on a thread of its own.
    cache: crate::model::cache::Writer,
    /// When a refusal's note next leaves a pane bar.
    refusal_due: Option<Instant>,
    /// When a note about control next leaves a pane.
    note_due: Option<Instant>,
    panel_workers: crate::panel::Workers,
    shooting: Vec<std::thread::JoinHandle<()>>,
    terminals: terminal::Terminals,
    /// One display refresh.
    refresh: Duration,
    /// The last key sent to a pane's program, and when: its echo is drawn at once.
    typed: Option<(PaneId, Instant)>,
    /// Keys sent and not yet seen drawn: the pane, when, and whether output has come since.
    keys: VecDeque<(PaneId, Instant, bool)>,
    /// Keypress to frame, in milliseconds.
    key_ms: VecDeque<f64>,
    /// Keys drawn as predicted, not yet drawn: when each was pressed.
    predicted_keys: VecDeque<Instant>,
    /// Keypress to the frame drawing its prediction, in milliseconds.
    predicted_ms: VecDeque<f64>,
    /// When a pane's guesses next change with time alone (given up on, or marked).
    guess_due: Option<Instant>,
    /// Each driving pane's latest size, sent to the daemon after the next frame.
    resizes: std::collections::BTreeMap<PaneId, yori_client::Size>,
    resizes_sent: u64,
    /// The cursor's blink: since when, the last output or input, and the next change.
    blink_epoch: Instant,
    activity: Instant,
    blink_due: Option<Instant>,
    /// When the oldest frame a program holds must be let go.
    hold_due: Option<Instant>,
    /// A shown row drew a box for a character whose font isn't known yet.
    provisional: bool,
    /// The cursor keys alternate scroll may still send in this display
    /// refresh: at most [`WHEEL_REPORTS`] a refresh.
    wheel_keys: input::Budget,
    /// How long the cursor blinks after the last output or input.
    blink_for: Duration,
    /// The executable this app runs, to tell when a newer build is
    /// installed over it.
    exe: Option<crate::install::Exe>,
    /// The config folder's thread: reads, watches and writes it.
    config: Config,
    /// The anonymous usage report.
    reporting: usage::Reporting,
    /// The person's themes (`themes/`).
    user_themes: Vec<UserTheme>,
    /// Whether the OS says it's dark (`None`: it doesn't say), for `theme = "system"`.
    system_dark: Option<bool>,
    /// What the window was last told of Option as Alt: always the setting
    /// the key encoder uses, changed together.
    told_option_as_alt: Option<OptionAsAlt>,
    /// Changes being written to `settings.toml`, and how the last one went.
    saving: u32,
    settings_status: Option<form::SaveOutcome>,
    /// The terminal font being typed into the settings form.
    font_field: Option<String>,
    /// A theme Jump anywhere picked, and its write's id, not done yet.
    theme_pick: Option<(u64, JumpTarget)>,
    /// A terminal font being found on a thread of its own.
    mono_loading: bool,
    /// What's wrong: at launch (the saved state's files), with saving, in
    /// the config files, with the theme, and with the terminal font.
    launch_problems: Vec<Said>,
    saving_problem: Option<Said>,
    config_problems: Vec<Said>,
    /// The layouts whose files the config thread was told to read.
    layouts_told: Vec<String>,
    theme_problems: Vec<Said>,
    font_problem: Option<Said>,
    /// `settings.toml`'s place, as the settings tab says it.
    settings_file: String,
    /// `snippets.toml`'s, likewise.
    snippets_file: String,
    /// `actions.toml`'s, likewise.
    quick_actions_file: String,
    /// The last key pressed in the snippets' form, and the last clicks.
    snippet_press: Option<snippets::PressedIn>,
    snippet_clicks: Option<snippets::FieldClicks>,
    _automation: automation::Server,
    /// The window the app's own fields are (`windows.rs`).
    ui_current: crate::model::layout::WindowId,
    /// Each window's own (`windows.rs`).
    wins: std::collections::BTreeMap<crate::model::layout::WindowId, windows::WinUi>,
    /// The model's window each OS window is.
    winit_ids: HashMap<winit::window::WindowId, crate::model::layout::WindowId>,
    /// Dedicated native handover review windows, isolated from ordinary windows.
    reviews: handover::ReviewWindows,
    /// `window.close` in the last window, or ⌘Q: quit once the event is done.
    quit_asked: bool,
    /// Since when a quit that may go waits for the closes under way.
    quit_since: Option<Instant>,
    /// Keeps the macOS Quit menu target alive.
    quit_menu: Option<platform::QuitMenu>,
    /// The model's version the windows' titles were last set at.
    titled: Option<u64>,
    /// Out-of-process `YoriBrowser` helper and local Preview HTTP/WS proxy.
    browser_host: browser_host::BrowserHost,
    /// Pointer press, hover, and multi-click state for embedded Browser viewports.
    browser_pointer: browser_input::BrowserPointerState,
    /// The windows brought forward for second starts: how often, and the last.
    raises: u64,
    raised: Option<crate::model::layout::WindowId>,
    /// Viewer image/SVG surface texture IDs currently uploaded to `Gpu::surfaces`.
    viewer_surfaces: HashSet<u64>,
}

impl App {
    // ---- saving the layout ----

    fn save_now(&mut self) {
        self.save_due = None;
        self.last_save = Some(Instant::now());
        self.workspace.layout_changed = false;
        // Written on the saver's thread: the window never waits on the disk.
        self.saver.save(self.workspace.saved());
    }

    fn quit(&mut self, event_loop: &ActiveEventLoop) {
        self.quitting = true;
        self.save_now();
        event_loop.exit();
    }
}
