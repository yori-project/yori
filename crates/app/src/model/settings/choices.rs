//! The settings that are one of a few words: Option as Alt, the cursor's shape, local echo, agents' sounds repeating, and notifications; and usage reports, which may also be unknown.

/// Which Option keys are Alt on macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionAsAlt {
    /// Neither: every layout types every character.
    Off,
    /// The left one.
    Left,
    /// The right one.
    Right,
    /// Both.
    Both,
}

impl OptionAsAlt {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [OptionAsAlt; 4] =
        [OptionAsAlt::Off, OptionAsAlt::Left, OptionAsAlt::Right, OptionAsAlt::Both];

    /// As `settings.toml` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            OptionAsAlt::Off => "off",
            OptionAsAlt::Left => "left",
            OptionAsAlt::Right => "right",
            OptionAsAlt::Both => "both",
        }
    }
}

/// The cursor's default shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    /// A block.
    Block,
    /// A bar.
    Bar,
    /// An underline.
    Underline,
}

impl CursorStyle {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [CursorStyle; 3] = [CursorStyle::Block, CursorStyle::Bar, CursorStyle::Underline];

    /// As `settings.toml` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            CursorStyle::Block => "block",
            CursorStyle::Bar => "bar",
            CursorStyle::Underline => "underline",
        }
    }
}

/// Where typing is drawn before its echo comes back (`local_echo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalEcho {
    /// On another machine's terminals whose round trip is 30 ms or more.
    Remote,
    /// Everywhere.
    Always,
    /// Never.
    Off,
}

impl LocalEcho {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [LocalEcho; 3] = [LocalEcho::Remote, LocalEcho::Always, LocalEcho::Off];

    /// As `settings.toml` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            LocalEcho::Remote => "remote",
            LocalEcho::Always => "always",
            LocalEcho::Off => "off",
        }
    }
}

/// When an agent's sounds repeat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentRepeat {
    /// Once per terminal until it has been seen, as the bell (the default).
    #[default]
    UntilSeen,
    /// Each change, at most one a terminal every two seconds.
    Every,
}

impl AgentRepeat {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [AgentRepeat; 2] = [AgentRepeat::UntilSeen, AgentRepeat::Every];

    /// As `settings.toml` writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            AgentRepeat::UntilSeen => "until_seen",
            AgentRepeat::Every => "every",
        }
    }
}

/// Which agents' notifications the app shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notify {
    /// Agents your person started, and agents in terminals you drive (the
    /// default).
    #[default]
    Mine,
    /// Every agent the app hears of.
    All,
    /// None.
    Off,
}

impl Notify {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [Notify; 3] = [Notify::Mine, Notify::All, Notify::Off];

    /// As `settings.toml` writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Notify::Mine => "mine",
            Notify::All => "all",
            Notify::Off => "off",
        }
    }
}

/// Where clicked links open (`open_links_in`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LinkBrowser {
    /// Inside Yori's embedded browser (the default).
    #[default]
    Yori,
    /// In the operating system's default browser.
    System,
}

impl LinkBrowser {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [LinkBrowser; 2] = [LinkBrowser::Yori, LinkBrowser::System];

    /// As `settings.toml` writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            LinkBrowser::Yori => "yori",
            LinkBrowser::System => "system",
        }
    }
}

/// How folders open in the sidebar (`folder_mode`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FolderMode {
    /// Expand folders inline as an indented tree (the default).
    #[default]
    Tree,
    /// Open one folder at a time with a navigation bar and breadcrumbs.
    Browse,
}

impl FolderMode {
    /// Every one, in the order a refused value lists their words.
    pub(super) const ALL: [FolderMode; 2] = [FolderMode::Tree, FolderMode::Browse];

    /// As `settings.toml` writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            FolderMode::Tree => "tree",
            FolderMode::Browse => "browse",
        }
    }
}

/// Whether the app sends its anonymous usage reports (`usage_reports`).
/// Unlike any other setting, one that can't be known never counts as what
/// it was before: consent isn't guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageReports {
    /// They are sent.
    On,
    /// `settings.toml` says nothing of them, which is on, but none is sent
    /// until a later read of the file agrees.
    LeftOut,
    /// None is sent and nothing is kept for them.
    Off,
    /// `settings.toml` can't say (a value that is neither, a file that can't
    /// be read): none is sent, but it isn't a wish to be forgotten.
    Unknown,
}

impl UsageReports {
    /// As a switch sets it.
    pub(super) fn switched(on: bool) -> UsageReports {
        if on { UsageReports::On } else { UsageReports::Off }
    }

    /// Whether the settings tab shows them on: what the file comes to.
    pub fn shown_on(self) -> bool {
        matches!(self, UsageReports::On | UsageReports::LeftOut)
    }

    /// As `settings.toml` says it; `None` where it doesn't.
    pub(super) fn as_bool(self) -> Option<bool> {
        match self {
            UsageReports::On => Some(true),
            UsageReports::Off => Some(false),
            UsageReports::LeftOut | UsageReports::Unknown => None,
        }
    }
}
