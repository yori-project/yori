//! What only the UI knows, which `state` says alongside the model.

/// What only the UI knows: the window's focus and scale, and frame numbers.
#[derive(Debug, Clone, Default)]
pub struct UiFacts {
    /// The window has the keyboard focus.
    pub focused: bool,
    /// Device pixels per logical pixel.
    pub scale: f64,
    /// Frames drawn since launch.
    pub frames: u64,
    /// Frame times (building and drawing one), in milliseconds: p50, p95, max over the last frames.
    pub frame_ms: Option<(f64, f64, f64)>,
    /// Rows drawn from a screen in the last frame.
    pub rows_drawn: u64,
    /// Rows shaped in the last frame (only rows whose cells changed).
    pub rows_shaped: u64,
    /// Rows shaped since launch.
    pub rows_shaped_total: u64,
    /// Keypress to the frame showing its echo, in milliseconds: p50, p95,
    /// max and how many keys, over the last keys (the frame's submit
    /// time, wgpu saying nothing of when it is presented).
    pub key_ms: Option<(f64, f64, f64, usize)>,
    /// Keypress to the frame drawing its prediction, for keys drawn as
    /// predicted, as [`UiFacts::key_ms`].
    pub predicted_key_ms: Option<(f64, f64, f64, usize)>,
    /// Frames that drew a driving pane at a size its screen wasn't at (expected 0).
    pub torn_frames: u64,
    /// A frame has been asked for (now, or at the next display refresh)
    /// and not drawn yet.
    pub frame_wanted: bool,
    /// How soon the window wakes by itself for one of its timers (a
    /// frame due, the layout's write, the cursor's blink…), in
    /// milliseconds; `None` while it waits for the OS or the client only
    /// (client.md, Idle).
    pub wakes_in_ms: Option<f64>,
    /// Resizes sent to the daemon (at most one a frame for each pane).
    pub resizes_sent: u64,
    /// The last frames drawn, each with its number (as `frames` counts)
    /// and what asked for it (a notice's kind, a window event, a timer,
    /// automation, the display server).
    pub frame_causes: Vec<(u64, Vec<String>)>,
    /// The shortest time between frames: one display refresh.
    pub refresh_ms: f64,
    /// Glyphs in the atlas, and how often it has filled up and started again.
    pub atlas: (u64, u64),
    /// The pointer is over this thing's label, if anything's.
    pub hover: Option<String>,
    /// The theme's member colours, for the colours `state`
    /// says each person is drawn in.
    pub members: [super::super::member_colour::MemberColour; super::super::presence::COLOURS],
    /// The theme's accent: the ring of a pane you drive.
    pub accent: super::super::theme::Rgba,
    /// How the window shows notifications: `"macos"`,
    /// `"notify-send"`, `"stand-in"` (a harness build's test command),
    /// `"harness"` (counted only), or `"none"` (and why, in the log).
    pub notifier: &'static str,
    /// How the window plays sounds: `"system"`, `"stand-in"` (a harness
    /// build's test command) or `"harness"` (counted only).
    pub sound_player: &'static str,
    /// The link marked under the pointer.
    pub hover_link: Option<super::super::link::Link>,
    /// What was done with links since the app opened.
    pub links: super::super::link::LinksDone,
    /// Times "Reopen Yori" was clicked: a harness build
    /// only counts them.
    pub reopens: u64,
    /// Times a second start had the front window come forward.
    pub raises: u64,
    /// The window that did last.
    pub raised: Option<super::super::layout::WindowId>,
}
