//! What each pane's bar says (client.md, Pane bar):
//! the program's icon, the state dot and title, what's wrong if anything,
//! the folder, the branch and the diff, who drives when it isn't you,
//! who is here (their avatars, in their colours, at full
//! strength if they look here), and the split, zoom and close buttons;
//! and, in a narrow pane, which of them drop. No fonts here: the UI
//! measures each piece and [`fit`](fn@fit) says what fits.

use super::machines::Reach;
use super::pane::{Announced, Pane, Status};
use super::presence::{self, Avatar};
use super::workspace::Workspace;
use std::path::Path;
use yori_client::git::Status as GitStatus;

mod fit;

pub use fit::{Fit, Widths, fit};

/// The pieces that drop whole as a pane narrows, in the order they drop: the
/// folder first, then the diff, the members, the branch, zoom and split. Before
/// any of them, the bell's mark and "cropped" (part 1's two passing
/// pieces). Close and the chat button never drop.
/// The invite button drops after the branch, before zoom
/// and split: ⌘S still opens the Share dialog.
pub const DROP_ORDER: [Piece; 9] = [
    Piece::Bell,
    Piece::Cropped,
    Piece::Folder,
    Piece::Diff,
    Piece::Members,
    Piece::Branch,
    Piece::Invite,
    Piece::Zoom,
    Piece::Split,
];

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
    /// The members' avatars.
    Members,
    /// The branch.
    Branch,
    /// The invite button.
    Invite,
    /// The zoom button.
    Zoom,
    /// The split button.
    Split,
}

impl Piece {
    /// As `state` names it (`panes[].bar.dropped`).
    pub fn as_str(self) -> &'static str {
        match self {
            Piece::Bell => "bell",
            Piece::Cropped => "cropped",
            Piece::Folder => "folder",
            Piece::Diff => "diff",
            Piece::Members => "members",
            Piece::Branch => "branch",
            Piece::Invite => "invite",
            Piece::Zoom => "zoom",
            Piece::Split => "split",
        }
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
    pub title: String,
    /// What's wrong, if anything, beside the title.
    pub note: Option<String>,
    /// The folder, `~` for home.
    pub folder: Option<String>,
    /// The branch (or the commit, when `HEAD` is detached).
    pub branch: Option<String>,
    /// Lines added and removed in tracked files against `HEAD`.
    pub diff: Option<(u64, u64)>,
    /// Commits ahead of and behind its upstream (not drawn: the branch
    /// switcher's).
    pub ahead_behind: Option<(u32, u32)>,
    /// The branch and diff are last values from a machine that isn't
    /// answering: drawn dimmed.
    pub stale: bool,
    /// Who drives, in the hand-off board's words (D26):
    /// "kai drives · ask" (an Editor), "kai drives · take" (an Owner),
    /// "kai drives" (a Viewer), "asked kai ·
    /// cancel" while asking, "you drive · hand back" while others watch,
    /// "nobody drives · type to drive", nothing while you drive alone;
    /// while keys typed went nowhere, "kai drives: your keys go nowhere ·
    /// ⌘J take" for 3 s. All of it, the link's word included.
    pub driver: Option<String>,
    /// The word of [`Bar::driver`] that is a link (its last, after " · "),
    /// doing what ⌘J does: "ask", "take", "cancel", "hand back".
    pub link: Option<String>,
    /// [`Bar::driver`] is said in the needs-you colour: keys typed went
    /// nowhere.
    pub needs_you: bool,
    /// [`Bar::driver`] said shorter, its link kept, for a bar too narrow
    /// for it: "mia drives · ⌘J take".
    pub short: Option<String>,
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
    pub cropped: Option<String>,
    /// The pane fills its tab.
    pub zoomed: bool,
    /// The zoom button is drawn: the pane's tab has more than one pane in
    /// a session whose panes stay put (a shared one), or it is zoomed.
    pub zoomable: bool,
    /// The "Move pane to a tab of its own" button is drawn in the zoom
    /// button's place: a pane of a solo session's split, not zoomed.
    pub to_tab: bool,
    /// The pane lifts when its bar is dragged, or why
    /// not: a shared session's panes stay in their tabs.
    pub movable: Result<(), String>,
    /// Dragged onto a strip by its bar, its terminal goes to a private
    /// session: a shared session's pane, for an Owner.
    pub private: bool,
    /// The invite button is drawn ("Invite people ⌘S"): a
    /// session's pane on a machine this home is an Owner of. Never in a
    /// session shared with you.
    pub invite: bool,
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
    pub fn more_tooltip(&self) -> String {
        let names: Vec<String> = self.people[self.drawn().len()..]
            .iter()
            .map(|a| if a.you { "you".to_string() } else { a.name.clone() })
            .collect();
        format!("and {}", names.join(", "))
    }

    /// The diff as drawn, `+48 −12`.
    pub fn diff_text(&self) -> Option<String> {
        self.diff.map(|(a, r)| format!("+{a} −{r}"))
    }
}

/// What `pane`'s bar says of who drives (D26), with
/// `shared`: anyone else watches it. The words, and the link's word.
pub fn control(w: &Workspace, pane: &Pane, shared: bool) -> (Option<String>, Option<String>, bool, Option<String>) {
    let live = matches!(pane.status, Status::Live);
    let viewer = w.watches_only(pane);
    if let Some(a) = pane.announcement().filter(|a| a.needs_you && live) {
        return announced(a, viewer);
    }
    if !live {
        return (None, None, false, None);
    }
    who_drives(w, pane, shared, viewer)
}

/// What the bar says of who drives `pane`, live: nothing while you drive
/// it alone.
fn who_drives(
    w: &Workspace,
    pane: &Pane,
    shared: bool,
    viewer: bool,
) -> (Option<String>, Option<String>, bool, Option<String>) {
    match &pane.presence.driver {
        Some(d) if d.is_you && shared => linked("you drive".into(), "hand back"),
        Some(d) if d.is_you => (None, None, false, None),
        Some(d) => someone_drives(w, pane, &d.name, viewer),
        None if viewer => (Some("nobody drives".into()), None, false, None),
        None => (Some("nobody drives · type to drive".into()), None, false, None),
    }
}

/// What the bar says while keys typed went nowhere: `a`, in the needs-you
/// colour.
fn announced(a: &Announced, viewer: bool) -> (Option<String>, Option<String>, bool, Option<String>) {
    // Its last word ("ask", "take") is still the link: the way out.
    let link = ["ask", "take"].into_iter().find(|l| !viewer && a.text.ends_with(&format!(" {l}")));
    (Some(a.text.clone()), link.map(str::to_string), true, a.short.clone())
}

/// What the bar says while someone else, `name`, drives `pane`: what this
/// person may do about it is its link.
fn someone_drives(
    w: &Workspace,
    pane: &Pane,
    name: &str,
    viewer: bool,
) -> (Option<String>, Option<String>, bool, Option<String>) {
    let name = someone(name);
    if pane.is_asking() {
        return linked(format!("asked {name}"), "cancel");
    }
    if viewer {
        return (Some(format!("{name} drives")), None, false, None);
    }
    if w.role_in_pane(pane) == Some(yori_client::Role::Editor) {
        return linked(format!("{name} drives"), "ask");
    }
    linked(format!("{name} drives"), "take")
}

/// A person's name, or "someone" for one not known.
fn someone(name: &str) -> String {
    if name.is_empty() { "someone".to_string() } else { name.to_string() }
}

/// `words`, then " · " and `link`, the link's word.
fn linked(words: String, link: &str) -> (Option<String>, Option<String>, bool, Option<String>) {
    (Some(format!("{words} · {link}")), Some(link.to_string()), false, None)
}

/// What `pane`'s bar shows in `w`.
pub fn bar(w: &Workspace, pane: &Pane) -> Bar {
    let local = w.machines.local_id();
    let machine = w.machines.get(&pane.machine);
    let owns = machine.is_some_and(|m| !m.is_shared());
    let git = git_status(w, pane, owns);
    let stale = machine.is_some_and(|m| matches!(m.reach, Reach::NotAnswering | Reach::Offline { .. }));
    let session = session_people(w, pane);
    let people = presence::avatars(&pane.presence.watchers, &pane.presence.looking, &session, &pane.machine, local);
    // A pane only you are in shows no avatars and no ring.
    let shared = people.iter().any(|a| !a.you);
    let driver_colour = driver_colour(pane, &people, &session);
    let people = if shared { people } else { Vec::new() };
    let ring = ring(pane, shared, driver_colour);
    let (driver, link, needs_you, short) = control(w, pane, shared);
    // A pane of a split, and whether it may leave it.
    let split = w.layout.tab_of(pane.id).is_some_and(|t| t.root.panes().len() > 1);
    let movable = w.movable(pane.id);
    let zoomed = w.win().zoomed == Some(pane.id);
    Bar {
        icon: icon(w, pane),
        title: title(w, pane),
        note: pane.note(),
        folder: pane.folder.as_deref().map(|f| w.short_folder(&pane.machine, f)),
        branch: git.and_then(branch),
        diff: git.map(|s| (s.added, s.removed)),
        ahead_behind: git.filter(|s| s.upstream.is_some()).map(|s| (s.ahead, s.behind)),
        stale,
        driver,
        link,
        needs_you,
        short,
        driver_colour,
        people,
        ring,
        bell: pane.bell_shown(),
        cropped: pane.is_cropped().then(|| format!("screen is {}, cropped", pane.terminal_size)),
        zoomed,
        zoomable: zoomed || (split && movable.is_err()),
        to_tab: !zoomed && split && movable.is_ok(),
        movable,
        private: w.goes_private(pane.id),
        invite: pane.session.is_some() && pane.terminal.is_some() && owns,
    }
}

/// The last read of `pane`'s repository: git only for a machine this
/// home owns (`owns`), as a member's panes show no branch or diff, and
/// the daemon would refuse the read anyway.
fn git_status<'a>(w: &'a Workspace, pane: &Pane, owns: bool) -> Option<&'a GitStatus> {
    pane.folder.as_deref().filter(|_| owns).and_then(|f| w.git.status(&pane.machine, Path::new(f)))
}

/// The branch, or the commit's first 7 characters when `HEAD` is detached.
fn branch(git: &GitStatus) -> Option<String> {
    git.branch.clone().or_else(|| git.head.as_ref().map(|h| h.chars().take(7).collect()))
}

/// The colour of who drives `pane`, when it isn't you: theirs as their
/// avatar among `people` has it (the driver watches it).
fn driver_colour(pane: &Pane, people: &[Avatar], session: &[(yori_client::Fingerprint, String)]) -> Option<usize> {
    let driver_key = pane
        .presence
        .driver
        .as_ref()
        .filter(|d| !d.is_you)
        .and_then(|d| d.fingerprint.or_else(|| yori_client::Fingerprint::parse(pane.machine.as_str())));
    driver_key.map(|k| match people.iter().find(|a| a.key == Some(k)) {
        Some(a) => a.colour,
        None => presence::colour_of(&k, session),
    })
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
fn title(w: &Workspace, pane: &Pane) -> String {
    match w.connect.run.as_ref().filter(|r| r.pane == pane.id) {
        Some(run) => format!("Adding {}", run.dest),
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

/// Everyone in `pane`'s session, as its machine's listing has them: whom
/// colours and initials are worked out among.
pub fn session_people(w: &Workspace, pane: &Pane) -> Vec<(yori_client::Fingerprint, String)> {
    let session = pane.session.as_ref().and_then(|id| w.sessions_of(&pane.machine).iter().find(|s| &s.id == id));
    session.map(|s| presence::session_people(s, &pane.machine)).unwrap_or_default()
}

#[cfg(test)]
mod tests;
