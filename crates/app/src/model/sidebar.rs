//! The sidebar's rows, in order, each with its place:
//! the machines, unlabelled (this machine, then the others); under each,
//! its pins and groups with the sessions in their folders, its other
//! sessions, and its folder tree when shown; "Shared
//! with you", and "Agents". Built from the model alone, so what is listed,
//! in what order and how far down, is tested without a window; `ui::scene`
//! draws only the rows in view (a thousand rows cost what thirty do).
//!
//! Heights and gaps, the app's look: rows 30 px, a session's terminals 26 px, sections 14 px apart.

use super::blocks::{LayoutPiece, pieces};
use super::files::{Listed, Top, Tree};
use super::folder_rows::{Shows, Walked, walk, walk_flat};
use super::machines::{KeptUnseen, MAX_SESSION_ROWS, MachineId, MachineView};
use super::settings::FolderMode;
use super::workspace::Workspace;
use crate::model::machines::SessionView;
use yori_client::{GroupId, PinId, Pinned, TerminalId};

mod agents_panel;
mod list_rows;
mod row;
mod row_words;

pub(crate) use agents_panel::rail_agents;
use agents_panel::rows_of_agents;
pub use agents_panel::{agent_rows, agents};
pub use list_rows::{ListRows, Rows};
pub use row::{Row, Section};
pub use row_words::{
    Meta, SessionLook, address, clean_title, heading, is_spinner, machine_two_lines, session_look, session_meta,
    session_state, shared_meta, state_words, terminal_line, terminal_meta, thousands, title_working, working_for,
};

/// A terminal of a session, as the sidebar lists it.
type ListedTerminal<'a> = (&'a SessionView, &'a yori_client::Terminal);

/// One row and its place, in logical pixels from the top of the
/// sidebar's scrolled rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The row.
    pub row: Row,
    /// Its top.
    pub y: f32,
    /// Its height.
    pub h: f32,
    /// It is under its machine (indented; no guide line).
    pub tree: bool,
    /// How much further it is indented: a session under a pin, one level more
    /// under a pin in a group.
    pub indent: f32,
}

/// A machine or session row (tighter than at first: the sidebar's
/// rows 4 px shorter, its gaps smaller).
pub const ROW: f32 = 30.0;
/// A session's terminal, under it.
pub const TERMINAL_ROW: f32 = 26.0;
/// A row whose words say what's wrong at length, on a second line under
/// its name (a machine that doesn't trust this one, a session lost but
/// kept), so they're never cut.
pub const TALL_ROW: f32 = 42.0;
/// Between sections.
pub const SECTION_GAP: f32 = 12.0;
/// A section label's height: 8 px above, 11 px capitals, 4 px below.
pub const LABEL: f32 = LABEL_ABOVE + 14.0 + 4.0;
/// Above a section label's capitals.
pub const LABEL_ABOVE: f32 = 8.0;
/// The agents section's label.
pub const AGENTS_LABEL: f32 = LABEL;
/// A state's group in the agents section: the label, 2 px below.
pub const GROUP_LABEL: f32 = 14.0 + 2.0;
/// Above each group but the first, which sits right under "Agents" (M5n).
pub const GROUP_GAP: f32 = 6.0;
/// "Sessions" under a machine: 8 px above, the label, 2 px below.
pub const SESSIONS_LABEL: f32 = 8.0 + 14.0 + 2.0;
/// Between rows of a section.
pub const ROW_GAP: f32 = 2.0;
/// Between rows on a tree guide.
pub const TREE_GAP: f32 = 1.0;
/// Above every machine's row but the first.
pub const MACHINE_GAP: f32 = 8.0;
/// A pin's or a group's row (26 px).
pub const PIN_ROW: f32 = 26.0;
/// Each entry of the tree (the board's 26 px).
pub const FOLDER_ROW: f32 = 26.0;
/// How far each level of the tree is indented (narrower).
pub const INDENT: f32 = 12.0;
/// How far a row is set in under the row it belongs to (narrower than at first): a
/// pin in a group, a session's terminals, a session under a pin (changed from
/// lined up with the pin, so it doesn't read as the pin's sibling). A machine's
/// rows aren't set in (its row is a header).
pub const CHILD: f32 = 12.0;

/// Between a card's sides and foot and the fills of the rows on it.
pub const CARD_PADDING: f32 = 6.0;

/// The footer: 12 px above it, its rounded box and 16 px under it (a
/// floating card's 10 px inset and 6 px padding).
pub const FOOTER: f32 = 12.0 + FOOTER_BOX + 16.0;
/// The footer's box: this machine's avatar, name and status, "Add a
/// machine" and the settings gear.
pub const FOOTER_BOX: f32 = 48.0;

/// Every row, top to bottom, and the height of them all. Sections that
/// would be empty aren't drawn.
pub fn rows(w: &Workspace) -> (Vec<Placed>, f32) {
    machine_rows(w, Under { pieces: pieces::MACHINES, home: w.outside().shows_files() })
}

#[derive(Clone, Copy)]
struct Under<'a> {
    pieces: &'a [LayoutPiece],
    /// A files block always opens the home tree.
    home: bool,
}

fn machine_rows(w: &Workspace, under: Under<'_>) -> (Vec<Placed>, f32) {
    let mut out = Vec::new();
    let mut y = 0.0;
    for m in w.machines.visible_owned() {
        if !out.is_empty() {
            y += MACHINE_GAP;
        }
        let h = if machine_two_lines(m) { TALL_ROW } else { ROW };
        out.push(Placed { row: Row::Machine(m.id.clone()), y, h, tree: false, indent: 0.0 });
        y += h + ROW_GAP;
        if !w.machines.is_collapsed(&m.id) {
            under_machine(&mut out, &mut y, w, m, under);
        }
    }
    if under.pieces.contains(&LayoutPiece::Sessions) {
        shared_with_this_device(&mut out, &mut y, w);
    }
    (out, y)
}

/// A pin owns its matching sessions only where both sections are present.
fn under_machine(out: &mut Vec<Placed>, y: &mut f32, w: &Workspace, m: &MachineView, under: Under<'_>) {
    use LayoutPiece::*;
    machine_kept_unseen(out, y, m);
    let nested = under.pieces.contains(&Pins) && under.pieces.contains(&Sessions);
    let by_pin = nested.then(|| w.terminal_pins(&m.id));
    for piece in under.pieces {
        match piece {
            Folders if under.home || w.folders_shown(&m.id) => machine_folders(out, y, w, m),
            Pins => machine_pins(out, y, w, m, by_pin.as_ref()),
            Sessions => {
                let mut rest = terminals_listed(w, m);
                if let Some(pinned) = &by_pin {
                    rest.retain(|(_, t)| !pinned.contains_key(&t.id));
                }
                machine_sessions(out, y, m, &rest);
            }
            _ => {}
        }
    }
}

/// The terminals of `m` its rows are for.
fn terminals_listed<'a>(w: &Workspace, m: &'a MachineView) -> Vec<ListedTerminal<'a>> {
    let all = m.sessions.iter().flat_map(|s| s.terminals.iter().map(move |t| (s, t)));
    all.filter(|(s, t)| listed_here(w, m, s, t)).collect()
}

/// The sessions others share with this device, under their own label.
fn shared_with_this_device(out: &mut Vec<Placed>, y: &mut f32, w: &Workspace) {
    let shared: Vec<Row> = w
        .machines
        .shared()
        .flat_map(|m| m.shared_sessions().into_iter().map(move |r| (m, r)))
        .map(|(m, r)| Row::Shared { machine: m.id.clone(), session: r.session })
        .collect();
    if shared.is_empty() {
        return;
    }
    *y += SECTION_GAP - ROW_GAP;
    out.push(Placed { row: Row::Section(Section::Shared), y: *y, h: LABEL, tree: false, indent: 0.0 });
    *y += LABEL;
    for row in shared {
        out.push(Placed { row, y: *y, h: ROW, tree: false, indent: 0.0 });
        *y += ROW + ROW_GAP;
    }
}

/// Whether the current window's sidebar lists terminal `t` of session `s`
/// of `m`: never a helper hidden behind its parent; and (by terminal) with
/// several windows, only those shown in it, and those shown nowhere as their
/// session is.
fn listed_here(w: &Workspace, m: &MachineView, s: &SessionView, t: &yori_client::Terminal) -> bool {
    if w.helper_hidden(&m.id, s, t) {
        return false;
    }
    w.layout.windows().len() < 2 || w.lists_terminal(&super::machines::Place::new(m.id.clone(), s.id.clone()), &t.id)
}

/// What a machine keeps unseen, first under it, if anything.
fn machine_kept_unseen(out: &mut Vec<Placed>, y: &mut f32, m: &MachineView) {
    let kept = KeptUnseen::of(m);
    if kept.words().is_some() {
        place(out, y, Row::KeptUnseen { machine: m.id.clone(), kept }, TERMINAL_ROW, 0.0);
    }
}

/// A machine's pins and groups (always,
/// no "Pinned" label), each pin followed by the sessions in its folder where
/// they are listed (`by_pin`), a collapsed group's hidden with its pins.
fn machine_pins(
    out: &mut Vec<Placed>,
    y: &mut f32,
    w: &Workspace,
    m: &MachineView,
    by_pin: Option<&std::collections::HashMap<TerminalId, PinId>>,
) {
    let tree = w.files.trees.get(&m.id);
    let pin_rows = |out: &mut Vec<Placed>, y: &mut f32, p: &yori_client::Pin, group: Option<GroupId>| {
        let open = tree.is_some_and(|t| t.is_open(p.id));
        let row = Row::Pin { machine: m.id.clone(), pin: p.id, folder: p.folder.clone(), group, open };
        place(out, y, row, PIN_ROW, 0.0);
        let under: Vec<ListedTerminal<'_>> = m
            .sessions
            .iter()
            .flat_map(|s| s.terminals.iter().map(move |t| (s, t)))
            .filter(|(s, t)| listed_here(w, m, s, t))
            .filter(|(_, t)| by_pin.is_some_and(|by_pin| by_pin.get(&t.id) == Some(&p.id)))
            .collect();
        // Set in under its pin, so it reads as the pin's (it lined up with the
        // pin): its files first when open, then its sessions.
        let indent = if group.is_some() { 2.0 * CHILD } else { CHILD };
        if let Some(tree) = tree.filter(|_| open) {
            let folder = p.folder.display().to_string();
            let target = PinTree { m, tree, pin: p.id, folder: &folder, indent };
            pin_folder_rows(out, y, w, target);
        }
        session_rows(out, y, m, &under, SetIn { pin: Some(p.id), indent });
    };
    for item in &w.shown_pins(&m.id) {
        match item {
            Pinned::Pin(p) => pin_rows(out, y, p, None),
            Pinned::Group(g) => {
                let collapsed = w.files.collapsed.contains(&(m.id.clone(), g.id));
                let row = Row::Group { machine: m.id.clone(), group: g.id, name: g.name.clone(), collapsed };
                place(out, y, row, PIN_ROW, 0.0);
                if !collapsed {
                    for p in &g.pins {
                        pin_rows(out, y, p, Some(g.id));
                    }
                }
            }
        }
    }
}

/// One row under a machine, `indent` further in, then the gap under it.
fn place(out: &mut Vec<Placed>, y: &mut f32, row: Row, h: f32, indent: f32) {
    out.push(Placed { row, y: *y, h, tree: true, indent });
    *y += h + TREE_GAP;
}

/// A machine's folder browser: its default or browsed folder's contents, with
/// a breadcrumb path in Browse mode and a `"Go to ~"` action when a non-home
/// folder cannot be listed.
fn machine_folders(out: &mut Vec<Placed>, y: &mut f32, w: &Workspace, m: &MachineView) {
    let Some(tree) = w.files.trees.get(&m.id).filter(|t| t.open) else { return };
    let current = w.active_folder(&m.id);
    let browse = w.files.folder_mode == FolderMode::Browse;
    if browse {
        let row = Row::FolderNav { machine: m.id.clone(), pin: None, current: current.clone() };
        place(out, y, row, FOLDER_ROW, 0.0);
    }
    tree_rows(out, y, m, tree, TreeStart { pin: None, folder: &current, indent: 0.0, browse });
    if !current.is_empty() && matches!(tree.listing(&current), Some(Listed::Failed(_))) {
        place(out, y, Row::EntryGoHome { machine: m.id.clone(), pin: None, depth: 0 }, FOLDER_ROW, 0.0);
    }
}

struct PinTree<'a> {
    m: &'a MachineView,
    tree: &'a Tree,
    pin: PinId,
    folder: &'a str,
    indent: f32,
}

/// An open pin's folder rows: in Browse mode with a breadcrumb path from the
/// pin's folder; in Tree mode as an inline expandable tree.
fn pin_folder_rows(out: &mut Vec<Placed>, y: &mut f32, w: &Workspace, target: PinTree<'_>) {
    let PinTree { m, tree, pin, folder: pin_folder, indent } = target;
    let browse = w.files.folder_mode == FolderMode::Browse;
    let current = if browse {
        w.active_pin_folder(&m.id, pin).unwrap_or_else(|| pin_folder.to_string())
    } else {
        pin_folder.to_string()
    };
    if browse {
        let row = Row::FolderNav { machine: m.id.clone(), pin: Some(pin), current: current.clone() };
        place(out, y, row, FOLDER_ROW, indent);
    }
    tree_rows(out, y, m, tree, TreeStart { pin: Some(pin), folder: &current, indent, browse });
}

/// Where one of a machine's trees starts: the folder tree at its active root,
/// or an open pin's at its folder; how far its rows are set in; and whether
/// Browse mode draws only immediate entries.
struct TreeStart<'a> {
    pin: Option<PinId>,
    folder: &'a str,
    indent: f32,
    browse: bool,
}

/// The rows of one of `m`'s trees, from where `start` says.
fn tree_rows(out: &mut Vec<Placed>, y: &mut f32, m: &MachineView, tree: &Tree, start: TreeStart) {
    let TreeStart { pin, folder, indent, browse } = start;
    let top = pin.map_or(Top::Home, Top::Pin);
    let machine = || m.id.clone();
    let mut emit = |walked: Walked| {
        let row = match walked {
            Walked::Entry { path, name, folder, expanded, depth } => {
                Row::Entry { machine: machine(), pin, path, name, folder, expanded, depth }
            }
            Walked::More { folder, hidden, depth } => Row::EntryMore { machine: machine(), pin, folder, hidden, depth },
            Walked::Note { folder, text, depth } => Row::EntryNote { machine: machine(), pin, folder, text, depth },
        };
        place(out, y, row, FOLDER_ROW, indent);
    };
    let shows = Dotfiles { shown: tree.hidden };
    if browse {
        walk_flat(tree, top, folder, &shows, &mut emit);
    } else {
        walk(tree, top, folder, &shows, &mut emit);
    }
}

/// The sidebar's folders show hidden entries (names starting with `.`)
/// only after the eye on the machine's row.
struct Dotfiles {
    shown: bool,
}

impl Shows for Dotfiles {
    fn lists(&self, name: &str) -> bool {
        self.shown || !name.starts_with('.')
    }
}

/// A machine's terminals not under a pin.
fn machine_sessions(out: &mut Vec<Placed>, y: &mut f32, m: &MachineView, terminals: &[ListedTerminal<'_>]) {
    session_rows(out, y, m, terminals, SetIn { pin: None, indent: 0.0 });
}

/// Where a machine's terminal rows go: under a pin, if they are, and how far
/// further in.
struct SetIn {
    pin: Option<PinId>,
    indent: f32,
}

/// `terminals` of a machine, each a flat row of its own (at most
/// [`MAX_SESSION_ROWS`], then "N more"); under a pin, if they are, and as far
/// further in as `under` says.
fn session_rows(out: &mut Vec<Placed>, y: &mut f32, m: &MachineView, terminals: &[ListedTerminal<'_>], under: SetIn) {
    let SetIn { pin, indent } = under;
    for (n, (s, t)) in terminals.iter().enumerate() {
        if n == MAX_SESSION_ROWS {
            place(out, y, Row::More { machine: m.id.clone(), hidden: terminals.len() - n }, TERMINAL_ROW, indent);
            break;
        }
        let h = if t.state == yori_client::TerminalState::LostKept { TALL_ROW } else { ROW };
        let row = Row::Terminal { machine: m.id.clone(), session: s.id.clone(), terminal: t.id.clone(), pin };
        place(out, y, row, h, indent);
    }
}

/// Where the sidebar scrolls to show machine `id`'s row at the top of the
/// rows (clicked in the rail), if it's listed.
pub fn scroll_to(rows: &[Placed], id: &MachineId) -> Option<f32> {
    rows.iter().find(|r| r.row == Row::Machine(id.clone())).map(|r| r.y)
}

#[cfg(test)]
mod tests;
