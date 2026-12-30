//! What each pane's bar says (client.md, Pane bar):
//! the program's icon, the state dot and title, what's wrong if anything,
//! the folder, the branch and the diff, the ports its programs listen on,
//! who drives when it isn't you,
//! who is here (their avatars, in their colours, at full
//! strength if they look here), and the split, zoom and close buttons;
//! and, in a narrow pane, which of them drop. No fonts here: the UI
//! measures each piece and [`fit`](fn@fit) says what fits.

use super::machines::Reach;
use super::pane::{Pane, Remark, SeenPane, Status};
use super::presence::{self, Avatar};
use super::workspace::Workspace;
use crate::language::messages::panes;
use crate::language::{Said, Theirs};
use std::path::Path;
use yori_client::git::Status as GitStatus;

mod control;
mod fit;
pub(crate) use fit::fit_in_order;
mod people;
pub mod ports;

pub use fit::{Fit, Widths, fit};
pub use people::{asker, people, session_people};
use people::{driver_colour, shown_people, watching};

/// The pieces that drop whole as a pane narrows, in the order they drop: the
/// folder first, then the diff, the members, the port chips, the branch,
/// zoom and split. Before
/// any of them, the bell's mark and "cropped" (part 1's two passing
/// pieces). Close and the chat button never drop.
/// The invite button drops after the branch, before zoom
/// and split: ⌘S still opens the Share dialog.
pub const DROP_ORDER: [Piece; 14] = [
    Piece::Bell,
    Piece::Cropped,
    Piece::Folder,
    Piece::Diff,
    Piece::QuickActionsInline,
    Piece::Members,
    Piece::Ports,
    Piece::Branch,
    Piece::Mic,
    Piece::Invite,
    Piece::QuickActionsMenu,
    Piece::Browser,
    Piece::Zoom,
    Piece::Split,
];

/// The least share of a bar's width kept for the title before pieces
/// drop: a wider title shortens down to this share first, and only once
/// it would be pushed below it do pieces drop in [`DROP_ORDER`].
pub const TITLE_LEAST_SHARE: f32 = 1.0 / 3.0;

/// The fewest characters the title shortens to, its ellipsis apart.
pub const TITLE_LEAST: usize = 8;

/// The most people drawn as avatars; the rest are "+N".
pub const MEMBERS_DRAWN: usize = presence::DRAWN;

/// The ring around a shared pane (the hand-off board's
/// 2 px inset ring).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    /// Someone else drives it: their colour (the theme's `[members]`
    /// entry) at 33%.
    Driver(usize),
    /// You drive it while anyone else watches: the accent at 40%.
    You,
}

/// A piece of the bar that can drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Piece {
    /// The bell's brief mark.
    Bell,
    /// "screen is 120×40, cropped".
    Cropped,
    /// The folder.
    Folder,
    /// The diff counts.
    Diff,
    /// Custom quick actions drawn inline on the action track.
    QuickActionsInline,
    /// The members' avatars.
    Members,
    /// The port chips, and "+N" past two.
    Ports,
    /// The branch.
    Branch,
    /// The microphone button (never drops while live).
    Mic,
    /// The invite button.
    Invite,
    /// The single `⚡` quick-actions popover trigger left when inline actions drop.
    QuickActionsMenu,
    /// The split-browser button beside split.
    Browser,
    /// The zoom button.
    Zoom,
    /// The split button.
    Split,
}

impl Piece {
    /// As `state` names it (`panes[].bar.dropped`).
    pub fn as_str(self) -> &'static str {
        const NAMES: [&str; 14] = [
            "bell",
            "cropped",
            "folder",
            "diff",
            "quick_actions_inline",
            "members",
            "ports",
            "branch",
            "mic",
            "invite",
            "quick_actions_menu",
            "browser",
            "zoom",
            "split",
        ];
        NAMES[self as usize]
    }
}

/// The program's icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Icon {
    /// The neutral terminal icon (a rounded box with a prompt chevron):
    /// a plain shell, or any program the catalog doesn't know.
    Terminal,
    /// A catalog program's mark: our own,
    /// its letters on a rounded square, dulled as the bar draws it.
    Mark {
        /// Its catalog id.
        id: String,
        /// The program, as the UI names it (its tooltip).
        name: String,
        /// The mark, dulled for the bar.
        mark: super::catalog::Mark,
    },
}

/// What the bar shows of a pane, before fitting.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// The icon.
    pub icon: Icon,
    /// The title: the program's, else its command.
    pub title: Said,
    /// What's wrong, if anything, beside the title.
    pub note: Option<Said>,
    /// The folder, `~` for home.
    pub folder: Option<String>,
    /// The branch (or the commit, when `HEAD` is detached).
    pub branch: Option<String>,
    /// Lines added and removed in tracked files against `HEAD`.
    pub diff: Option<(u64, u64)>,
    /// The ports its terminal's programs listen on, as its machine's daemon
    /// tells them: for an Owner of the machine only, none in a session
    /// shared with you.
    pub ports: Vec<ports::PortChip>,
    /// Commits ahead of and behind its upstream (not drawn: the branch
    /// switcher's).
    pub ahead_behind: Option<(u32, u32)>,
    /// The branch, diff and port chips are last values from a machine
    /// that isn't answering: drawn dimmed.
    pub stale: bool,
    /// Who drives, in the hand-off board's words (D26):
    /// "kai drives · ask" (an Editor), "kai drives · take" (an Owner),
    /// "kai drives" (a Viewer), "asked kai ·
    /// cancel" while asking, "you drive · hand back" while others watch,
    /// "nobody drives · type to drive", nothing while you drive alone;
    /// while keys typed went nowhere, "kai drives: your keys go nowhere ·
    /// ⌘J take" for 3 s. Its offer does what ⌘J does.
    pub driver: Option<Remark>,
    /// [`Bar::driver`] is said in the needs-you colour: keys typed went
    /// nowhere.
    pub needs_you: bool,
    /// The colour of who drives, when it isn't this pane (its dot, dulled).
    pub driver_colour: Option<usize>,
    /// Everyone watching its terminal, one avatar per person, in the order
    /// of their connections (which stays while they are connected), you
    /// last; none when only you are here.
    pub people: Vec<Avatar>,
    /// The ring around the pane, when it is shared.
    pub ring: Option<Ring>,
    /// The bell's mark is shown.
    pub bell: bool,
    /// "screen is 120×40, cropped".
    pub cropped: Option<Said>,
    /// The pane fills its tab.
    pub zoomed: bool,
    /// The zoom button is drawn: the pane's tab has more than one pane in
    /// a session whose panes stay put (a shared one), or it is zoomed.
    pub zoomable: bool,
    /// The "Move pane to a new tab" button is drawn in the zoom
    /// button's place: a pane of a solo session's split, not zoomed.
    pub to_tab: bool,
    /// The pane lifts when its bar is dragged, or why
    /// not: a shared session's panes stay in their tabs.
    pub movable: Result<(), Said>,
    /// Dragged onto a strip by its bar, its terminal goes to a private
    /// session: a shared session's pane, for an Owner.
    pub private: bool,
    /// The invite button is drawn ("Invite people ⌘S"): a
    /// session's pane on a machine this home is an Owner of. Never in a
    /// session shared with you.
    pub invite: bool,
    /// The pane's microphone pass-through button state (`None` on local
    /// terminals or machines without `"mic"`).
    pub mic: Option<super::mic::MicState>,
}

impl Bar {
    /// The avatars drawn (at most [`MEMBERS_DRAWN`]).
    pub fn drawn(&self) -> &[Avatar] {
        &self.people[..self.people.len().min(MEMBERS_DRAWN)]
    }

    /// How many people are past those drawn: "+N".
    pub fn more(&self) -> usize {
        self.people.len().saturating_sub(MEMBERS_DRAWN)
    }

    /// What "+N"'s tooltip says: who they are.
    pub fn more_tooltip(&self) -> Said {
        presence::and_more(&self.people[self.drawn().len()..])
    }

    /// The diff as drawn, `+48 −12`.
    pub fn diff_text(&self) -> Option<String> {
        self.diff.map(|(a, r)| format!("+{a} −{r}"))
    }
}

/// What `pane`'s bar shows in `w`.
pub fn bar(w: &Workspace, pane: &SeenPane) -> Bar {
    let machine = w.machines.get(&pane.machine);
    let owns = machine.is_some_and(|m| !m.is_shared());
    let git = git_status(w, pane, owns);
    let stale = machine.is_some_and(|m| matches!(m.reach, Reach::NotAnswering | Reach::Offline { .. }));
    let session = session_people(w, pane);
    let everyone = watching(w, pane);
    let driver_colour = driver_colour(pane, &everyone, &session);
    // A pane only you are in shows no avatars and no ring.
    let people = shown_people(everyone);
    let shared = !people.is_empty();
    let ring = ring(pane, shared, driver_colour);
    let lost_keys = control::lost_keys(pane);
    let needs_you = lost_keys.is_some();
    let driver = lost_keys.or_else(|| control::who_drives(w, pane, shared));
    // A pane of a split, and whether it may leave it.
    let split = w.layout.tab_of(pane.id).is_some_and(|t| w.terminal_count(t) > 1);
    let movable = w.movable(pane.id);
    let zoomed = w.win().zoomed == Some(pane.id);
    Bar {
        icon: icon(w, pane),
        title: title(w, pane),
        note: pane.note(),
        folder: pane.folder.as_deref().map(|f| w.short_folder(&pane.machine, f)),
        branch: git.and_then(branch),
        diff: git.map(|s| (s.added, s.removed)),
        ports: port_chips(w, pane, owns),
        ahead_behind: git.filter(|s| s.upstream.is_some()).map(|s| (s.ahead, s.behind)),
        stale,
        driver,
        needs_you,
        driver_colour,
        people,
        ring,
        bell: pane.bell_shown(),
        cropped: pane.is_cropped().then(|| panes::cropped(Theirs::number(pane.terminal_size)).into()),
        zoomed,
        zoomable: zoomed || (split && movable.is_err()),
        to_tab: !zoomed && split && movable.is_ok(),
        movable,
        private: w.goes_private(pane.id),
        invite: pane.session.is_some() && pane.terminal.is_some() && owns,
        mic: w.mic_pane_state(pane),
    }
}

/// The last read of `pane`'s repository: git only for a machine this
/// home owns (`owns`), as a member's panes show no branch or diff, and
/// the daemon would refuse the read anyway.
fn git_status<'a>(w: &'a Workspace, pane: &Pane, owns: bool) -> Option<&'a GitStatus> {
    pane.folder.as_deref().filter(|_| owns).and_then(|f| w.git.status(&pane.machine, Path::new(f)))
}

/// The chips of the ports `pane`'s terminal listens on, for an Owner of
/// its machine (`owns`): the daemon tells no one else.
fn port_chips(w: &Workspace, pane: &Pane, owns: bool) -> Vec<ports::PortChip> {
    let listed = pane.terminal.as_ref().filter(|_| owns).and_then(|id| w.listed(&pane.machine, id));
    listed.map(|t| ports::port_chips(&t.ports, &pane.machine, &w.machines.forwards, &w.catalog)).unwrap_or_default()
}

/// The branch, or the commit's first 7 characters when `HEAD` is detached.
fn branch(git: &GitStatus) -> Option<String> {
    git.branch.clone().or_else(|| git.head.as_ref().map(|h| h.chars().take(7).collect()))
}

/// The ring around `pane`, when it is shared. A person is their key
/// (D26): every window of this home's drives with this one, so the daemon
/// says it is this one.
fn ring(pane: &Pane, shared: bool, driver_colour: Option<usize>) -> Option<Ring> {
    match &pane.presence.driver {
        Some(d) if shared && d.is_you => Some(Ring::You),
        Some(_) if shared => driver_colour.map(Ring::Driver),
        _ => None,
    }
}

/// The title: an SSH run's pane is named for what it does, not its
/// command line.
fn title(w: &Workspace, pane: &Pane) -> Said {
    match w.connect.run.as_ref().filter(|r| r.pane == pane.id) {
        Some(run) => panes::adding(Theirs::address(&run.dest)).into(),
        None => pane.shown_title(),
    }
}

/// The program's icon: the catalog's mark for a program it knows, else
/// the terminal icon, while its program runs: the daemon's
/// foreground program matched to [`Workspace::catalog`].
pub fn icon(w: &Workspace, pane: &Pane) -> Icon {
    let program = match &pane.program {
        Some(p) if matches!(pane.status, Status::Live | Status::Unreachable | Status::Attaching) => p,
        _ => return Icon::Terminal,
    };
    match w.catalog.find(program).filter(|e| e.has_terminal_mark()) {
        Some(e) => Icon::Mark { id: e.id.clone(), name: e.name.clone(), mark: e.mark.dulled() },
        None => Icon::Terminal,
    }
}

#[cfg(test)]
mod tests;
