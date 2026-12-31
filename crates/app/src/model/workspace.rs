//! The window's model: the layout, each pane's terminal, every machine's
//! sessions (`machines`), and what each command does. It never talks to the daemon
//! itself: what it wants done is queued as [`Effect`]s, which the app
//! hands to the client crate, and what the client hears comes back
//! through the `on_…` calls. So every rule here is tested without a
//! daemon or a window. The tabs come from each session's structure: [`tabs`].

mod agent_tools;
mod agents;
mod agents_view;
mod bar;
mod bell;
pub mod browser;
mod changes;
mod channels;
mod chat;
mod command;
mod connect;
mod dialed;
mod drive;
mod dropdown;
mod echo;
mod effect;
mod end_question;
mod ended_footer;
mod ending;
pub(crate) mod files;
mod footer;
mod forwards;
pub use forwards::LinkAction;
mod geometry;
mod git_actions;
mod git_menu;
mod guesses;
mod handover;
mod held_listings;
mod history;
mod input;
mod jump_anywhere;
mod keep;
mod language_file;
mod language_font;
mod looking;
pub(crate) mod machine_settings;
mod mic;
mod notify;
mod pane_events;
mod pane_menu;
mod paste;
mod person_card;
mod private;
mod prompt;
pub mod quick_actions;
mod quick_start;
mod reach;
mod resume;
mod reveal;
mod sandbox;
mod sandbox_actions;
pub use sandbox_actions::{SandboxCloneTarget, SandboxMountTarget};
mod saved;
mod screen_replies;
mod section_menu;
mod sessions_heard;
mod settings_tab;
mod share;
mod shells;
mod sidebar_fit;
mod snippets;
mod ssh;
mod start;
mod system_open;
mod tabs;
mod terminal_find;
mod titles;
mod update_all;
mod update_pill;
pub mod usage;
mod viewer_splits;
mod windows;
mod workers;
mod worktrees;

use super::commands::Command;
use super::connect::Connect;
use super::jump::Target;
use super::keymap::Keymap;
use super::layout::{Layout, PaneId, TabId, WindowId};
use super::machines::{MachineId, Machines, Place, Reach, SessionView};
use super::pane::{Pane, ScreenSetup};
use super::persist::SavedTab;
use super::run::Run;
use super::settings::LocalEcho;
pub use super::structure::Side;
use super::structure::{self as st, Op, SNode, STab};
use crate::language::{Languages, Said};
pub use agents::{MenuItem, NewTabMenu};
pub use agents_view::AgentsView;
pub use bell::{AgentSounds, Sounds};
pub use dropdown::{Choices, DROPDOWN_ROWS, Dropdown, DropdownRow, SoundChoices, SoundRow};
pub use echo::{Echo, Echoing, PREVIEW, Say, spoken_text};
pub use effect::Effect;
pub use end_question::onlooker::{Onlooker, Who, onlooker_of};
pub use end_question::{Scope, Watched};
pub use ending::EndOutcome;
pub use files::{Read, WriteError, WrittenFile, tree_path};
pub use geometry::Geometry;
pub use history::history_colour;
pub use language_font::{Attempt, LanguageFont, Step as LanguageFontStep};
pub use machine_settings::{
    CardField, CardLine, CardState, Compared, Foot, MachineSettings, Question, RelayNote, RelayRow, Section,
    SectionIcon, Switch, TEST_APP_RELEASE, Typing, Update, app_version, foot, gives, grouped, relay_row,
    test_app_release, version_problem, version_shown,
};
pub use notify::{About as NoteAbout, Kind as NoteKind, Note, Notifications, Op as NoteOp};
pub use pane_menu::{PaneClicked, PaneMenu, PaneMenuAction, PaneMenuItem, PaneMenuRows, PaneMenuSelection};
use paste::Pasting;
pub use paste::{PASTE_PIECE, PASTE_PIECES_A_TURN, paste_pieces};
pub use private::{Lift, PrivateSlot};
pub use prompt::{Asked, Prompt};
pub use section_menu::{SectionMenu, SectionMenuHit};
pub use sidebar_fit::{SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN, ShownSidebar};
pub use snippets::{NewTabPlace, Next as AfterDraft, Plan, SnippetDropdown, Snippets};
pub use ssh::{EditorState, SshCard};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
pub use system_open::SystemOpen;
pub use tabs::{ForkRequest, Group, MAX_ATTACHED, MAX_TABS, TabSlot};
pub use update_pill::{Pill, Pressed};
pub use windows::{CASCADE, WindowState};
use yori_client::{Ratio, SessionId, TerminalId, TerminalState};
// The tests of `git_actions` and `tabs::start_tests` take these from here.
#[cfg(test)]
use yori_client::{Size, StartTerminal, Started};

/// The smallest a pane may be made, in cells.
pub const MIN_COLS: u16 = 20;
/// See [`MIN_COLS`].
pub const MIN_ROWS: u16 = 5;
pub use reach::Daemon;

/// The window's model.
pub struct Workspace {
    /// The tabs and splits.
    pub layout: Layout,
    /// Every pane, of every tab.
    pub panes: BTreeMap<PaneId, Pane>,
    /// Device-local embedded Browser panes (Gate M8g).
    pub browsers: super::browser::state::BrowserState,
    /// Every machine the sidebar shows, this one first, with its sessions.
    pub machines: Machines,
    /// Local hardware-isolated sandbox VM state and configuration (M10j).
    pub sandbox: super::sandbox::SandboxModel,
    /// How this machine's daemon is reached.
    pub daemon: Daemon,
    /// This machine's client's connection to its daemon, as last told:
    /// none told yet, lost, or serving.
    pub local_connection: Option<yori_client::Connection>,
    /// Since when each agent has been working, as its title says: from when
    /// this app first saw its spinner.
    pub working_since: HashMap<(MachineId, yori_client::TerminalId), std::time::Instant>,
    /// The other machines a client is kept of, as last said to the bridge.
    kept: Vec<MachineId>,
    /// Machines with tabs open that hold no panes here (cached,
    /// dimmed tabs): kept connected as any machine with a tab is
    /// ([`Workspace::keep_machines`]).
    pub tabbed: std::collections::BTreeSet<MachineId>,
    /// Machines whose sessions changed since the launch cache was last
    /// written.
    pub cache_writes: BTreeSet<MachineId>,
    /// Machines forgotten since the launch cache was last written: their
    /// files there go.
    pub cache_forgets: BTreeSet<MachineId>,
    /// Machines this home no longer dials whose tabs (panes, viewers,
    /// changes views) were open when it forgot them: each
    /// as it was last listed, so its tabs stay where they were, detached,
    /// until the last is closed here, or it is recorded again.
    forgotten: BTreeMap<MachineId, super::machines::MachineView>,
    /// The strip's tabs and this app's edits to the structures.
    strip: tabs::Strip,
    /// Machines whose listings a test holds aside.
    held_listings: held_listings::HeldListings,
    /// What machines have said of ended terminals, for watchers' footers.
    ended_news: ended_footer::EndedNews,
    /// The home folder new sessions start in, and `~` stands for.
    pub home: Option<PathBuf>,
    /// What's wrong in the files the person edits (`settings.toml`,
    /// `keys.toml`, a theme, `layout.json`), shown until they're fixed.
    pub problems: Vec<Said>,
    /// Where typing is drawn before its echo (`local_echo`).
    pub local_echo: LocalEcho,
    /// Whether started terminals stay across reboots (`keep_terminals`).
    pub keep_terminals: bool,
    /// Where clicked links open (`open_links_in`).
    pub open_links_in: super::settings::LinkBrowser,
    /// A newer build was installed over this one; footer asks to reopen.
    pub new_build: bool,
    /// The keys.
    pub keymap: Keymap,
    /// The snippets, and the one being written in Settings.
    pub snippets: Snippets,
    /// The quick actions, and what each surface shows.
    pub quick_actions: quick_actions::QuickActionsRead,
    /// What the client should do next.
    pub effects: Vec<Effect>,
    /// Each window's own: `windows.rs`.
    pub windows: BTreeMap<super::layout::WindowId, WindowState>,
    /// A window to bring forward: one opened, or gone to.
    raise: Option<super::layout::WindowId>,
    /// Goes up with every change a window may show: each
    /// window draws again once the model is newer than what it drew.
    pub version: u64,
    /// The window Add a machine's card was opened over.
    connect_window: Option<super::layout::WindowId>,
    /// The window each terminal is in on this device: `windows.rs`,
    /// [`Workspace::settle_terminal_windows`].
    terminal_windows: HashMap<(MachineId, TerminalId), super::layout::WindowId>,
    /// The pane whose attachment was last told its person looks at it:
    /// [`Workspace::looked_at`] when last told.
    told_looking: BTreeSet<PaneId>,
    /// The layout changed since it was last saved.
    pub layout_changed: bool,
    /// Part 1's tabs from a format 1 `layout.json`, and the one shown,
    /// waiting for this machine's first session list to move them into
    /// the structures.
    before: Option<(Vec<SavedTab>, usize)>,
    /// Whether the layout has been restored (or made fresh).
    restored: bool,
    /// The paste being sent, a few pieces a turn.
    pasting: Option<Pasting>,
    /// How often how a machine is doing changed as its row shows it (its
    /// state, or a round trip that really moved), each drawn:
    /// `state`'s `perf.machine_changes`.
    pub machine_changes: u64,
    /// How many times a folder was given to an editor to open:
    /// `state`'s `editor_opens`, so a test sees at once that one was not.
    pub editor_opens: u64,
    /// The instant answers are sent at, in place of the clock's: a test
    /// that is about the reply budget's rate fixes it.
    #[cfg(test)]
    replies_at: Option<std::time::Instant>,
    /// How every pane's screen is set up (the theme's look, the cursor's default).
    setup: ScreenSetup,
    /// What Jump anywhere picked lately, most recent first (this run only).
    pub recent: Vec<Target>,
    /// The installed extensions, as last read from this device.
    pub extensions: Vec<crate::panel::Extension>,
    /// The settings tab's pane, while it's open: a pane of the
    /// layout with no terminal, which shows the settings form.
    pub settings_tab: Option<PaneId>,
    /// The languages in use, which make what the app says into words.
    pub languages: Arc<Languages>,
    /// The language chosen, while it waits for a font.
    pub language_font: LanguageFont,
    /// The themes there are, `(id, name)`: Yori Dark and Light, then the
    /// person's, for Jump anywhere and the settings tab.
    pub themes: Vec<(String, String)>,
    /// Each machine's folder tree and pins as the sidebar draws them.
    pub files: super::files::Files,
    /// Every viewer's file, by its pane: panes of the layout with
    /// no terminal, this device's own.
    pub viewers: BTreeMap<PaneId, super::viewer::Viewer>,
    /// The viewer tabs, in the order they were opened.
    viewer_tabs: Vec<(TabId, PaneId)>,
    presentation: viewer_splits::Presentation,
    /// The sessions focused lately, most recent first (a pin's new
    /// terminal tab goes to the most recently used session named after it).
    recent_places: Vec<Place>,
    /// Text to put on the clipboard ("Copy path"), for the window.
    pub copy_out: Option<String>,
    /// Add a machine's card: whether it's
    /// open, and its state, kept while the window lives.
    pub connect: Connect,
    /// Each changes view's pane and its state: panes of
    /// the layout with no terminal, each a tab in its session's group.
    pub changes: BTreeMap<PaneId, super::changes::View>,
    /// How every changes view lays out its diff, remembered on this device.
    pub diff_layout: super::changes::DiffLayout,
    /// Each session history tab's pane and its state:
    /// panes of the layout with no terminal, each a tab in its session's
    /// group, this device's own (never in a structure, nor `layout.json`).
    pub history: BTreeMap<PaneId, super::history::View>,
    /// The panes a history tab's Resume started, each with
    /// that tab's pane, until its terminal starts or is refused.
    resumes: BTreeMap<PaneId, PaneId>,
    /// Each machine's worktrees as last listed, and the worktrees tabs
    /// open, by pane: this device's own, never in a structure
    /// nor in `layout.json`.
    pub worktrees: super::worktrees::Tabs,
    /// Each shown pane's branch and diff, and when they're read again
    /// ([`bar`]).
    pub git: super::git::Git,
    /// The agent catalog: the shipped one, and the test
    /// catalog's entries when the harness names one.
    pub catalog: super::catalog::Catalog,
    /// What's installed on each machine, as its last look found.
    pub installs: super::catalog::Installs,
    /// The person's own marks over the catalog's.
    pub own_icons: super::own_icons::OwnIcons,
    /// The catalog agent last seen in each terminal's foreground while it
    /// ran, by its entry's id: a terminal whose program has ended (the
    /// daemon then lists none) is still listed as that agent, exited. Forgotten
    /// when another program runs there, or the terminal is no longer listed.
    agents_seen: HashMap<(MachineId, TerminalId), String>,
    /// Each terminal whose program reported a status of its own while it
    /// ran, by the name it reported (`app`, if any): one that ended so is
    /// still listed as an agent, exited. Forgotten when it runs on with no
    /// record (its program went), or is no longer listed. This app's, in memory.
    reporters_seen: HashMap<(MachineId, TerminalId), String>,
    /// The app's voice: what it reads aloud.
    pub echo: Echo,
    /// Global focus-following microphone pass-through state (M10i).
    pub mic: super::mic::MicModel,
    /// How many times each catalog agent was started on each machine from
    /// this device (`layout.json`): a pin's most-used agent.
    pub agent_starts: BTreeMap<MachineId, BTreeMap<String, u32>>,
    /// The editor a pin's quick action opens (the `editor` setting):
    /// `None` for the catalog's first editor.
    pub editor: Option<String>,
    /// The favourite agent (the `agent` setting): a pin's
    /// agent quick action where it's installed; `None` for the most used.
    pub agent: Option<String>,
    /// The bell's sound (the `bell_sound` setting): a
    /// system sound's name, or `None` for off.
    pub bell_sound: Option<String>,
    /// An agent's sounds and whether they repeat (the `needs_you_sound`,
    /// `finished_sound` and `agent_sound_repeat` settings).
    pub agent_sounds: AgentSounds,
    /// The sounds the bell made, and the terminals waiting to be seen
    /// before they sound again.
    pub sounds: Sounds,
    /// The agents' notifications shown, and what each agent was last
    /// listed as.
    pub notifications: Notifications,
    /// Each terminal whose agent is known only from its title (a catalog
    /// agent with no status record) and rang the bell while not working,
    /// with when: it shows Needs you until its tab is viewed here or its
    /// title shows a spinner again. This app's alone, in memory, as the bell
    /// mark is: never sent to a daemon or shared with another device.
    pub bell_asks: BTreeMap<(MachineId, yori_client::TerminalId), std::time::Instant>,
    /// Which part of the settings tab shows: kept for this run.
    pub settings_section: Section,
    /// The narrow settings tab's section button and its menu.
    pub settings_menu: SectionMenu,
    /// How much of a window's width the content area's margins take
    /// beside the sidebar (the theme's), as the window last told it.
    pub content_margins: f32,
    /// How far the settings tab's App section is scrolled, in logical
    /// pixels: the window holds it within what there is when it draws.
    pub settings_scroll: f32,
    /// How tall the App section's view was when last drawn: a page, for
    /// Page Up and Page Down.
    pub settings_page: f32,
    /// How far the App section could scroll when last drawn.
    pub settings_most: f32,
    /// The settings tab's Machines section.
    pub machine_settings: MachineSettings,
    /// The invites this app made and waits on while it runs, by their ask:
    /// their key codes in memory only.
    pub invitations: BTreeMap<u64, super::share::Invitation>,
    /// Joins waiting to be asked about, after the one asked now.
    pub pending_questions: Vec<super::share::Question>,
    /// The last ask's number (an invite asked of a machine, a person
    /// card's change).
    next_ask: u64,
    /// Who has access to each machine a Share dialog or a person card
    /// wants: `share/access.rs`.
    access_reads: BTreeMap<MachineId, super::share::AccessRead>,
    /// The last read of who has access's number.
    next_read: u64,
    /// The Agents view's tab, while it's open, and its choices.
    pub agents_view: AgentsView,
    /// Every session's chat the app opened, while it runs: `chat.rs`.
    pub chats: super::chat::Chats,
    /// Read-only log cache for helper shells viewed in the side panel.
    pub shells_cache: super::shells::ShellsCache,
    /// First-launch quick start guide still pending until dismissed (`layout.json`).
    pub quick_start_pending: bool,
    /// Whether this device has asked the user to choose a preferred agent (`layout.json`).
    pub preferred_agent_asked: bool,
}

impl Workspace {
    /// Take pending effects after updating what the pane looks at, views, and chat reads.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        self.tell_looking();
        self.note_viewed();
        self.chat_reads();
        self.mic_reconcile();
        std::mem::take(&mut self.effects)
    }
}

#[cfg(test)]
mod remote_only_tests;
#[cfg(test)]
pub(crate) mod tests;
