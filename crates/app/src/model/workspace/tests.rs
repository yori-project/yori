use super::super::jump;
use super::super::keymap::Platform;
use super::super::layout::Rect;
use super::super::pane::Status;
use super::super::persist::{Saved, SavedNode, SavedWindow, Saving, VERSION};
use super::super::predict;
use super::paste::{PASTE_END, PASTE_START};
use super::*;
use crate::language::InEnglish;
use crate::model::pane::ScreenSetup;
use bytes::Bytes;
use yori_client::{Arrange, Event, Role, Session, Size, Started, Terminal};

/// A group's label; empty for this window's own tabs.
fn label(group: &Group) -> String {
    group.label.clone().in_english().unwrap_or_default()
}

#[test]
fn a_paste_goes_in_pieces_cut_between_characters_and_outside_its_brackets() {
    let body: String = "aé日".repeat(50_000);
    let mut bytes = PASTE_START.to_vec();
    bytes.extend_from_slice(body.as_bytes());
    bytes.extend_from_slice(PASTE_END);
    let pieces = paste_pieces(&bytes, PASTE_PIECE);
    assert!(pieces.len() > 4, "{} pieces", pieces.len());
    assert!(pieces.iter().all(|p| p.len() <= PASTE_PIECE));
    assert_eq!(pieces.concat(), bytes, "whole and in order");
    assert!(pieces[0].starts_with(PASTE_START));
    assert!(pieces.last().unwrap().ends_with(PASTE_END));
    for p in &pieces[1..] {
        assert!(std::str::from_utf8(p).is_ok() || p.ends_with(PASTE_END), "cut inside a character");
    }
    // Small pastes are one piece; an empty one none.
    assert_eq!(paste_pieces(b"\x1b[200~hi\x1b[201~", PASTE_PIECE).len(), 1);
    assert!(paste_pieces(b"", PASTE_PIECE).is_empty());
    // Cuts never land in the end marker, however the sizes fall.
    for max in 16..40 {
        let bytes = [PASTE_START, &b"x".repeat(60)[..], PASTE_END].concat();
        let pieces = paste_pieces(&bytes, max);
        assert_eq!(pieces.concat(), bytes);
        assert!(pieces.last().unwrap().ends_with(PASTE_END), "{max}: {pieces:?}");
        assert!(pieces[0].starts_with(PASTE_START), "{max}");
    }
}

pub(super) fn geometry() -> Geometry {
    Geometry {
        pane_area: Some(Rect::new(268.0, 44.0, 1164.0, 848.0)),
        cell_w: 8.0,
        cell_h: 20.0,
        gap: 6.0,
        border: 1.0,
        bar: 25.0,
        pad_y: 10.0,
        pad_x: 14.0,
        chat: None,
        shells: None,
    }
}

pub(crate) fn terminal(id: &str, state: TerminalState) -> Session {
    Session {
        id: SessionId::new(id),
        name: id.into(),
        terminals: vec![Terminal {
            id: TerminalId::new(id),
            session: SessionId::new(id),
            name: id.into(),
            folder: None,
            command: "sh".into(),
            title: None,
            size: Size::new(80, 24),
            state,
            driver: None,
            watchers: Vec::new(),
            keep: false,
            program: None,
            started_by: None,
            agent: None,
            parent: None,
            conversation: None,
            ports: Vec::new(),
            mic_ready: false,
        }],
        structure: Default::default(),
        role: Role::Owner,
        shared: true,
    }
}

/// `sessions` as their daemon would list them again, to change and tell:
/// only sessions it listed, never ones the launch cache kept.
pub(crate) fn listed_again(sessions: &[SessionView]) -> Vec<Session> {
    let again = |s: &SessionView| Session {
        id: s.id.clone(),
        name: s.name.clone(),
        terminals: s.terminals.clone(),
        structure: s.structure.clone(),
        role: s.listed_role().expect("a session its daemon listed"),
        shared: s.shared,
    };
    sessions.iter().map(again).collect()
}

/// The model, with this machine's daemon standing by for its
/// structures: every edit it sends is applied as the daemon applies it
/// (or refused, saying why, once `refuse` is set), and answered after
/// the session list that shows it, as the client crate does.
pub(crate) struct T {
    w: Workspace,
    pub(super) refuse: Option<String>,
    /// Each terminal the model ends and removes goes from the listing at
    /// once, as its daemon does it before the edit that follows: an Owner's
    /// device then has nothing of a shared session's last tab to give it
    /// back. Off, ended terminals stay listed, for the tests that go on
    /// telling of them.
    pub(super) ends_terminals: bool,
    /// The looks at what's installed it asked for,
    /// kept apart so the other tests' effects stay exact.
    pub(super) looks: Vec<Effect>,
    /// Where its person was said to look, in order, kept
    /// apart the same way.
    pub(super) looking: Vec<(PaneId, bool)>,
}

impl std::ops::Deref for T {
    type Target = Workspace;
    fn deref(&self) -> &Workspace {
        &self.w
    }
}

impl std::ops::DerefMut for T {
    fn deref_mut(&mut self) -> &mut Workspace {
        &mut self.w
    }
}

impl T {
    /// What the model wants done that the daemon's structures don't
    /// answer (their edits are, first).
    pub(crate) fn take_effects(&mut self) -> Vec<Effect> {
        let mut rest = Vec::new();
        loop {
            let effects = self.w.take_effects();
            if effects.is_empty() {
                return rest;
            }
            for e in effects {
                match e {
                    Effect::Arrange { machine, session, op, edit } => self.arrange(machine, session, op, edit),
                    look @ Effect::Look { .. } => self.looks.push(look),
                    Effect::LookingAt { pane, looking } => self.looking.push((pane, looking)),
                    Effect::EndChecked { ending, ref machine, ref terminal, .. } if self.ends_terminals => {
                        self.exited(&machine.clone(), &terminal.clone());
                        self.w.on_end_checked(ending, super::EndOutcome::Ended);
                        rest.push(e);
                    }
                    Effect::Remove { ref machine, ref terminal } if self.ends_terminals => {
                        self.ended(&machine.clone(), &terminal.clone());
                        rest.push(e);
                    }
                    other => rest.push(other),
                }
            }
        }
    }

    /// The daemon's side of ending `terminal`: listed exited (with
    /// [`T::ends_terminals`]).
    pub(super) fn exited(&mut self, machine: &MachineId, terminal: &TerminalId) {
        let mut sessions = listed_again(self.w.sessions_of(machine));
        for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| &t.id == terminal) {
            t.state = TerminalState::Exited { code: None, ended_by: None };
        }
        self.w.on_machine_sessions(machine, sessions);
    }

    /// The daemon's side of removing `terminal`, before it
    /// takes the next request: no longer listed (with
    /// [`T::ends_terminals`]).
    pub(super) fn ended(&mut self, machine: &MachineId, terminal: &TerminalId) {
        let mut sessions = listed_again(self.w.sessions_of(machine));
        for s in &mut sessions {
            s.terminals.retain(|t| &t.id != terminal);
        }
        self.w.on_machine_sessions(machine, sessions);
    }

    /// The daemon's side of one edit.
    fn arrange(&mut self, machine: MachineId, session: SessionId, op: u64, edit: Arrange) {
        if let Some(why) = self.refuse.take() {
            self.w.on_arranged(op, Err(why.as_str().into()));
            return;
        }
        let mut sessions = listed_again(self.w.sessions_of(&machine));
        let i = sessions.iter().position(|s| s.id == session).unwrap_or_else(|| {
            sessions.push(Session { terminals: Vec::new(), ..terminal(session.as_str(), TerminalState::Running) });
            sessions.len() - 1
        });
        let s = &mut sessions[i];
        let mut tabs = st::tabs_of(&s.structure);
        if !st::apply(&mut tabs, &op_of(&edit)) {
            self.w.on_arranged(op, Err("that pane was closed on desktop".into()));
            return;
        }
        for (_, t) in tabs.iter().flat_map(|t| t.root.panes()) {
            let t = t.expect("every pane sent names its terminal").clone();
            if !s.terminals.iter().any(|x| x.id == t) {
                let mut new = terminal(t.as_str(), TerminalState::Running).terminals.remove(0);
                new.session = s.id.clone();
                s.terminals.push(new);
            }
        }
        s.structure.tabs =
            tabs.iter().map(|t| yori_client::Tab { id: t.id, root: t.root.to_node().unwrap() }).collect();
        self.w.on_machine_sessions(&machine, sessions);
        self.w.on_arranged(op, Ok(()));
    }

    /// This machine lists `sessions`: those this test doesn't give a
    /// structure keep the one the daemon has.
    fn on_sessions(&mut self, mut sessions: Vec<Session>) {
        for s in &mut sessions {
            if s.structure.tabs.is_empty()
                && let Some(old) = self.w.local_sessions().iter().find(|o| o.id == s.id)
            {
                s.structure = old.structure.clone();
            }
        }
        self.w.on_sessions(sessions);
    }
}

/// The edit an `Arrange` is, as the app draws it.
fn op_of(edit: &Arrange) -> Op {
    match edit.clone() {
        Arrange::Begin(tabs) => {
            Op::Begin(tabs.iter().map(|t| STab { id: t.id, root: SNode::from_node(&t.root) }).collect())
        }
        Arrange::AddTab { tab, pane, terminal, before } => Op::AddTab { tab, pane, terminal: Some(terminal), before },
        Arrange::CloseTab(tab) => Op::CloseTab(tab),
        Arrange::MoveTab { tab, before } => Op::MoveTab { tab, before },
        Arrange::Split { pane, axis, split, new, terminal } => {
            Op::Split { pane, axis, split, new, terminal: Some(terminal) }
        }
        Arrange::ClosePane(pane) => Op::ClosePane(pane),
        Arrange::SetRatio { split, ratio } => Op::SetRatio { split, ratio },
        Arrange::Show { .. } => panic!("the app doesn't send `Show` yet"),
    }
}

/// This machine, by its key, as its daemon says it at connecting.
pub(super) fn local() -> MachineId {
    MachineId::of(&fp(1))
}

pub(crate) fn connected(saved: Option<Saved>, sessions: Vec<Session>) -> T {
    let mut w = not_listed(saved);
    w.w.on_sessions(sessions);
    w
}

/// The model opened with `saved`, connected, its machine not having listed
/// its sessions yet.
pub(super) fn not_listed(saved: Option<Saved>) -> T {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), saved, "box".into(), Some("/home/me".into()));
    w.set_geometry(geometry());
    w.on_this_machine(local(), "box".into());
    w.on_connected();
    T { w, refuse: None, ends_terminals: false, looks: Vec::new(), looking: Vec::new() }
}

/// The terminal the model asked for starts (`term<pane>`, in the
/// session asked for, or a new one of that name), listed first as the
/// client does, and its pane attaches.
pub(crate) fn started(w: &mut T) -> PaneId {
    started_as(w, None)
}

/// As [`started`], every session listed `shared` as its daemon says.
pub(super) fn started_as(w: &mut T, shared: Option<bool>) -> PaneId {
    let (pane, attached) = start_answered(w, shared);
    assert!(matches!(attached.as_slice(), [Effect::Attach { .. }]), "{attached:?}");
    pane
}

/// The terminal the model asked for starts, as [`started_as`] says, and
/// what the model asked for then (an attach, unless it refused one).
pub(super) fn start_answered(w: &mut T, shared: Option<bool>) -> (PaneId, Vec<Effect>) {
    let effects = w.take_effects();
    let Some(Effect::Start { pane, what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("no start in {effects:?}")
    };
    let pane = *pane;
    let id = format!("term{}", pane.0);
    let session = what.session.clone().unwrap_or_else(|| SessionId::new(&id));
    let mut sessions = listed_again(w.local_sessions());
    let mut new = terminal(&id, TerminalState::Running);
    new.terminals[0].session = session.clone();
    match sessions.iter_mut().find(|s| s.id == session) {
        Some(s) => s.terminals.push(new.terminals.remove(0)),
        None => sessions.push(Session { id: session.clone(), name: session.as_str().into(), ..new }),
    }
    for s in &mut sessions {
        s.shared = shared.unwrap_or(s.shared);
    }
    w.w.on_sessions(sessions);
    w.on_started(pane, Ok(Started { session, terminal: TerminalId::new(&id) }));
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    (pane, w.take_effects())
}

/// Each start's `keep`, from the effects.
fn starts_keep(effects: &[Effect]) -> Vec<Option<bool>> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Start { what, .. } => Some(what.keep),
            _ => None,
        })
        .collect()
}

#[test]
fn every_terminal_the_app_starts_says_whether_it_is_kept() {
    // Kept by default; off says so, never leaving it
    // to the machine's `keep_by_default`.
    let mut w = connected(None, vec![]);
    let effects = w.take_effects();
    assert_eq!(starts_keep(&effects), vec![Some(true)], "the first tab");
    w.effects = effects;
    started(&mut w);
    w.keep_terminals = false;
    for command in [Command::NewTab, Command::NewSession, Command::SplitRight, Command::SplitDown] {
        w.run(command, &[]).unwrap();
        let effects = w.take_effects();
        assert_eq!(starts_keep(&effects), vec![Some(false)], "{command:?}");
        w.effects = effects;
        started(&mut w);
    }
}

#[test]
fn keep_terminal_flips_what_its_machine_lists() {
    // The label says what it will do, and the daemon is
    // asked; the list, not the app, says whether it is kept.
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let id = TerminalId::new(format!("term{}", a.0));
    let title = |w: &T| {
        w.jump_items()
            .into_iter()
            .find(|i| i.target == super::super::jump::Target::Command(Command::KeepTerminal))
            .map(|i| i.title.in_english())
            .unwrap()
    };
    assert_eq!(title(&w), "Keep terminal");
    w.run(Command::KeepTerminal, &[]).unwrap();
    assert_eq!(w.take_effects(), vec![Effect::KeepTerminal { machine: local(), terminal: id.clone(), keep: true }]);
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| t.id == id) {
        t.keep = true;
    }
    w.on_sessions(sessions);
    assert_eq!(title(&w), "Don't keep terminal");
    w.run(Command::KeepTerminal, &[]).unwrap();
    assert_eq!(w.take_effects(), vec![Effect::KeepTerminal { machine: local(), terminal: id, keep: false }]);
    // An exited terminal has nothing to keep.
    w.on_pane_event(a, Event::Exited(Some(0)));
    assert_eq!(w.run(Command::KeepTerminal, &[]).in_english(), Err("its program has already ended".to_string()));
}

/// For the pane bar's tests: connected, with one tab whose pane's
/// terminal has started and attached.
pub(crate) fn connected_one() -> (T, PaneId) {
    let mut w = connected(None, vec![]);
    let pane = started(&mut w);
    (w, pane)
}

/// `pane`'s terminal is listed in `folder` (as its program reported it).
pub(crate) fn live(w: &mut T, pane: PaneId, folder: &str) {
    let id = w.panes[&pane].terminal.clone().unwrap();
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    for t in sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).filter(|t| t.id == id) {
        t.folder = Some(folder.into());
    }
    w.on_sessions(sessions);
}

/// The structure's id of `pane`.
fn key(w: &T, pane: PaneId) -> yori_client::PaneId {
    w.strip.pane_keys[&pane].1
}

#[test]
fn the_first_launch_opens_one_tab_with_a_terminal_in_the_home_folder() {
    let mut w = connected(None, vec![]);
    // This machine's folders are shown, so its home is listed too, and the
    // chats its daemon holds are asked for.
    let effects: Vec<Effect> =
        w.take_effects().into_iter().filter(|e| !matches!(e, Effect::ListFolder { .. } | Effect::Chat(_))).collect();
    let [Effect::Start { what, .. }] = effects.as_slice() else { panic!("{effects:?}") };
    assert_eq!(what.folder.as_deref(), Some(std::path::Path::new("/home/me")));
    assert_eq!(what.session, None);
    assert_eq!(w.layout.tabs().len(), 1);
    // The pane's size comes from the geometry: (1164-2-28)/8 by (848-2-25-20)/20.
    assert_eq!(what.size, Size::new(141, 40));
}

#[test]
fn the_footer_says_a_refusal_then_file_problems_then_a_new_build_then_connecting() {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), None);
    assert_eq!(w.footer_says().as_deref(), Some("connecting to the daemon…"));
    w.new_build = true;
    assert_eq!(w.footer_says().as_deref(), Some("quit and reopen Yori to use the new build"));
    w.on_connected();
    assert_eq!(w.footer_says().as_deref(), Some("quit and reopen Yori to use the new build"), "quietly, until quit");
    w.problems = vec!["keys.toml line 2: no command called `x`".into()];
    assert_eq!(w.footer_says().as_deref(), Some("keys.toml line 2: no command called `x`"));
    w.win_mut().message = Some("can't split: too small".into());
    assert_eq!(w.footer_says().as_deref(), Some("can't split: too small"));
    w.win_mut().message = None;
    w.problems.clear();
    w.new_build = false;
    assert_eq!(w.footer(), None);
}

#[test]
fn nothing_opens_before_the_daemon_has_listed_its_sessions() {
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), None);
    w.set_geometry(geometry());
    w.on_connected();
    // Only the look at what's installed, and the chats its daemon holds.
    assert!(w.take_effects().iter().all(|e| matches!(e, Effect::Look { .. } | Effect::Chat(_))));
    w.on_sessions(vec![]);
    // The first tab's terminal, and home listed: this machine's folders
    // are shown.
    let effects = w.take_effects();
    assert_eq!(effects.iter().filter(|e| !matches!(e, Effect::ListFolder { .. })).count(), 1, "{effects:?}");
}

#[test]
fn the_focused_pane_of_the_tab_shown_is_looked_at_while_the_window_can_be_seen() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    assert_eq!(w.looking, [(a, true)], "said after its attach");
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    assert_eq!(w.looking[1..], [(a, false), (b, true)], "focus moved to the new pane");
    w.focus(a);
    w.take_effects();
    assert_eq!(w.looking[3..], [(b, false), (a, true)]);
    // Nothing more while nothing moves.
    w.take_effects();
    assert_eq!(w.looking.len(), 5);
    // Minimised or hidden: nowhere; shown again: where it was.
    w.win_mut().window_shown = false;
    w.take_effects();
    assert_eq!(w.looking[5..], [(a, false)]);
    w.win_mut().window_shown = true;
    w.take_effects();
    assert_eq!(w.looking[6..], [(a, true)]);
    // A tab that isn't a terminal's (the settings): nowhere.
    w.run(Command::Settings, &[]).unwrap();
    w.take_effects();
    assert_eq!(w.looking[7..], [(a, false)]);
    assert_eq!(w.looked_at(), None);
    // A new tab: its pane, once attached.
    w.run(Command::NewTab, &[]).unwrap();
    let c = started(&mut w);
    assert_eq!(w.looking[8..], [(c, true)]);
    // Attached again (its terminal's pane opened anew): told again.
    w.effects.push(Effect::Attach {
        machine: local(),
        pane: c,
        terminal: TerminalId::new("again"),
        session: None,
        size: Size::new(80, 24),
    });
    w.take_effects();
    assert_eq!(w.looking[9..], [(c, true)]);
}

#[test]
fn splits_start_terminals_and_focus_moves_in_reading_order_and_wraps() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    w.run(Command::SplitDown, &[]).unwrap();
    let c = started(&mut w);
    assert_eq!(w.layout.stored_focus(), Some(c));
    let order: Vec<PaneId> = (0..3)
        .map(|_| {
            w.run(Command::NextPane, &[]).unwrap();
            w.layout.stored_focus().unwrap()
        })
        .collect();
    assert_eq!(order, vec![a, b, c]);
    w.run(Command::PreviousPane, &[]).unwrap();
    assert_eq!(w.layout.stored_focus(), Some(b));
}

#[test]
fn a_split_that_would_make_a_pane_too_small_is_refused_and_changes_nothing() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    let mut splits = 0;
    while w.run(Command::SplitRight, &[]).is_ok() {
        started(&mut w);
        splits += 1;
        assert!(splits < 20);
    }
    let panes = w.panes.values().count();
    let err = w.run(Command::SplitRight, &[]).unwrap_err().in_english();
    assert!(err.contains("20 columns by 5 rows"), "{err}");
    assert_eq!(w.panes.values().count(), panes);
    assert!(w.take_effects().is_empty());
    for (_, r) in w.pane_rects() {
        assert!(geometry().cells(r).cols >= MIN_COLS);
    }
}

/// Someone outside this app, watching `terminal` in its listing.
fn watched_by_someone_else(w: &mut T, terminal: &TerminalId) {
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let t = sessions.iter_mut().flat_map(|s| s.terminals.iter_mut()).find(|t| &t.id == terminal).unwrap();
    t.watchers.push(yori_client::Member {
        id: yori_client::MemberId::for_tests(7),
        name: "kai".into(),
        fingerprint: None,
        role: yori_client::Role::Editor,
        is_you: false,
        counted_as: None,
        this_connection: false,
    });
    w.w.on_sessions(sessions);
}

/// The daemon ends what was asked to end, and the app hears so; the
/// effects before it are dropped.
pub(super) fn end_answered(w: &mut T) {
    for (ending, ..) in super::end_question::tests::ends(&w.take_effects()) {
        w.on_end_checked(ending, super::EndOutcome::Ended);
    }
    w.take_effects();
}

/// What `effects` end, detach, remove and leave, in order, in short.
fn closes(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::EndChecked { terminal, others, .. } => Some(format!("end {terminal} naming {}", others.len())),
            Effect::Detach { pane } => Some(format!("detach {pane}")),
            Effect::Remove { terminal, .. } => Some(format!("remove {terminal}")),
            Effect::Leave { session, .. } => Some(format!("leave {}", session.as_str())),
            _ => None,
        })
        .collect()
}

#[test]
fn closing_the_last_pane_on_a_terminal_ends_it_and_removes_it() {
    let mut w = connected(None, vec![]);
    w.ends_terminals = true;
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    let (ta, tb) = (w.panes[&a].terminal.clone().unwrap(), w.panes[&b].terminal.clone().unwrap());
    w.run(Command::ClosePane, &[]).unwrap();
    // Ended first, then closed, then removed once its close is done.
    assert_eq!(
        closes(&w.take_effects()),
        [format!("end {tb} naming 0"), format!("detach {b}"), format!("remove {tb}")]
    );
    assert_eq!(w.panes.values().count(), 1);
    // The session's structure has it closed.
    let session = SessionId::new(format!("term{}", a.0));
    let s = w.local_sessions().iter().find(|s| s.id == session).unwrap();
    assert_eq!(s.structure.tabs[0].root.panes().len(), 1);
    // Its session's last pane, which closes its tab: ended too, and
    // the app leaves the session.
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(
        closes(&w.take_effects()),
        [format!("end {ta} naming 0"), format!("detach {a}"), format!("leave {session}"), format!("remove {ta}")]
    );
    assert!(w.layout.tabs().is_empty());
}

#[test]
fn a_tabs_x_closes_each_of_its_panes_as_close_pane_does() {
    let mut w = connected(None, vec![]);
    w.ends_terminals = true;
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    let (ta, tb) = (w.panes[&a].terminal.clone().unwrap(), w.panes[&b].terminal.clone().unwrap());
    let tab = w.layout.tab_of(a).unwrap().id;
    w.take_effects();
    w.close_tab(tab).unwrap();
    let said = closes(&w.take_effects());
    for t in [&ta, &tb] {
        assert!(said.contains(&format!("end {t} naming 0")) && said.contains(&format!("remove {t}")), "{said:?}");
    }
    assert!(w.layout.tabs().is_empty());
    assert!(w.close_tab(tab).is_err(), "it has closed");
}

#[test]
fn closing_a_pane_someone_else_is_on_asks_first_and_ends_nothing_meanwhile() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let terminal = w.panes[&a].terminal.clone().unwrap();
    watched_by_someone_else(&mut w, &terminal);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.take_effects().is_empty());
    assert_eq!(
        w.win().prompt.as_ref().map(|p| p.text.in_english()).as_deref(),
        Some("kai is watching: end it for everyone?")
    );
    // Who is on it is the listing's: the pane's own attachment saying so
    // isn't asked about, and the daemon's check covers it.
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let mut kai = w.local_sessions()[0].terminals[0].watchers.clone();
    kai.push(yori_client::Member {
        id: yori_client::MemberId::for_tests(8),
        name: "kai".into(),
        fingerprint: None,
        role: yori_client::Role::Viewer,
        is_you: false,
        counted_as: None,
        this_connection: false,
    });
    w.on_pane_event(a, Event::Watchers(kai));
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(w.win().prompt, None);
    assert_eq!(closes(&w.take_effects()), [format!("end {} naming 0", w.panes[&a].terminal.clone().unwrap())]);
}

#[test]
fn closing_a_pane_leaves_running_a_terminal_whose_holder_isnt_answering() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let id = format!("term{}", a.0);
    w.on_sessions(vec![terminal(&id, TerminalState::Unreachable)]);
    w.take_effects();
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::EndChecked { .. })));
}

#[test]
fn a_session_is_left_only_once_no_pane_shows_it() {
    let mut w = connected(None, vec![terminal("api", TerminalState::Running)]);
    w.ends_terminals = true;
    let mut both = Session { terminals: Vec::new(), ..terminal("api", TerminalState::Running) };
    both.terminals.extend(terminal("t1", TerminalState::Running).terminals);
    both.terminals.extend(terminal("t2", TerminalState::Running).terminals);
    for t in &mut both.terminals {
        t.session = both.id.clone();
    }
    w.on_sessions(vec![both]);
    started(&mut w);
    w.take_effects();
    w.run(Command::OpenSession, &["api".into()]).unwrap();
    let opened: Vec<PaneId> =
        w.panes.values().filter(|p| p.session.as_ref().is_some_and(|s| s.as_str() == "api")).map(|p| p.id).collect();
    assert_eq!(opened.len(), 2, "both of its terminals, side by side");
    let shown: Vec<TerminalId> = opened.iter().map(|p| w.panes[p].terminal.clone().unwrap()).collect();
    w.take_effects();
    w.close_pane(opened[0]).unwrap();
    assert_eq!(
        closes(&w.take_effects()),
        [format!("end {} naming 0", shown[0]), format!("detach {}", opened[0]), format!("remove {}", shown[0])],
        "another pane still shows the session"
    );
    w.close_pane(opened[1]).unwrap();
    let left = [
        format!("end {} naming 0", shown[1]),
        format!("detach {}", opened[1]),
        "leave api".to_string(),
        format!("remove {}", shown[1]),
    ];
    assert_eq!(closes(&w.take_effects()), left);
}

#[test]
fn a_panes_title_and_folder_are_the_daemons() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    // Its program's own title and folder don't reach the pane bar...
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b]2;make\x07\x1b]7;file://box/srv\x07")));
    assert_eq!(w.panes[&a].title, None);
    assert_eq!(w.panes[&a].folder, None);
    // ...the listing does, as the daemon has them.
    let id = format!("term{}", a.0);
    let mut listed = terminal(&id, TerminalState::Running);
    listed.terminals[0].title = Some("make".into());
    listed.terminals[0].folder = Some("/home/me/api".into());
    w.on_sessions(vec![listed]);
    assert_eq!(w.panes[&a].shown_title().in_english(), "make");
    let local = w.machines.local_id().clone();
    assert_eq!(w.panes[&a].folder.as_deref().map(|f| w.short_folder(&local, f)).as_deref(), Some("~/api"));
    // And its title only while the daemon lists one.
    w.on_sessions(vec![terminal(&id, TerminalState::Running)]);
    assert_eq!(w.panes[&a].shown_title().in_english(), "sh");
}

#[test]
fn closing_an_exited_pane_removes_its_terminal() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.on_pane_event(a, Event::Exited(Some(1)));
    assert_eq!(w.panes[&a].status, Status::Exited(Some(1)));
    w.run(Command::ClosePane, &[]).unwrap();
    let effects = w.take_effects();
    assert_eq!(effects[0], Effect::Detach { pane: a });
    let id = format!("term{}", a.0);
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Remove { terminal, .. } if terminal.as_str() == id)),
        "{effects:?}"
    );
}

#[test]
fn ending_a_terminal_asks_first() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let id = format!("term{}", a.0);
    w.run(Command::EndTerminal, &[]).unwrap();
    assert!(w.take_effects().is_empty());
    let prompt = w.win().prompt.clone().unwrap();
    assert_eq!(prompt.text.in_english(), format!("End `sh` in {id}? Its program is stopped."));
    assert!(w.run(Command::SplitRight, &[]).is_err());
    w.answer(false);
    assert!(w.take_effects().is_empty());
    w.run(Command::EndTerminal, &[]).unwrap();
    w.answer(true);
    let effects = w.take_effects();
    assert!(
        matches!(effects.as_slice(), [Effect::EndChecked { terminal, others, .. }] if terminal.as_str() == id && others.is_empty()),
        "{effects:?}"
    );
    assert!(w.panes.contains_key(&a));
}

/// A started pane this workspace drives.
pub(super) fn driving(w: &mut T) -> PaneId {
    let a = started(w);
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    a
}

/// The bytes of the inputs among `effects`, for `pane`, in order.
pub(super) fn inputs(effects: &[Effect], pane: PaneId) -> Vec<Vec<u8>> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Input { pane: p, bytes } if *p == pane => Some(bytes.to_vec()),
            _ => None,
        })
        .collect()
}

/// A bracketed paste of `n` bytes of body.
pub(super) fn bracketed(n: usize) -> Vec<u8> {
    [PASTE_START, &vec![b'x'; n][..], PASTE_END].concat()
}

#[test]
fn a_paste_goes_a_few_pieces_a_turn_and_one_at_a_time() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.take_effects();
    let paste = bracketed(10 * PASTE_PIECE);
    assert!(w.paste_to(a, paste.clone()));
    let mut sent = inputs(&w.take_effects(), a);
    assert_eq!(sent.len(), PASTE_PIECES_A_TURN, "a few pieces this turn");
    // Another paste meanwhile is refused.
    assert!(!w.paste_to(a, bracketed(10)));
    while w.is_pasting() {
        w.pump_paste();
        sent.extend(inputs(&w.take_effects(), a));
    }
    assert_eq!(sent.concat(), paste, "the whole paste, in order");
    // Once it's out, the next can start.
    assert!(w.paste_to(a, bracketed(10)));
}

#[test]
fn a_paste_cut_off_by_a_refusal_is_ended_while_this_pane_still_drives() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.take_effects();
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    w.take_effects();
    // A piece was refused (the queue to the daemon was full).
    w.on_pane_event(a, Event::Error("too much is waiting to be sent to the daemon".into()));
    assert!(!w.is_pasting(), "the rest is dropped");
    assert_eq!(inputs(&w.take_effects(), a), vec![PASTE_END.to_vec()], "the program's paste ended");
    w.pump_paste();
    assert!(inputs(&w.take_effects(), a).is_empty());
    // Unbracketed: nothing to end.
    assert!(w.paste_to(a, vec![b'y'; 10 * PASTE_PIECE]));
    w.take_effects();
    w.on_pane_event(a, Event::Error("refused".into()));
    assert!(inputs(&w.take_effects(), a).is_empty());
}

#[test]
fn a_refusal_of_one_input_cuts_the_paste_and_is_shown_until_keys_go_again() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.take_effects();
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    w.take_effects();
    let why = "pair/1: this input wasn't delivered: too much input is waiting on this machine";
    w.on_pane_event(a, Event::InputRefused(why.into()));
    assert!(!w.is_pasting(), "a piece was lost: the rest is dropped");
    assert_eq!(inputs(&w.take_effects(), a), vec![PASTE_END.to_vec()]);
    assert_eq!(w.panes[&a].error.as_ref().map(|e| e.words()).in_english().as_deref(), Some(why));
    assert!(w.type_bytes(b"k".to_vec()).is_some());
    assert_eq!(w.panes[&a].error, None, "nothing stays refused");
    // A refusal that does stay (a latch) stays shown while typing.
    w.on_pane_event(a, Event::Error("pair/1 isn't taking more input for now".into()));
    assert!(w.type_bytes(b"k".to_vec()).is_some());
    assert!(w.panes[&a].error.is_some());
}

#[test]
fn news_that_keys_are_taken_again_cuts_no_paste() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.take_effects();
    let paste = bracketed(10 * PASTE_PIECE);
    assert!(w.paste_to(a, paste.clone()));
    let mut sent = inputs(&w.take_effects(), a);
    w.on_pane_event(a, Event::InputTakenAgain("pair/1 takes input again".into()));
    assert!(w.is_pasting(), "the paste goes on");
    while w.is_pasting() {
        w.pump_paste();
        sent.extend(inputs(&w.take_effects(), a));
    }
    assert_eq!(sent.concat(), paste, "the whole paste, in order");
}

#[test]
fn a_paste_stops_when_control_changes_hands() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.take_effects();
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    w.take_effects();
    // Nobody drives now (handed back): the rest would be a first key
    // that takes it again, which nobody asked for, and the program
    // would read a paste without its start.
    w.on_pane_event(a, Event::Driver(None));
    w.pump_paste();
    assert!(!w.is_pasting());
    assert!(inputs(&w.take_effects(), a).is_empty());
    // Someone else drives: never while watching (D26).
    let kai = yori_client::Member {
        id: yori_client::MemberId::for_tests(7),
        name: "kai".into(),
        fingerprint: None,
        role: yori_client::Role::Editor,
        is_you: false,
        counted_as: None,
        this_connection: false,
    };
    w.on_pane_event(a, Event::Driver(Some(kai)));
    assert!(!w.paste_to(a, bracketed(10)));
}

#[test]
fn keys_reach_the_program_while_driving_or_take_what_nobody_drives_and_go_nowhere_while_another_drives() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    // Someone else drives: nothing sent, and the pane says so (D26).
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("kai", false, None));
    assert_eq!(w.type_bytes(b"x".to_vec()), None);
    assert!(w.take_effects().is_empty());
    let note = w.panes[&a].announcement().cloned().unwrap();
    assert!(
        note.needs_you && note.says.whole().in_english() == "kai drives: your keys go nowhere · ⌘J take",
        "{note:?}"
    );
    // Nobody drives: the first key takes it, and is sent.
    w.on_pane_event(a, Event::Driver(None));
    assert_eq!(w.type_bytes(b"y".to_vec()), Some(a));
    assert_eq!(w.take_effects(), vec![Effect::Input { pane: a, bytes: b"y"[..].into() }]);
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.type_bytes(b"x".to_vec());
    assert_eq!(w.take_effects(), vec![Effect::Input { pane: a, bytes: b"x"[..].into() }]);
    w.run(Command::TakeOrHandBack, &[]).unwrap();
    assert_eq!(w.take_effects(), vec![Effect::HandBack { pane: a }]);
}

#[test]
fn the_line_keys_and_text_of_your_own_go_as_keys_do() {
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.run(Command::LineStart, &[]).unwrap();
    w.run(Command::LineEnd, &[]).unwrap();
    w.run(Command::DeleteToLineStart, &[]).unwrap();
    w.run(Command::SendText, &["git status\r".into()]).unwrap();
    assert_eq!(
        inputs(&w.take_effects(), a),
        vec![b"\x01".to_vec(), b"\x05".to_vec(), b"\x15".to_vec(), b"git status\r".to_vec()]
    );
    assert!(w.run(Command::SendText, &[]).unwrap_err().in_english().contains("input.send <text>"));
    // Someone else drives: nothing is sent, and the pane says so (D26).
    w.panes.get_mut(&a).unwrap().presence.driver = Some(super::super::pane::driver_for_tests("kai", false, None));
    w.run(Command::LineStart, &[]).unwrap();
    assert!(inputs(&w.take_effects(), a).is_empty());
    assert!(w.panes[&a].announcement().is_some_and(|n| n.says.whole().in_english().starts_with("kai drives")));
}

#[test]
fn the_scroll_keys_move_the_panes_own_view_while_watching_too() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.panes.get_mut(&a).unwrap().presence.driver = Some(super::super::pane::driver_for_tests("kai", false, None));
    let mut out = String::new();
    for n in 0..3 {
        out.push_str(&format!("\x1b]133;A\x07${n} \x1b]133;B\x07\x1b]133;C\x07\r\n"));
        for line in 0..60 {
            out.push_str(&format!("{n}.{line}\r\n"));
        }
    }
    out.push_str("\x1b]133;A\x07$ \x1b]133;B\x07");
    w.on_pane_event(a, Event::Output(Bytes::from(out)));
    let at_bottom = |w: &T| w.panes[&a].screen.viewport_at_bottom();
    let top_row = |w: &T| w.panes[&a].screen.scrollbar().offset;
    assert!(at_bottom(&w));

    w.run(Command::ScrollLineUp, &[]).unwrap();
    let line = top_row(&w);
    w.run(Command::ScrollPageUp, &[]).unwrap();
    assert!(top_row(&w) < line - 1, "a page is more than a line");
    w.run(Command::ScrollTop, &[]).unwrap();
    assert_eq!(top_row(&w), 0);
    w.run(Command::ScrollBottom, &[]).unwrap();
    assert!(at_bottom(&w));

    // Prompt by prompt: back to "$2 ", then "$1 ", then forward again.
    w.run(Command::PreviousPrompt, &[]).unwrap();
    let two = top_row(&w);
    assert!(!at_bottom(&w));
    w.run(Command::PreviousPrompt, &[]).unwrap();
    assert!(top_row(&w) < two);
    w.run(Command::NextPrompt, &[]).unwrap();
    assert_eq!(top_row(&w), two);
    // Nothing reached the program.
    assert!(inputs(&w.take_effects(), a).is_empty());
}

#[test]
fn in_a_viewer_the_scroll_keys_scroll_the_file_and_line_keys_send_nothing() {
    use super::super::viewer::{Viewer, prepare};
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    let mut v = Viewer::new(local(), "many.txt".into(), None);
    let text = "line\n".repeat(100);
    v.take_read(
        "/h/many.txt".into(),
        yori_client::files::test_stamp(1),
        prepare(std::path::Path::new("many.txt"), text.as_bytes(), text.len() as u64, false, &Default::default()),
    );
    v.rows = 10;
    w.viewers.insert(a, v);
    w.run(Command::NextPrompt, &[]).unwrap();
    assert_eq!(w.viewers[&a].top, 90, "⌘↓ goes to the file's end");
    w.run(Command::ScrollPageUp, &[]).unwrap();
    assert_eq!(w.viewers[&a].top, 81);
    w.run(Command::PreviousPrompt, &[]).unwrap();
    assert_eq!(w.viewers[&a].top, 0, "⌘↑ goes to its top");
    // The UI never runs a line key in a viewer (`for_program`); asked
    // anyway, nothing is sent.
    w.panes.remove(&a);
    assert!(w.run(Command::LineStart, &[]).is_err());
    assert!(inputs(&w.take_effects(), a).is_empty());
}

#[test]
fn the_tabs_come_back_from_the_structures_with_this_devices_focus_and_ended_terminals_said_so() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    w.run(Command::SplitDown, &[]).unwrap();
    let c = started(&mut w);
    w.focus(b);
    let saved = w.saved();
    assert!(saved.tabs.is_empty(), "the tabs are the session's, kept by its machine: {saved:?}");
    assert_eq!(saved.version, VERSION);
    assert_eq!(saved.focus.len(), 1);
    // On relaunch, a still runs, c exited meanwhile (still listed: its
    // last screen is shown), and b's terminal has gone from the list
    // (its holder died) before the daemon took its pane out.
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let (tb, tc) = (format!("term{}", b.0), format!("term{}", c.0));
    sessions[0].terminals.retain(|t| t.id.as_str() != tb);
    sessions[0].terminals.iter_mut().filter(|t| t.id.as_str() == tc).for_each(|t| {
        t.state = TerminalState::Exited { code: Some(1), ended_by: None };
    });
    let mut again = connected(Some(saved.clone()), sessions);
    let effects = again.take_effects();
    let attached: Vec<String> = effects
        .iter()
        .filter_map(|e| match e {
            Effect::Attach { terminal, .. } => Some(terminal.as_str().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(attached, vec![format!("term{}", a.0), tc]);
    let ended: Vec<&crate::model::pane::Pane> =
        again.panes.values().filter(|p| p.status == Status::EndedWhileClosed).collect();
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].status.note().in_english().as_deref(), Some("ended while Yori was closed"));
    // This device's focus came back with it.
    let focused = again.layout.stored_focus().and_then(|p| again.panes.get(&p)).unwrap();
    assert_eq!(focused.terminal.as_ref().map(|t| t.as_str()), Some(tb.as_str()));
    // The copy this device keeps of the shared session's tabs knows only
    // the terminals listed now.
    let mut copy_now = saved;
    copy_now.layouts[0].known.retain(|t| *t != tb);
    assert_eq!(again.saved(), copy_now);
}

#[test]
fn opening_a_session_goes_to_its_tab_or_opens_one() {
    let mut w = connected(None, vec![terminal("cli", TerminalState::Running)]);
    let first = started(&mut w);
    w.run(Command::OpenSession, &["cli".into()]).unwrap();
    let effects = w.take_effects();
    assert!(matches!(&effects[..], [Effect::Attach { terminal, .. }] if terminal.as_str() == "cli"), "{effects:?}");
    assert_eq!(w.layout.tabs().len(), 2);
    w.focus(first);
    w.run(Command::OpenSession, &["cli".into()]).unwrap();
    assert!(w.take_effects().is_empty());
    assert_eq!(w.layout.tabs().len(), 2);
    assert_eq!(w.layout.active_index(), Some(1));
    assert!(
        w.run(Command::OpenSession, &["nope".into()]).unwrap_err().in_english().contains("no session called `nope`")
    );
    assert!(w.run(Command::OpenSession, &[]).is_err());
}

#[test]
fn tabs_are_selected_by_number_and_refused_past_the_end() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.run(Command::NewTab, &[]).unwrap();
    started(&mut w);
    w.run(Command::SelectTab(1), &[]).unwrap();
    assert_eq!(w.layout.active_index(), Some(0));
    assert_eq!(w.run(Command::SelectTab(9), &[]).unwrap_err().in_english(), "there's no tab 9");
    assert_eq!(w.layout.active_index(), Some(0));
    w.run(Command::NextTab, &[]).unwrap();
    assert_eq!(w.layout.active_index(), Some(1));
}

#[test]
fn dragging_a_divider_stops_where_a_pane_would_get_too_small() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    started(&mut w);
    let tab = w.layout.active().unwrap().id;
    w.drag_divider(&[], 268.0 + 300.0);
    let r = w.layout.ratio(tab, &[]).unwrap();
    assert!((r - (300.0 - 3.0) / 1158.0).abs() < 0.001, "{r}");
    w.drag_divider(&[], 268.0 + 50.0);
    assert_eq!(w.layout.ratio(tab, &[]), Some(r));
    w.even_divider(&[]);
    assert_eq!(w.layout.ratio(tab, &[]), Some(0.5));
}

#[test]
fn a_drag_reflows_driving_panes_at_once_and_queues_their_sizes_in_order() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    let b = started(&mut w);
    for p in [a, b] {
        w.on_pane_event(p, Event::Redraw(bytes::Bytes::new()));
        w.panes.get_mut(&p).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    }
    w.take_effects();
    for step in 0..20 {
        w.drag_divider(&[], 268.0 + 400.0 + step as f32 * 8.0);
    }
    for p in [a, b] {
        let pane = &w.panes[&p];
        // Each screen is already at its pane's size (no waiting for the daemon).
        assert_eq!(pane.screen.size(), (pane.cells.cols, pane.cells.rows));
        // The last size queued for it is its own (the app sends the
        // latest each frame, keeping it ahead of later input).
        let last = w.effects.iter().rev().find_map(|e| match e {
            Effect::Resize { pane, size } if *pane == p => Some(*size),
            _ => None,
        });
        assert_eq!(last, Some(pane.cells));
    }
}

#[test]
fn a_key_sent_brings_the_view_back_to_the_live_screen() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    let lines: String = (0..100).map(|i| format!("{i}\r\n")).collect();
    w.on_pane_event(a, Event::Redraw(bytes::Bytes::from(lines)));
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.scroll(a, -10);
    assert!(!w.panes[&a].screen.viewport_at_bottom());
    assert_eq!(w.type_bytes(b"x".to_vec()), Some(a));
    assert!(w.panes[&a].screen.viewport_at_bottom());
}

#[test]
fn credit_is_granted_for_exactly_the_bytes_fed_and_only_once_fed() {
    // The client grants credit (version 4 on) only for what
    // the pane fed its screen, redraws included; its flow control relies on it.
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.on_pane_event(a, Event::Redraw(Bytes::from_static(b"\x1b[Hhello")));
    w.on_pane_event(a, Event::Output(Bytes::from_static(b" world")));
    w.on_pane_event(a, Event::Driver(None));
    w.on_pane_event(a, Event::Output(Bytes::new()));
    assert_eq!(w.take_effects(), vec![Effect::Fed { pane: a, bytes: 8 }, Effect::Fed { pane: a, bytes: 6 }]);
    assert_eq!(w.panes[&a].screen.rows()[0], "hello world");
    // A pane that's gone feeds nothing and grants nothing.
    w.run(Command::ClosePane, &[]).unwrap();
    end_answered(&mut w);
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"late")));
    assert!(w.take_effects().is_empty());
}

#[test]
fn moving_focus_is_saved() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    started(&mut w);
    w.layout_changed = false;
    w.run(Command::PreviousPane, &[]).unwrap();
    assert!(w.layout_changed);
    w.layout_changed = false;
    w.focus(a);
    assert!(!w.layout_changed, "focusing the focused pane changes nothing");
    w.run(Command::NextPane, &[]).unwrap();
    w.layout_changed = false;
    w.focus(a);
    assert!(w.layout_changed);
    assert_eq!(w.saved().focus[0].pane, key(&w, a).to_string());
}

#[test]
fn folders_are_shortened_from_their_own_machines_home() {
    let (mut w, build, _) = with_machines();
    let local = w.machines.local_id().clone();
    assert_eq!(w.short_folder(&local, "/home/me"), "~");
    assert_eq!(w.short_folder(&local, "/home/me/code/api"), "~/code/api");
    assert_eq!(w.short_folder(&local, "/home/meadow"), "/home/meadow");
    assert_eq!(w.short_folder(&local, "/srv"), "/srv");
    // Another machine's folder is never shortened with this one's home,
    // and with its own once its daemon has said where that is, in
    // listing its `~`.
    assert_eq!(w.short_folder(&build, "/home/me/api"), "/home/me/api");
    assert_eq!(w.short_folder(&build, "/home/yoritest/yori-demo/repo"), "/home/yoritest/yori-demo/repo");
    let home = yori_client::files::Listing { folder: "/home/yoritest".into(), entries: Vec::new(), cut: false };
    w.on_listed(&build, "", crate::model::files::Asker::Sidebar, Ok(home));
    assert_eq!(w.short_folder(&build, "/home/yoritest/yori-demo/repo"), "~/yori-demo/repo");
    assert_eq!(w.short_folder(&build, "/home/yoritest"), "~");
    assert_eq!(w.short_folder(&build, "/home/me"), "/home/me");
    assert_eq!(w.short_folder(&local, "/home/yoritest/yori-demo"), "/home/yoritest/yori-demo");
}

fn answering(scheme: yori_vt::ColorScheme) -> ScreenSetup {
    ScreenSetup {
        answers: Some(yori_vt::Answers { scheme, cell_pixels: (8, 20), version: "yori test".into() }),
        ..ScreenSetup::default()
    }
}

#[test]
fn programs_queries_are_answered_only_while_the_pane_drives() {
    // The pane's own screen answers, sent as its input
    // while it drives; a watching pane's answers are dropped.
    let mut w = connected(None, vec![]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    let a = started(&mut w);
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    assert!(inputs(&w.take_effects(), a).is_empty(), "a watcher's answers are dropped");
    w.panes.get_mut(&a).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    assert_eq!(inputs(&w.take_effects(), a), vec![b"\x1b[1;1R".to_vec()]);
    // Told the scheme changed, having asked (mode 2031); not again for the same one.
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[?2031h")));
    w.take_effects();
    w.set_screen_setup(answering(yori_vt::ColorScheme::Light));
    assert_eq!(inputs(&w.take_effects(), a), vec![b"\x1b[?997;2n".to_vec()]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Light));
    assert!(inputs(&w.take_effects(), a).is_empty());
    // A watcher isn't told.
    w.panes.get_mut(&a).unwrap().presence.driver = None;
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    assert!(inputs(&w.take_effects(), a).is_empty());
}

#[test]
fn the_settings_tab_opens_once_isnt_split_or_kept_and_closes_like_a_pane() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.run(Command::Settings, &[]).unwrap();
    let tab = w.settings_tab.unwrap();
    assert!(w.settings_shown());
    assert_eq!(w.layout.tabs().len(), 2);
    assert_eq!(w.tab_title(w.layout.active().unwrap().id).in_english(), "Settings");
    assert!(w.run(Command::SplitRight, &[]).unwrap_err().in_english().contains("can't be split"));
    assert_eq!((w.saved().groups.len(), w.saved().selected), (1, None), "not kept in window-state.json");
    assert!(w.groups().last().is_some_and(|g| g.place.is_none() && g.label.is_none()), "after every group");
    // Again: the same tab.
    w.run(Command::SelectTab(1), &[]).unwrap();
    w.run(Command::Settings, &[]).unwrap();
    assert_eq!((w.settings_tab, w.layout.tabs().len()), (Some(tab), 2));
    w.run(Command::ClosePane, &[]).unwrap();
    assert_eq!(w.settings_tab, None);
    assert_eq!(w.layout.tabs().len(), 1);
    assert!(w.take_effects().iter().all(|e| !matches!(e, Effect::Detach { .. })), "no terminal to leave");
}

#[test]
fn add_machine_opens_a_card_over_the_window_watching_nearby_once_and_no_tab() {
    use crate::model::connect::ConnectEffect;
    let mut w = connected(None, vec![]);
    started(&mut w);
    let (tabs, focused) = (w.layout.tabs().len(), w.layout.stored_focus());
    w.run(Command::ConnectMachine, &[]).unwrap();
    assert!(w.connect_shown());
    assert_eq!((w.layout.tabs().len(), w.layout.stored_focus()), (tabs, focused), "no tab: a card over the window");
    let look = Effect::Connect(ConnectEffect::WatchNearby);
    let effects = w.take_effects();
    assert!(effects.contains(&look), "{effects:?}");
    assert!(effects.contains(&Effect::Connect(ConnectEffect::Prepare)), "{effects:?}");
    // Again: no second watch while one is under way.
    w.run(Command::ConnectMachine, &[]).unwrap();
    assert!(!w.take_effects().contains(&look));
    w.close_connect();
    assert!(!w.connect_shown());
    assert_eq!(w.layout.tabs().len(), tabs);
    assert_eq!(w.take_effects(), [Effect::Connect(ConnectEffect::StopLooking)], "no more looks; nothing to leave");
}

#[test]
fn closing_the_card_stops_a_pairing_not_yet_ended_and_a_pairing_recorded_reads_the_machines() {
    use crate::model::connect::{ConnectEffect, ConnectNotice};
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.run(Command::OpenPairing, &[]).unwrap();
    assert!(w.connect_shown());
    assert!(w.take_effects().contains(&Effect::Connect(ConnectEffect::OpenWindow { id: 1 })));
    assert!(w.run(Command::OpenPairing, &[]).unwrap_err().in_english().contains("waiting for a device"));
    w.close_connect();
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Connect(ConnectEffect::Stop { id: 1 })), "{effects:?}");
    assert!(w.connect.pairing.is_none());

    w.run(Command::OpenPairing, &[]).unwrap();
    w.take_effects();
    let paired = yori_client::PairingEvent::Paired { name: "desk".into(), fingerprint: fp(7), let_in_by: None };
    w.on_connect(ConnectNotice::Pairing { id: 2, event: paired });
    assert!(w.take_effects().contains(&Effect::Refresh), "the machines are read again");
    assert!(!w.connect_shown(), "it closed itself");
    assert_eq!(w.message_says().as_deref(), Some("Paired with desk: it's in the sidebar now"));
}

#[test]
fn an_ssh_run_starts_behind_the_card_is_followed_answered_and_its_tab_closed_once_it_added_the_machine() {
    use crate::model::connect::{ConnectEffect, ConnectNotice, EventLines, Installing};
    let mut w = connected(None, vec![]);
    let first = started(&mut w);
    w.connect.events_dir = Some("/state".into());
    w.connect.events_tag = "1".into();
    w.run(Command::ConnectMachine, &[]).unwrap();
    w.take_effects();
    let err = w.run(Command::InstallMachine, &["-oProxyCommand=x".into()]).unwrap_err().in_english();
    assert!(err.contains("can't start with a dash"), "{err}");
    assert!(w.take_effects().is_empty(), "nothing started");
    w.connect.yori = Some("/opt/yori".into());
    w.run(Command::InstallMachine, &["deploy@build.example.com".into(), "build-vps".into()]).unwrap();
    // A run that asks (one without `--yes`): its questions as buttons.
    w.connect.run.as_mut().unwrap().auto = false;
    let effects = w.take_effects();
    let Some(Effect::Start { machine, what, pane }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    assert_eq!(machine, &local(), "on this machine");
    assert_eq!(what.session, None, "a session of its own");
    let argv = [
        "/opt/yori",
        "connect",
        "deploy@build.example.com",
        "--name",
        "build-vps",
        "--yes",
        "--accept-new-host-key",
        "--events",
        "/state/connect-1-1.events",
    ]
    .map(String::from);
    assert_eq!(what.command.as_deref(), Some(argv.as_slice()));
    let follow = ConnectEffect::Follow { run: 1, file: "/state/connect-1-1.events".into() };
    assert!(effects.contains(&Effect::Connect(follow)));
    let pane = *pane;
    assert_eq!(w.layout.stored_focus(), Some(first), "its tab stays behind the card");
    assert!(w.connect_shown(), "the card follows it");
    let tab = w.layout.tab_of(pane).unwrap().id;
    assert_eq!(w.tab_title(tab).in_english(), "Adding deploy@build.example.com");
    assert!(w.run(Command::InstallMachine, &["other".into()]).unwrap_err().in_english().contains("under way"));
    w.effects = effects;
    assert_eq!(started(&mut w), pane);
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    assert_eq!(w.installing(), Some(Installing::Running));
    // Its events: the plan and "Go on?", answered by typing into its terminal.
    let feed = |w: &mut T, text: &str| {
        let events = EventLines::default().feed(format!("{text}\n").as_bytes());
        w.on_connect(ConnectNotice::Run { run: 1, events, last: false });
    };
    feed(&mut w, r#"{"event":"looked","summary":"Linux x86_64; no yori there yet"}"#);
    feed(&mut w, r#"{"event":"plan","kind":"install","items":["1. copy"],"note":null}"#);
    assert!(w.run(Command::GoOn, &["yes".into()]).unwrap_err().in_english().contains("isn't being asked"));
    feed(&mut w, r#"{"event":"question","id":"go-on","text":"Go on?"}"#);
    assert!(w.run(Command::GoOn, &["maybe".into()]).is_err());
    w.take_effects();
    w.run(Command::GoOn, &["yes".into()]).unwrap();
    assert_eq!(inputs(&w.take_effects(), pane), [b"y\r".to_vec()]);
    feed(&mut w, r#"{"event":"answer","id":"go-on","yes":true}"#);
    feed(&mut w, r#"{"event":"question","id":"linger","text":"Keep its terminals running?"}"#);
    w.run(Command::Linger, &["no".into()]).unwrap();
    assert_eq!(inputs(&w.take_effects(), pane), [b"n\r".to_vec()]);
    feed(&mut w, r#"{"event":"done","result":"installed","name":"build-vps","rtt_ms":2,"warning":null}"#);
    assert!(!w.connect_shown(), "added: the card closed itself");
    assert_eq!(w.message_says().as_deref(), Some("build-vps is connected"));
    assert!(w.take_effects().contains(&Effect::Refresh));
    // Its terminal ends: the rest of its file is read, then its tab closes.
    w.on_pane_event(pane, Event::Exited(Some(0)));
    assert!(w.take_effects().contains(&Effect::Connect(ConnectEffect::Unfollow { run: 1 })));
    assert!(w.layout.tab_of(pane).is_some());
    w.on_connect(ConnectNotice::Run { run: 1, events: vec![], last: true });
    assert!(w.layout.tab_of(pane).is_none(), "its tab closed");
    assert!(w.connect.run.is_none());
}

#[test]
fn a_failed_run_keeps_its_tab_and_show_details_shows_it() {
    use crate::model::connect::{ConnectNotice, EventLines};
    let mut w = connected(None, vec![]);
    let first = started(&mut w);
    w.connect.events_dir = Some("/state".into());
    w.run(Command::InstallMachine, &["deploy@build".into()]).unwrap();
    let pane = started(&mut w);
    let events = EventLines::default().feed(b"{\"event\":\"failed\",\"why\":\"stopped (Ctrl-C)\",\"undone\":null}\n");
    w.on_connect(ConnectNotice::Run { run: 1, events, last: false });
    assert!(w.connect_shown(), "the card says why");
    assert_eq!(w.layout.stored_focus(), Some(first));
    w.on_pane_event(pane, Event::Exited(Some(1)));
    w.on_connect(ConnectNotice::Run { run: 1, events: vec![], last: true });
    assert!(w.layout.tab_of(pane).is_some(), "kept for Show details");
    w.show_run(false).unwrap();
    assert!(!w.connect_shown());
    assert_eq!(w.layout.stored_focus(), Some(pane));
    // Opened again: still saying why; Try again is a new run.
    w.run(Command::ConnectMachine, &[]).unwrap();
    assert_eq!(w.connect.shows(), "run");
    w.take_effects();
    w.try_again().unwrap();
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
}

#[test]
fn ssh_hosts_already_added_are_not_offered() {
    let mut w = connected(None, vec![]);
    w.connect.hosts = vec!["build".into(), "pi".into()];
    assert_eq!(w.hosts_to_add(), ["build", "pi"]);
    assert!(crate::model::connect::is_host("deploy@build", "build"));
    assert!(!crate::model::connect::is_host("deploy@build2", "build"));
}

#[test]
fn jump_anywhere_lists_sessions_their_terminals_tabs_commands_and_themes() {
    let mut two = terminal("pair", TerminalState::Running);
    let mut second = two.terminals[0].clone();
    second.id = TerminalId::new("pair-2");
    second.name = "pair 2".into();
    two.terminals.push(second);
    let mut w = connected(None, vec![two, terminal("solo", TerminalState::Exited { code: Some(1), ended_by: None })]);
    started(&mut w);
    w.run(Command::Jump, &[]).unwrap();
    let items = w.jump_items();
    let kinds: Vec<(&str, String)> = items.iter().map(|i| (i.target.kind(), i.target.id())).collect();
    assert_eq!(
        &kinds[..4],
        [
            ("session", "pair".to_string()),
            ("terminal", "pair".to_string()),
            ("terminal", "pair-2".to_string()),
            ("session", "solo".to_string()),
        ]
    );
    assert_eq!(items[3].in_english().1, "session · exited");
    assert!(kinds.contains(&("tab", w.layout.tabs()[0].id.to_string())));
    assert!(!kinds.iter().any(|(_, id)| id == "jump" || id == "session.open" || id == "theme.switch"));
    let split = items.iter().find(|i| i.target == Target::Command(Command::SplitRight)).unwrap();
    assert_eq!(split.key.as_deref(), Some("⌘D"));
    assert!(kinds.contains(&("theme", "light".to_string())) && kinds.contains(&("theme", "system".to_string())));
    let theme = items.iter().find(|i| i.target == Target::Theme("system".into())).unwrap();
    assert_eq!(theme.in_english().1, "theme");
    // ⌘K again closes it.
    assert!(w.win().jump.is_some());
    w.run(Command::Jump, &[]).unwrap();
    assert!(w.win().jump.is_none());
    // A terminal: its session opens, and its pane has the focus.
    w.open_terminal(local().as_str(), "pair", "pair-2").unwrap();
    let focused = w.layout.stored_focus().and_then(|p| w.panes.get(&p)).unwrap();
    assert_eq!(focused.terminal.as_ref().map(|t| t.as_str()), Some("pair-2"));
    assert!(w.open_terminal(local().as_str(), "nope", "nope").is_err());
}

#[test]
fn a_program_flooding_queries_gets_answers_only_within_the_budget() {
    // The review's case: 80,000 `CSI 6n` while the program reads
    // nothing. Only the burst goes; the rest is dropped and counted.
    let mut w = connected(None, vec![]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    let a = driving(&mut w);
    w.take_effects();
    // The clock stands still while it's fed, so only the burst goes
    // however long the feeding takes on a busy machine.
    w.replies_at = Some(std::time::Instant::now());
    let flood = b"\x1b[6n".repeat(80_000);
    for chunk in flood.chunks(64 << 10) {
        w.on_pane_event(a, Event::Output(Bytes::copy_from_slice(chunk)));
    }
    let sent_bytes = inputs(&w.take_effects(), a).concat();
    let sent = sent_bytes.len();
    let burst = super::super::pane::REPLY_BURST;
    assert!(sent <= burst && sent >= burst - 16, "the burst goes, and only it: {sent}");
    let answer = b"\x1b[1;1R".len();
    assert_eq!(w.panes[&a].replies_dropped as usize, 80_000 - sent / answer);
    // Every answer sent is whole.
    let answers = super::super::pane::split_answers(&sent_bytes);
    assert!(answers.iter().all(|r| r.starts_with(b"\x1b[") && r.ends_with(b"R")), "a cut answer");
    // The budget refills.
    let mut budget = super::super::pane::ReplyBudget::default();
    let t = std::time::Instant::now();
    assert!(budget.spend(t, super::super::pane::REPLY_BURST));
    assert!(!budget.spend(t, 1));
    assert!(budget.spend(t + std::time::Duration::from_secs(1), super::super::pane::REPLY_RATE));
    assert!(!budget.spend(t + std::time::Duration::from_secs(1), 1));
}

#[test]
fn answers_split_whole_and_wait_until_a_paste_has_ended() {
    use super::super::pane::split_answers;
    let both = b"\x1b[1;1R\x1b]11;rgb:1111/1414/1919\x1b\\\x1bP1$r2 q\x1b\\";
    assert_eq!(split_answers(both), vec![&b"\x1b[1;1R"[..], b"\x1b]11;rgb:1111/1414/1919\x1b\\", b"\x1bP1$r2 q\x1b\\"]);
    let mut w = connected(None, vec![]);
    w.set_screen_setup(answering(yori_vt::ColorScheme::Dark));
    let a = driving(&mut w);
    w.take_effects();
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    let mut sent = inputs(&w.take_effects(), a);
    // The program asks mid-paste: the answer waits.
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    assert!(inputs(&w.take_effects(), a).is_empty());
    while w.is_pasting() {
        w.pump_paste();
        sent.extend(inputs(&w.take_effects(), a));
    }
    assert_eq!(sent.last().map(Vec::as_slice), Some(&b"\x1b[1;1R"[..]), "after the paste's end");
    assert!(sent[sent.len() - 2].ends_with(PASTE_END));
    // A paste cut off: its end, then the answers.
    assert!(w.paste_to(a, bracketed(10 * PASTE_PIECE)));
    w.take_effects();
    w.on_pane_event(a, Event::Output(Bytes::from_static(b"\x1b[6n")));
    w.on_pane_event(a, Event::Error("refused".into()));
    let after = inputs(&w.take_effects(), a);
    assert_eq!(after, vec![PASTE_END.to_vec(), b"\x1b[1;1R".to_vec()]);
}

#[test]
fn what_was_used_is_remembered_most_recent_first_and_bounded() {
    let mut w = connected(None, vec![]);
    for i in 0..(jump::RECENT_KEPT + 5) {
        w.used(Target::Theme(i.to_string()));
    }
    w.used(Target::Theme("3".into()));
    assert_eq!(w.recent.len(), jump::RECENT_KEPT);
    assert_eq!(w.recent[0], Target::Theme("3".into()));
    assert_eq!(w.recent.iter().filter(|t| **t == Target::Theme("3".into())).count(), 1);
}

// ---- the strip and the structures ----

/// A session `id` of `terminals`, its structure one tab of each list
/// in `tabs` (side by side).
pub(super) fn structured(id: &str, terminals: &[&str], tabs: &[&[&str]]) -> Session {
    let mut s = terminal(id, TerminalState::Running);
    s.terminals = terminals
        .iter()
        .map(|t| {
            let mut t = terminal(t, TerminalState::Running).terminals.remove(0);
            t.session = s.id.clone();
            t
        })
        .collect();
    for tab in tabs {
        let mut stabs: Vec<STab> = Vec::new();
        let (first, rest) = tab.split_first().unwrap();
        let pane = yori_client::PaneId::fresh();
        let tab_id = yori_client::TabId::fresh();
        st::apply(
            &mut stabs,
            &Op::Begin(vec![STab { id: tab_id, root: SNode::pane(pane, Some(TerminalId::new(*first))) }]),
        );
        let mut last = pane;
        for t in rest {
            let new = yori_client::PaneId::fresh();
            let op = Op::Split {
                pane: last,
                axis: yori_client::Axis::Right,
                split: yori_client::SplitId::fresh(),
                new,
                terminal: Some(TerminalId::new(*t)),
            };
            st::apply(&mut stabs, &op);
            last = new;
        }
        s.structure.tabs.push(yori_client::Tab { id: tab_id, root: stabs[0].root.to_node().unwrap() });
    }
    s
}

#[test]
fn an_edit_shows_at_once_and_one_refused_is_undone_with_its_reason_in_the_pane_bar() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::SplitRight, &[]).unwrap();
    // Drawn before its terminal has even started.
    assert_eq!(w.pane_rects().len(), 2);
    let effects = w.take_effects();
    let Some(Effect::Start { pane: b, what, .. }) = effects.first().cloned() else { panic!("{effects:?}") };
    let session = what.session.clone().unwrap();
    // Another device closed the pane meanwhile: the daemon refuses the split.
    w.refuse = Some("that pane was closed on desktop".into());
    let id = format!("term{}", b.0);
    w.on_started(b, Ok(Started { session, terminal: TerminalId::new(&id) }));
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Detach { pane: b }), "undone: {effects:?}");
    assert_eq!(w.pane_rects().len(), 1);
    assert!(!w.panes.contains_key(&b));
    assert_eq!(w.panes[&a].note().in_english().as_deref(), Some("that pane was closed on desktop"));
    assert!(w.strip.pending.is_empty(), "nothing waits: {:?}", w.strip.pending);
    // An edit the daemon makes stays drawn after its answer.
    w.run(Command::SplitDown, &[]).unwrap();
    started(&mut w);
    assert_eq!(w.pane_rects().len(), 2);
    assert_eq!(w.local_sessions()[0].structure.tabs[0].root.panes().len(), 2);
}

#[test]
fn a_session_with_no_structure_gets_one_tab_when_first_opened_and_another_device_sees_its_tabs() {
    let mut w = connected(None, vec![structured("cli", &["cli-1", "cli-2"], &[])]);
    started(&mut w);
    w.run(Command::OpenSession, &["cli".into()]).unwrap();
    let effects = w.take_effects();
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).count(), 2, "{effects:?}");
    let cli = w.local_sessions().iter().find(|s| s.id.as_str() == "cli").unwrap();
    assert_eq!(cli.structure.tabs.len(), 1, "written to its structure");
    assert_eq!(cli.structure.tabs[0].root.panes().len(), 2, "its terminals side by side");
    // A second device: the same tabs and splits, opening nothing new.
    let mut there = connected(None, crate::model::workspace::tests::listed_again(w.local_sessions()));
    let effects = there.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Start { .. })), "{effects:?}");
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).count(), 3);
    assert_eq!(there.layout.tabs().len(), 2);
    // (Its groups in its own order: the machine's, as it first saw them.)
    let shapes = |w: &Workspace| {
        let mut s = w.layout.tabs().iter().map(|t| t.root.panes().len()).collect::<Vec<_>>();
        s.sort();
        s
    };
    assert_eq!(shapes(&there), shapes(&w));
}

/// A helper is in no tab until someone opens it: a
/// session opened with no tabs shows its other terminals.
#[test]
fn a_session_first_opened_leaves_its_helpers_out_of_its_tab() {
    let mut session = structured("cli", &["cli-1", "cli-2", "cli-3"], &[]);
    session.terminals[1].parent = Some(session.terminals[0].id.clone());
    let mut w = connected(None, vec![session]);
    started(&mut w);
    w.run(Command::OpenSession, &["cli".into()]).unwrap();
    w.take_effects();
    let cli = w.local_sessions().iter().find(|s| s.id.as_str() == "cli").unwrap();
    let shown: Vec<String> = cli.structure.tabs[0].root.panes().iter().map(|(_, t)| t.as_str().to_string()).collect();
    assert_eq!(shown, ["cli-1", "cli-3"], "the helper, cli-2, has no pane");
}

#[test]
fn groups_are_in_this_devices_order_labelled_and_tabs_move_only_within_their_own() {
    let mut w = connected(None, vec![]);
    let a = started(&mut w);
    w.run(Command::NewTab, &[]).unwrap();
    let b = started(&mut w);
    w.run(Command::NewSession, &[]).unwrap();
    let c = started(&mut w);
    let tab = |w: &T, p: PaneId| w.layout.tab_of(p).unwrap().id;
    let (ta, tb, tc) = (tab(&w, a), tab(&w, b), tab(&w, c));
    let groups = w.groups();
    assert_eq!(groups.iter().map(|g| g.tabs.clone()).collect::<Vec<_>>(), vec![vec![ta, tb], vec![tc]]);
    assert_eq!(label(&groups[0]), format!("term{}", a.0), "this machine's: the session's name alone");
    // ⌘1–9 and the next and previous keys cross groups.
    w.run(Command::SelectTab(3), &[]).unwrap();
    assert_eq!(w.layout.active().map(|t| t.id), Some(tc));
    w.run(Command::NextSession, &[]).unwrap();
    assert_eq!(w.layout.active().map(|t| t.id), Some(ta), "wrapping to the first group's first tab");
    w.run(Command::PreviousSession, &[]).unwrap();
    assert_eq!(w.layout.active().map(|t| t.id), Some(tc));
    // A tab moves within its group, and the session's structure has it so.
    w.move_tab(tb, ta).unwrap();
    w.take_effects();
    assert_eq!(w.groups()[0].tabs, vec![tb, ta]);
    let first = &w.local_sessions().iter().find(|s| s.id.as_str() == format!("term{}", a.0)).unwrap().structure;
    assert_eq!(first.tabs[0].root.panes()[0].0, key(&w, b));
    assert!(w.move_tab(ta, tc).unwrap_err().in_english().contains("stays in its session's group"));
    // Groups move by their label: this device's own order.
    w.move_group(tc, tb);
    assert_eq!(w.groups().iter().map(|g| g.tabs[0]).collect::<Vec<_>>(), vec![tc, tb]);
    let order: Vec<String> = w.saved().groups.iter().map(|g| g.session.clone()).collect();
    assert_eq!(order, vec![format!("term{}", c.0), format!("term{}", a.0)]);
    // Another machine's session: labelled with its name, its dots dulled
    // and its structure read-only while it isn't answering.
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner)]);
    let build = MachineId::of(&fp(3));
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(5)));
    w.on_machine_sessions(&build, vec![structured("deploy", &["d-1"], &[&["d-1"]])]);
    let last = w.groups().last().cloned().unwrap();
    assert_eq!((label(&last).as_str(), last.dimmed, last.dulled), ("deploy · build", false, false));
    let place = last.place.clone().unwrap();
    assert_eq!(w.editable(&place), Ok(()));
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert!(w.groups().last().unwrap().dulled);
    assert_eq!(w.editable(&place).in_english(), Err("build isn't answering".into()));
    // Its tabs keep it connected, past the 32 clients too.
    assert!(w.tabbed.contains(&build));
    let items = w.jump_items();
    assert!(
        items.iter().any(|i| i.title.in_english() == "deploy" && i.in_english().1.ends_with("deploy · build")),
        "{items:?}"
    );
}

#[test]
fn the_launch_cache_shows_tabs_dimmed_and_read_only_until_the_machine_answers_then_its_own() {
    let here = MachineId::new("4f2c91d077aba91e");
    let api = structured("api", &["api-1", "api-2"], &[&["api-1", "api-2"]]);
    let gone = structured("gone", &["g-1"], &[&["g-1"]]);
    let cached = super::super::cache::Cached::of(&here, "box", true, &[api.clone().into(), gone.into()], None);
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), None, "box".into(), Some("/home/me".into()));
    w.set_geometry(geometry());
    w.show_cached(vec![cached]);
    let groups = w.groups();
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|g| g.dimmed && g.dulled), "{groups:?}");
    assert!(w.panes.values().all(|p| p.status.note().in_english().as_deref() == Some("connecting to the daemon…")));
    assert!(w.take_effects().is_empty(), "nothing attaches before its machine answers");
    assert_eq!(w.run(Command::SplitRight, &[]).unwrap_err().in_english(), "not connected to the daemon");
    // It answers: replaced whole by what it says (`gone` has gone).
    w.on_this_machine(here.clone(), "box".into());
    w.on_connected();
    w.on_sessions(vec![api]);
    let groups = w.groups();
    assert_eq!(groups.len(), 1);
    assert!(!groups[0].dimmed && !groups[0].dulled);
    let effects = w.take_effects();
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Attach { .. })).count(), 2, "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Start { .. })), "its tabs are there: no first launch");
    let cache = w.take_cache_writes();
    assert_eq!(cache.len(), 1);
    assert_eq!((cache[0].id(), cache[0].sessions.len()), (here, 1));
}

#[test]
fn a_part_1_layout_moves_into_the_sessions_structures_once() {
    // Api has no structure yet, docs has one, and the
    // third tab's terminal has gone.
    let part1 = |terminal: &str| SavedNode::Pane { terminal: Some(terminal.into()) };
    let saved = Saved {
        version: super::super::persist::PART_1,
        required: Vec::new(),
        window: SavedWindow {
            width: 1200.0,
            height: 800.0,
            x: None,
            y: None,
            sidebar_width: 280.0,
            sidebar_visible: true,
            // What the sidebar kept in the same format (its star, order,
            // collapsed and known machines) comes over unchanged.
            star: Some(MachineId::of(&fp(3)).to_string()),
            machine_order: vec![MachineId::of(&fp(4)).to_string(), MachineId::of(&fp(3)).to_string()],
            collapsed: vec![MachineId::of(&fp(4)).to_string()],
            known_machines: vec![MachineId::of(&fp(3)).to_string(), MachineId::of(&fp(4)).to_string()],
            ..Default::default()
        },
        groups: Vec::new(),
        hidden: Vec::new(),
        selected: None,
        focus: Vec::new(),
        tabs: vec![
            SavedTab {
                root: SavedNode::Split {
                    axis: "down".into(),
                    ratio: 0.3,
                    first: Box::new(part1("api-1")),
                    second: Box::new(part1("api-2")),
                },
                focus: 1,
            },
            SavedTab { root: part1("docs-1"), focus: 0 },
            SavedTab { root: part1("gone"), focus: 0 },
        ],
        active: 0,
        files: Default::default(),
        layouts: Vec::new(),
        windows: Vec::new(),
        browsers: Vec::new(),
        closing: Vec::new(),
        other: Default::default(),
    };
    let sessions = vec![structured("api", &["api-1", "api-2"], &[]), structured("docs", &["docs-1"], &[&["docs-1"]])];
    let mut w = connected(Some(saved), sessions);
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Start { .. })), "{effects:?}");
    let api = &w.local_sessions().iter().find(|s| s.id.as_str() == "api").unwrap().structure;
    assert_eq!(api.tabs.len(), 1, "given part 1's tab");
    let yori_client::Node::Split { axis, ratio, .. } = &api.tabs[0].root else { panic!("{api:?}") };
    assert_eq!(*axis, yori_client::Axis::Down);
    assert!((ratio.share() - 0.3).abs() < 1e-3);
    let docs = &w.local_sessions().iter().find(|s| s.id.as_str() == "docs").unwrap().structure;
    assert_eq!(docs.tabs.len(), 1, "the machine's wins");
    assert_eq!(
        w.message_says().as_deref(),
        Some("the tabs kept here for docs were dropped: this machine already has its own")
    );
    // The tab shown and its focus came over; the file keeps only this device's own.
    let focused = w.layout.stored_focus().and_then(|p| w.panes.get(&p)).unwrap();
    assert_eq!(focused.terminal.as_ref().map(|t| t.as_str()), Some("api-2"));
    let after = w.saved();
    assert_eq!(after.version, VERSION);
    assert!(after.tabs.is_empty());
    assert_eq!(after.window.sidebar_width, 280.0);
    assert_eq!(after.window.star.as_deref(), Some(MachineId::of(&fp(3)).as_str()));
    assert_eq!(after.window.machine_order.len(), 2);
    assert_eq!(after.window.collapsed, vec![MachineId::of(&fp(4)).to_string()]);
    assert_eq!(after.window.known_machines.len(), 2);
    // Once: launched again from what it wrote, nothing more is given.
    let mut again = connected(Some(after.clone()), crate::model::workspace::tests::listed_again(w.local_sessions()));
    again.take_effects();
    assert!(again.strip.pending.is_empty());
    assert_eq!(again.layout.tabs().len(), 2);
}

/// An older format 1 file (its machines and its tabs) reads as part 1's; what
/// this writes reads back; and a newer format is left alone, never written
/// over.
#[test]
fn a_part_1_file_is_read_and_a_newer_one_left_alone() {
    let dir = std::env::temp_dir().join(format!("yori-app-migrate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(super::super::persist::COPY_FILE);
    let t56 = serde_json::json!({
        "version": 1,
        "window": {"width": 1200.0, "height": 800.0, "sidebar_width": 280.0, "sidebar_visible": true,
                   "star": MachineId::of(&fp(3)).as_str(), "collapsed": [MachineId::of(&fp(4)).as_str()],
                   "machine_order": [], "known_machines": [MachineId::of(&fp(3)).as_str()]},
        "tabs": [{"root": {"pane": {"terminal": "api-1"}}, "focus": 0}],
        "active": 0,
    });
    std::fs::write(&path, t56.to_string()).unwrap();
    let super::super::persist::Opened { mut store, saved: read, .. } = super::super::persist::Store::open(&dir);
    let read = read.expect("an older format 1 file reads");
    assert_eq!((read.version, read.tabs.len()), (super::super::persist::PART_1, 1));
    let w56 = connected(Some(read), vec![structured("api", &["api-1"], &[])]);
    assert_eq!(w56.machines.star, Some(MachineId::of(&fp(3))));
    assert!(w56.machines.collapsed.contains(&MachineId::of(&fp(4))));
    assert!(matches!(store.save(w56.saved()).unwrap(), Saving::Written { .. }));
    assert_eq!(super::super::persist::Store::open(&dir).saved, Some(w56.saved()));
    std::fs::remove_file(dir.join(super::super::persist::STATE_FILE)).unwrap();
    std::fs::write(&path, "{\"version\": 9, \"window\": {}}").unwrap();
    let super::super::persist::Opened { mut store, saved: read, said } = super::super::persist::Store::open(&dir);
    assert!(read.is_none() && said.first().is_some_and(|p| p.in_english().contains("newer Yori")));
    assert_eq!(store.save(w56.saved()).unwrap(), Saving::LeftAlone, "never written over");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"version\": 9, \"window\": {}}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn at_most_128_tabs_are_open_on_this_device() {
    let names: Vec<String> = (0..130).map(|i| format!("t{i}")).collect();
    let terminals: Vec<&str> = names.iter().map(String::as_str).collect();
    let tabs: Vec<&[&str]> = terminals.iter().map(std::slice::from_ref).collect();
    let mut w = connected(None, vec![structured("many", &terminals, &tabs)]);
    w.take_effects();
    assert_eq!(w.layout.tabs().len(), MAX_TABS, "the rest aren't drawn");
    let err = w.run(Command::NewTab, &[]).unwrap_err().in_english();
    assert_eq!(err, "at most 128 tabs are open on this device: close some first");
    assert!(w.run(Command::NewSession, &[]).is_err());
}

// ---- many machines ----

pub(super) fn fp(n: u8) -> yori_client::Fingerprint {
    super::super::machines::tests_support::fingerprint(n)
}

pub(super) fn dialed(name: &str, n: u8, gives: yori_client::Gives) -> yori_client::Machine {
    yori_client::Machine {
        name: name.into(),
        fingerprint: fp(n),
        addresses: vec!["10.0.0.3:4710".into()],
        gives,
        ssh: None,
        last_seen: None,
        let_in: vec![],
        relay: None,
    }
}

pub(super) fn kai_gives() -> yori_client::Gives {
    yori_client::Gives::Sessions(vec![yori_client::GivenSession {
        session: SessionId::new("pair"),
        name: Some("pairing".into()),
        role: yori_client::Role::Viewer,
    }])
}

/// A laptop that dials build (an Owner) and kai-box (one shared session).
pub(super) fn with_machines() -> (T, MachineId, MachineId) {
    let mut w = connected(None, vec![]);
    w.on_this_machine(MachineId::of(&fp(1)), "laptop".into());
    w.take_effects();
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    (w, MachineId::of(&fp(3)), MachineId::of(&fp(4)))
}

#[test]
fn a_machine_reached_before_the_app_opened_says_when_in_its_row_and_jump_anywhere() {
    // This home's daemon lists when a
    // client of it last reached build (two days ago); the app's first
    // dial finds it off: "offline · seen 2 days ago", not "offline".
    let (mut w, build, kai) = with_machines();
    let two_days = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400 + 30);
    let mut listed = dialed("build", 3, yori_client::Gives::Owner);
    listed.last_seen = Some(two_days);
    w.on_machines(vec![listed, dialed("kai-box", 4, kai_gives())]);
    let offline = || Reach::Offline { why: "no answer".into(), silent: true, last_seen: None };
    assert!(w.on_machine_reach(&build, offline()));
    w.on_machine_reach(&kai, offline());
    let now = std::time::SystemTime::now();
    assert_eq!(w.machines.get(&build).unwrap().meta(now).in_english().unwrap_or_default(), "offline · seen 2 days ago");
    assert_eq!(w.machines.get(&kai).unwrap().meta(now).in_english().unwrap_or_default(), "offline", "never reached");
    let item = w.jump_items().into_iter().find(|i| i.title.in_english() == "build").expect("build in Jump anywhere");
    assert_eq!(item.in_english().1, "machine · offline · seen 2 days ago");
}

#[test]
fn every_machine_this_home_dials_is_kept_connected() {
    let (mut w, build, kai) = with_machines();
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Keep { machines: vec![build.clone(), kai.clone()] }), "{effects:?}");
    assert_eq!(w.machines.get(&build).unwrap().reach, Reach::Connecting);
    // Told again only when the set changes.
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Keep { .. })));
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner)]);
    assert_eq!(w.take_effects(), vec![Effect::Keep { machines: vec![build] }]);
}

#[test]
fn the_star_sets_where_a_new_session_starts_and_a_starred_machine_not_answering_starts_nothing() {
    let (mut w, build, _) = with_machines();
    w.take_effects();
    // By default this machine, in its home folder.
    w.run(Command::NewSession, &[]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::Start { machine, what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    let home = Some(std::path::Path::new("/home/me"));
    assert_eq!((machine, what.folder.as_deref()), (&MachineId::of(&fp(1)), home));
    // Starred build, answering: there, in its daemon's home folder.
    w.run(Command::StarMachine, &["build".into()]).unwrap();
    assert!(w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(18))));
    // (Until it has listed its sessions, its structures aren't known:
    // nothing is opened there.)
    assert_eq!(w.run(Command::NewSession, &[]).in_english(), Err("build isn't connected yet".to_string()));
    w.on_machine_sessions(&build, Vec::new());
    w.run(Command::NewSession, &[]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::Start { machine, what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    assert_eq!((machine, what.folder.as_ref(), what.session.as_ref()), (&build, None, None));
    assert_eq!(w.saved().window.star.as_deref(), Some(build.as_str()));
    // Not answering: it says so and starts nothing, never elsewhere.
    w.on_machine_reach(&build, Reach::NotAnswering);
    let tabs = w.layout.tabs().len();
    assert_eq!(w.run(Command::NewSession, &[]).in_english(), Err("build isn't answering".to_string()));
    assert_eq!(w.layout.tabs().len(), tabs);
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })));
    // The refusal is said until build's state changes, and no longer:
    // the footer never keeps saying a machine isn't answering.
    assert_eq!(w.footer_says().as_deref(), Some("build isn't answering"));
    w.on_machine_reach(&build, Reach::Offline { why: "gone".into(), silent: false, last_seen: None });
    assert_eq!(w.footer(), None);
    assert_eq!(w.run(Command::NewSession, &[]).in_english(), Err("build is offline".to_string()));
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(2)));
    assert_eq!(w.footer(), None, "heard again: nothing is said");
    // Another refusal, about no machine, stays until the next command.
    assert!(w.run(Command::StarMachine, &["nowhere".into()]).is_err());
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert!(w.footer_says().is_some_and(|m| m.contains("nowhere")));
}

#[test]
fn a_viewer_sees_a_session_with_no_structure_side_by_side_here_only_and_changes_nothing() {
    // Kai-box shares `pair` with
    // this home as a Viewer, and nobody has given it a tab yet.
    let (mut w, _, kai) = with_machines();
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(3)));
    let mut pair = structured("pair", &["p-1", "p-2"], &[]);
    pair.name = "pair".into();
    pair.role = Role::Viewer;
    w.on_machine_sessions(&kai, vec![pair]);
    w.take_effects();
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Arrange { .. })), "nothing sent: {effects:?}");
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Attach { machine, .. } if *machine == kai)).count(), 2);
    let group = w.groups().last().cloned().unwrap();
    assert_eq!(label(&group), "pair · kai-box");
    assert!(w.sessions_of(&kai)[0].structure.tabs.is_empty(), "its structure untouched");
    // Splitting refuses, saying why; closing its last pane takes the tab
    // from this strip only.
    let err = w.run(Command::SplitRight, &[]).unwrap_err();
    assert_eq!(err.in_english(), "only owners and editors change pair's layout");
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.groups().iter().all(|g| label(g) != "pair · kai-box"));
    // A Viewer's close never ends a terminal.
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Arrange { .. } | Effect::EndChecked { .. })));
}

#[test]
fn a_viewer_is_told_who_drives_without_the_take_and_taking_says_why_not() {
    // Kai-box gives this home `pair`
    // as a Viewer (its grant: "watch only").
    let (mut w, build, kai) = with_machines();
    let rtt = Reach::online(std::time::Duration::from_millis(3));
    w.on_machine_reach(&kai, rtt.clone());
    let pair = Session { role: Role::Viewer, ..terminal("pair", TerminalState::Running) };
    w.on_machine_sessions(&kai, vec![pair]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    let watching = w.layout.stored_focus().unwrap();
    w.on_pane_event(watching, Event::Redraw(Bytes::new()));
    let ubuntu = Some(crate::model::pane::driver_for_tests("ubuntu", false, None));
    w.panes.get_mut(&watching).unwrap().presence.driver = ubuntu.clone();
    assert!(w.watches_only(&w.panes[&watching]));
    let bar = super::super::panebar::bar(&w, &w.seen_pane(watching).unwrap());
    assert_eq!(bar.driver.map(|driver| driver.whole()).in_english().as_deref(), Some("ubuntu drives"));
    w.take_effects();
    // ⌘J says why, in the footer as every refusal is, and asks nothing.
    assert_eq!(w.run(Command::TakeOrHandBack, &[]).in_english(), Err("viewers can't drive".to_string()));
    assert_eq!(w.footer_says().as_deref(), Some("viewers can't drive"));
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Take { .. })));
    // An Owner of the machine (build) is still offered it, and takes.
    w.on_machine_reach(&build, rtt);
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let owned = w.layout.stored_focus().unwrap();
    w.on_pane_event(owned, Event::Redraw(Bytes::new()));
    w.panes.get_mut(&owned).unwrap().presence.driver = ubuntu;
    assert!(!w.watches_only(&w.panes[&owned]));
    let bar = super::super::panebar::bar(&w, &w.seen_pane(owned).unwrap());
    assert_eq!(bar.driver.map(|driver| driver.whole()).in_english().as_deref(), Some("ubuntu drives · take"));
    w.take_effects();
    w.run(Command::TakeOrHandBack, &[]).unwrap();
    assert_eq!(w.take_effects(), vec![Effect::Take { pane: owned }]);
}

/// Build's session `far` open in a pane, build answering; the Share
/// dialog's effects only.
pub(super) fn sharing_far() -> (T, MachineId) {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    w.take_effects();
    (w, build)
}

pub(super) fn shares(effects: Vec<Effect>) -> Vec<super::super::share::ShareEffect> {
    effects
        .into_iter()
        .filter_map(|e| match e {
            Effect::Share(e) => Some(e),
            _ => None,
        })
        .collect()
}

fn made(ask: u64, role: Role) -> super::super::share::ShareNotice {
    let invite = yori_client::Invite {
        id: yori_client::InviteId::for_tests(9),
        session: SessionId::new("far"),
        session_name: Some("far".into()),
        role,
        expires: std::time::SystemTime::now() + std::time::Duration::from_secs(600),
        uses: 1,
        waiting: true,
        anywhere: None,
    };
    let machine = MachineId::of(&fp(3));
    super::super::share::ShareNotice::Invited {
        ask,
        by: crate::model::layout::WindowId::FIRST,
        machine,
        result: Ok((invite, "otter-lamp-49-river".into())),
    }
}

#[test]
fn the_share_dialog_makes_nothing_until_asked_and_a_changed_choice_takes_the_code_away() {
    use super::super::share::{ShareEffect, Works};
    let (mut w, build) = sharing_far();
    w.run(Command::Share, &[]).unwrap();
    let d = w.win().share.as_ref().unwrap();
    assert_eq!((d.session_name.as_str(), d.role, d.works, d.code), ("far", Role::Viewer, Works::TenMinutes, None));
    // Opening it hears who has access changing there,
    // reads who has access, and makes no invite.
    w.share_turn(std::time::Instant::now());
    assert_eq!(
        shares(w.take_effects()),
        vec![ShareEffect::Hear { machine: build.clone() }, ShareEffect::Read { machine: build.clone(), read: 1 }]
    );
    w.share_choose_role(Role::Editor);
    w.share_make().unwrap();
    let asked = shares(w.take_effects());
    let [ShareEffect::Invite { ask, machine, role, expires, .. }] = asked.as_slice() else { panic!("{asked:?}") };
    assert_eq!((machine, *role, expires.as_secs()), (&build, Role::Editor, 600));
    let ask = *ask;
    // Asking again while it's made makes no second one.
    w.share_make().unwrap();
    assert!(shares(w.take_effects()).is_empty());
    w.on_share(made(ask, Role::Editor));
    // The line names build as this home dials it first.
    assert_eq!(w.share_line().as_deref(), Some("yori join otter-lamp-49-river --at 10.0.0.3:4710"));
    w.share_copied(super::super::share::Copied::Line);
    assert_eq!(w.win().share.as_ref().unwrap().copied, Some(super::super::share::Copied::Line));
    // A choice changed takes the code away, and offers it again.
    w.take_effects();
    w.share_choose_works(Works::OneHour);
    let gone = shares(w.take_effects());
    assert!(gone.contains(&ShareEffect::StopWaiting { ask }), "{gone:?}");
    assert!(gone.iter().any(|e| matches!(e, ShareEffect::Revoke { .. })), "{gone:?}");
    let d = w.win().share.as_ref().unwrap();
    assert!(d.code.is_none() && d.copied.is_none() && w.share_line().is_none());
    assert!(w.invitations.is_empty());
    // Closed while one is made: it isn't wanted, so it is taken away.
    w.share_make().unwrap();
    let ask = match shares(w.take_effects()).as_slice() {
        [ShareEffect::Invite { ask, .. }] => *ask,
        other => panic!("{other:?}"),
    };
    w.share_close();
    w.on_share(made(ask, Role::Editor));
    let gone = shares(w.take_effects());
    assert!(gone.contains(&ShareEffect::StopWaiting { ask }), "{gone:?}");
    assert!(gone.iter().any(|e| matches!(e, ShareEffect::Revoke { .. })), "{gone:?}");
    assert!(w.invitations.is_empty() && w.win().share.is_none());
}

#[test]
fn a_join_is_asked_about_in_its_dialog_opened_again_and_only_a_click_lets_them_in() {
    use super::super::share::ShareEffect;
    let (mut w, _) = sharing_far();
    w.run(Command::Share, &[]).unwrap();
    w.share_make().unwrap();
    let ask = match shares(w.take_effects()).as_slice() {
        [.., ShareEffect::Invite { ask, .. }] => *ask,
        other => panic!("{other:?}"),
    };
    w.on_share(made(ask, Role::Viewer));
    // Closed meanwhile: the question opens it again, over the window.
    w.share_close();
    assert!(w.win().share.is_none());
    let join = yori_client::JoinId::for_tests(5);
    let event = yori_client::InviteEvent::JoinRequest {
        join,
        name: "kai".into(),
        fingerprint: fp(7),
        code: "482913".into(),
        key: None,
    };
    w.on_share(super::super::share::ShareNotice::Invitation { ask, event });
    let q = w.win().share.as_ref().and_then(|d| d.question.clone()).expect("asked");
    assert_eq!(
        crate::language::Said::from(q.text("far")).in_english(),
        format!("kai ({}) wants to join far as a viewer. Does their screen show 482 · 913?", fp(7).short())
    );
    w.take_effects();
    // Closing it leaves the question waiting: nothing answers it but a click.
    w.share_close();
    assert!(shares(w.take_effects()).is_empty(), "closing answers nothing");
    w.run(Command::Share, &[]).unwrap();
    let again = w.win().share.as_ref().unwrap().question.as_ref().map(|x| (x.ask, x.join));
    assert_eq!(again, Some((q.ask, q.join)), "asked again as it opens");
    // Escape refuses, the question gone.
    w.take_effects();
    w.share_escape();
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Confirm { ask, join, yes: false }]);
    assert!(w.win().share.is_some(), "Escape refused; it didn't close");
    // "Let in" lets them in, and the list gains them once they have.
    w.win_mut().share.as_mut().unwrap().question = Some(q);
    w.share_answer(true);
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Confirm { ask, join, yes: true }]);
    let joined = yori_client::InviteEvent::Joined { join };
    w.on_share(super::super::share::ShareNotice::Invitation { ask, event: joined });
    assert_eq!(w.win().share.as_ref().unwrap().said.clone().in_english().as_deref(), Some("kai joined far"));
}

/// The dialog of `far` with a code made, invitation `ask`; then kai
/// asks to join with it (join 5).
fn asked_about(w: &mut T) -> (u64, yori_client::JoinId) {
    use super::super::share::ShareEffect;
    w.run(Command::Share, &[]).unwrap();
    w.share_make().unwrap();
    let ask = match shares(w.take_effects()).as_slice() {
        [.., ShareEffect::Invite { ask, .. }] => *ask,
        other => panic!("{other:?}"),
    };
    w.on_share(made(ask, Role::Viewer));
    let join = yori_client::JoinId::for_tests(5);
    let event = yori_client::InviteEvent::JoinRequest {
        join,
        name: "kai".into(),
        fingerprint: fp(7),
        code: "482913".into(),
        key: None,
    };
    w.on_share(super::super::share::ShareNotice::Invitation { ask, event });
    w.take_effects();
    (ask, join)
}

#[test]
fn a_join_that_ended_is_asked_about_no_more_shown_or_waiting() {
    // Review of PR #106: the joiner gave up, or timed out.
    use super::super::share::ShareNotice;
    let (mut w, _) = sharing_far();
    let (ask, join) = asked_about(&mut w);
    assert!(w.win().share.as_ref().unwrap().question.is_some());
    let gone = yori_client::InviteEvent::NotLetIn { join, why: "they gave up".into() };
    w.on_share(ShareNotice::Invitation { ask, event: gone });
    let d = w.win().share.as_ref().unwrap();
    assert!(d.question.is_none(), "no question about a join that ended");
    assert!(d.said.clone().in_english().is_some_and(|t| t.starts_with("kai wasn't let in")), "{:?}", d.said);
    // Closed with the question up, then the join ends: nothing is asked on reopening.
    let event = yori_client::InviteEvent::JoinRequest {
        join: yori_client::JoinId::for_tests(6),
        name: "kai".into(),
        fingerprint: fp(7),
        code: "111222".into(),
        key: None,
    };
    w.on_share(ShareNotice::Invitation { ask, event });
    w.share_close();
    assert_eq!(w.pending_questions.len(), 1);
    let gone = yori_client::InviteEvent::NotLetIn { join: yori_client::JoinId::for_tests(6), why: "timed out".into() };
    w.on_share(ShareNotice::Invitation { ask, event: gone });
    assert!(w.pending_questions.is_empty());
    w.run(Command::Share, &[]).unwrap();
    assert!(w.win().share.as_ref().unwrap().question.is_none());
}

#[test]
fn revoking_or_taking_the_code_away_drops_its_question() {
    // Review of PR #106: nothing waits on the invite any more, so no Ended comes.
    use super::super::share::Works;
    let (mut w, _) = sharing_far();
    let (_, _) = asked_about(&mut w);
    let invite = w.share_code().unwrap().invite.id;
    w.share_revoke(invite);
    assert!(w.win().share.as_ref().unwrap().question.is_none() && w.pending_questions.is_empty());
    let (mut w, _) = sharing_far();
    asked_about(&mut w);
    w.share_close();
    w.run(Command::Share, &[]).unwrap();
    w.win_mut().share.as_mut().unwrap().question = None;
    w.share_choose_works(Works::OneHour);
    assert!(w.pending_questions.is_empty() && w.win().share.as_ref().unwrap().question.is_none());
}

#[test]
fn a_join_waits_rather_than_take_over_what_is_open_and_its_buttons_wait_a_moment() {
    // Review of PR #106: another session's dialog stays as it is, with
    // its Remove question; the footer says who wants in, and the join is
    // asked once that dialog closes.
    use super::super::share::{ANSWER_AFTER, ShareNotice};
    let (mut w, build) = sharing_far();
    w.on_machine_sessions(
        &build,
        vec![terminal("far", TerminalState::Running), terminal("near", TerminalState::Running)],
    );
    w.open_share(&build, &SessionId::new("far")).unwrap();
    w.share_make().unwrap();
    let ask = match shares(w.take_effects()).as_slice() {
        [.., super::super::share::ShareEffect::Invite { ask, .. }] => *ask,
        other => panic!("{other:?}"),
    };
    w.on_share(made(ask, Role::Viewer));
    w.share_close();
    w.open_share(&build, &SessionId::new("near")).unwrap();
    let join = yori_client::JoinId::for_tests(5);
    let event = yori_client::InviteEvent::JoinRequest {
        join,
        name: "kai".into(),
        fingerprint: fp(7),
        code: "482913".into(),
        key: None,
    };
    w.on_share(ShareNotice::Invitation { ask, event });
    let d = w.win().share.as_ref().unwrap();
    assert_eq!((d.session_name.as_str(), d.question.is_none()), ("near", true), "the open dialog stays");
    assert_eq!(w.footer_says().as_deref(), Some("kai wants to join far"));
    assert_eq!(w.pending_questions.len(), 1);
    // Closed: asked in its own dialog, its buttons a moment later.
    w.win_mut().share = None;
    let now = std::time::Instant::now();
    let due = w.share_turn(now);
    let d = w.win().share.as_ref().unwrap();
    assert_eq!(d.session_name, "far");
    let q = d.question.as_ref().expect("asked");
    assert!(!q.answerable(now) && q.answerable(now + ANSWER_AFTER + std::time::Duration::from_millis(5)));
    assert!(due.is_some(), "a frame once its buttons take clicks");
    // Jump anywhere open: a join waits for it to close.
    w.win_mut().share = None;
    w.pending_questions.clear();
    w.run(Command::Jump, &[]).unwrap();
    let event = yori_client::InviteEvent::JoinRequest {
        join: yori_client::JoinId::for_tests(8),
        name: "mia".into(),
        fingerprint: fp(8),
        code: "333444".into(),
        key: None,
    };
    w.on_share(ShareNotice::Invitation { ask, event });
    assert!(w.win().jump.is_some() && w.win().share.is_none() && w.pending_questions.len() == 1);
}

#[test]
fn a_share_dialog_opened_before_its_machine_is_reached_hears_and_reads_once_it_is() {
    use super::super::share::{Access, ShareEffect, ShareNotice};
    let (mut w, build) = sharing_far();
    w.on_machine_reach(&build, Reach::NotAnswering);
    w.run(Command::Share, &[]).unwrap();
    w.share_turn(std::time::Instant::now());
    // Nothing to hear it through yet, and nothing read.
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Hear { machine: build.clone() }]);
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_connected(&build);
    assert_eq!(
        shares(w.take_effects()),
        vec![ShareEffect::Hear { machine: build.clone() }, ShareEffect::Read { machine: build.clone(), read: 1 }]
    );
    let access = Access { trusted: yori_client::Trusted { devices: vec![], members: vec![] }, invites: vec![] };
    w.on_share(ShareNotice::Read { machine: build.clone(), read: 1, result: Ok(access.clone()) });
    assert_eq!(w.access_of(&build), Some(&access));
    // Another machine reached changes nothing of it.
    let local = w.machines.local_id().clone();
    w.on_machine_connected(&local);
    assert!(shares(w.take_effects()).is_empty());
}

#[test]
fn one_read_of_who_has_access_at_a_time_and_the_next_after_it() {
    // Review of PR #106: an older answer never lands after a newer one.
    use super::super::share::{Access, ShareEffect, ShareNotice};
    let (mut w, build) = sharing_far();
    w.run(Command::Share, &[]).unwrap();
    w.share_turn(std::time::Instant::now());
    assert_eq!(
        shares(w.take_effects()),
        vec![ShareEffect::Hear { machine: build.clone() }, ShareEffect::Read { machine: build.clone(), read: 1 }]
    );
    w.on_share(ShareNotice::AccessChanged { machine: build.clone() });
    assert!(shares(w.take_effects()).is_empty(), "one in flight: the next waits");
    let access = Access { trusted: yori_client::Trusted { devices: vec![], members: vec![] }, invites: vec![] };
    w.on_share(ShareNotice::Read { machine: build.clone(), read: 1, result: Ok(access) });
    let later = std::time::Instant::now() + super::super::share::READ_EVERY;
    w.share_turn(later);
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Read { machine: build, read: 2 }]);
}

#[test]
fn its_machine_saying_who_has_access_changed_alone_reads_it_again() {
    use super::super::share::{Access, ShareEffect, ShareNotice};
    let (mut w, build) = sharing_far();
    w.run(Command::Share, &[]).unwrap();
    w.share_turn(std::time::Instant::now());
    w.take_effects();
    let access = || Access { trusted: yori_client::Trusted { devices: vec![], members: vec![] }, invites: vec![] };
    w.on_share(ShareNotice::Read { machine: build.clone(), read: 1, result: Ok(access()) });
    // The window's focus reads nothing.
    w.on_focus();
    let later = std::time::Instant::now() + super::super::share::READ_EVERY;
    w.share_turn(later);
    assert!(shares(w.take_effects()).is_empty(), "focus reads nothing");
    // Its machine says who has access changed: read again.
    w.on_share(ShareNotice::AccessChanged { machine: build.clone() });
    w.share_turn(later + super::super::share::READ_EVERY);
    assert_eq!(shares(w.take_effects()), vec![ShareEffect::Read { machine: build.clone(), read: 2 }]);
    // Another machine's news reads nothing here.
    w.on_share(ShareNotice::Read { machine: build.clone(), read: 2, result: Ok(access()) });
    w.on_share(ShareNotice::AccessChanged { machine: MachineId::of(&fp(9)) });
    w.share_turn(later + 4 * super::super::share::READ_EVERY);
    assert!(shares(w.take_effects()).is_empty());
}

#[test]
fn only_an_owner_of_its_machine_shares_a_session_and_the_footer_says_so() {
    // Kai-box shares `pair` with this home.
    let (mut w, _, kai) = with_machines();
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&kai, vec![terminal("pair", TerminalState::Running)]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    w.take_effects();
    assert_eq!(
        w.run(Command::Share, &[]).in_english(),
        Err("only an owner of kai-box shares its sessions".to_string())
    );
    assert!(w.win().share.is_none() && w.take_effects().is_empty(), "nothing is asked of kai-box");
    let pane = w.layout.stored_focus().unwrap();
    assert!(!super::super::panebar::bar(&w, &w.seen_pane(pane).unwrap()).invite, "no invite button there");
}

#[test]
fn a_pane_attaching_on_an_owned_machine_learns_its_home_once_and_a_shared_one_asks_nothing() {
    let (mut w, build, kai) = with_machines();
    let rtt = Reach::online(std::time::Duration::from_millis(3));
    let listings = |effects: &[Effect]| -> Vec<(MachineId, String)> {
        effects
            .iter()
            .filter_map(|e| match e {
                Effect::ListFolder { machine, path, .. } => Some((machine.clone(), path.clone())),
                _ => None,
            })
            .collect()
    };
    // A session shared with this home (a Viewer on kai-box): nothing.
    w.on_machine_reach(&kai, rtt.clone());
    w.on_machine_sessions(&kai, vec![terminal("pair", TerminalState::Running)]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    let shared = w.layout.stored_focus().unwrap();
    w.take_effects();
    w.on_pane_event(shared, Event::Redraw(Bytes::new()));
    assert!(listings(&w.take_effects()).is_empty());
    // A machine this home owns: its `~`, once.
    w.on_machine_reach(&build, rtt.clone());
    let mut far = terminal("far", TerminalState::Running);
    far.terminals[0].folder = Some("/home/yoritest/yori-demo/repo".into());
    w.on_machine_sessions(&build, vec![far]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.take_effects();
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert_eq!(listings(&w.take_effects()), [(build.clone(), String::new())]);
    let bar = |w: &T| super::super::panebar::bar(w, &w.seen_pane(pane).unwrap()).folder;
    assert_eq!(bar(&w).as_deref(), Some("/home/yoritest/yori-demo/repo"), "not known yet");
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert!(listings(&w.take_effects()).is_empty(), "asked once a connection");
    let home = yori_client::files::Listing { folder: "/home/yoritest".into(), entries: Vec::new(), cut: false };
    w.on_listed(&build, "", crate::model::files::Asker::Sidebar, Ok(home));
    assert_eq!(bar(&w).as_deref(), Some("~/yori-demo/repo"));
    // Only to learn the home: the sidebar's folders aren't shown or opened.
    assert!(!w.folders_shown(&build));
    assert!(!w.files.trees[&build].open);
    // Known: a reconnect asks nothing more.
    w.on_machine_reach(&build, Reach::NotAnswering);
    w.on_machine_reach(&build, rtt);
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert!(listings(&w.take_effects()).is_empty());
}

#[test]
fn a_home_still_unknown_is_asked_again_only_after_a_reconnect() {
    let (mut w, build, _) = with_machines();
    let rtt = Reach::online(std::time::Duration::from_millis(3));
    w.on_machine_reach(&build, rtt.clone());
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.take_effects();
    let asked = |w: &mut T| w.take_effects().iter().filter(|e| matches!(e, Effect::ListFolder { .. })).count();
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert_eq!(asked(&mut w), 1);
    w.on_listed(
        &build,
        "",
        crate::model::files::Asker::Sidebar,
        Err(crate::model::files::Refusal::Other("permission denied".into())),
    );
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert_eq!(asked(&mut w), 0, "once a connection");
    w.on_machine_reach(&build, Reach::NotAnswering);
    w.on_machine_reach(&build, rtt);
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    assert_eq!(asked(&mut w), 1, "reached again, still unknown");
}

#[test]
fn a_refusal_the_window_says_again_still_goes_once_its_machine_answers() {
    // The window says each refusal
    // `run` gave it again (`say`); one that says build isn't answering
    // must still go once build is heard, not stay until another.
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    w.on_machine_reach(&build, Reach::NotAnswering);
    let why = w.run(Command::SplitRight, &[]).unwrap_err();
    assert_eq!(why.in_english(), "build isn't answering");
    w.say(why);
    assert_eq!(w.footer_says().as_deref(), Some("build isn't answering"));
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(42)));
    assert_eq!(w.footer(), None, "build answers: the refusal is no longer true");
    // Said by itself, not through a command, the same.
    w.on_machine_reach(&build, Reach::NotAnswering);
    w.say(Reach::NotAnswering.refusal("build").unwrap());
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(42)));
    assert_eq!(w.footer(), None);
    // Anything else said stays until the next command.
    w.say("couldn't save: disk full");
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert_eq!(w.footer_says().as_deref(), Some("couldn't save: disk full"));
}
#[test]
fn a_session_on_another_machine_opens_there_and_its_splits_start_there() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_connected(&build);
    w.on_machine_sessions(&build, vec![terminal("deploy", TerminalState::Running)]);
    w.take_effects();
    // Without its machine named: the one machine listing it.
    w.run(Command::OpenSession, &["deploy".into()]).unwrap();
    let effects = w.take_effects();
    assert!(effects.iter().any(|e| matches!(e, Effect::Attach { machine, .. } if *machine == build)), "{effects:?}");
    let pane = w.layout.stored_focus().unwrap();
    assert_eq!(w.panes[&pane].machine, build);
    w.on_pane_event(pane, Event::Redraw(Bytes::new()));
    w.take_effects();
    w.run(Command::SplitRight, &[]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::Start { machine, what, .. }) = effects.iter().find(|e| matches!(e, Effect::Start { .. })) else {
        panic!("{effects:?}")
    };
    assert_eq!((machine, what.session.as_ref().map(|s| s.as_str())), (&build, Some("deploy")));
    // Its tab isn't kept in this device's window-state.json (it comes back
    // from build's structure).
    assert!(w.saved().tabs.iter().all(|t| !matches!(&t.root, SavedNode::Split { .. })), "{:?}", w.saved().tabs);
    // Named, on build; and an id no machine lists is refused.
    w.run(Command::OpenSession, &["deploy".into(), "build".into()]).unwrap();
    assert!(w.run(Command::OpenSession, &["nope".into()]).is_err());
    assert!(w.run(Command::OpenSession, &["deploy".into(), "nowhere".into()]).is_err());
}

#[test]
fn a_machine_not_answering_says_so_in_its_panes_and_past_the_bound_keys_are_said_not_sent() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.on_pane_event(pane, Event::Redraw(Bytes::from_static(b"$ ")));
    assert_eq!(w.panes[&pane].note(), None);
    assert!(w.on_machine_reach(&build, Reach::NotAnswering));
    assert!(!w.on_machine_reach(&build, Reach::NotAnswering), "nothing new to draw");
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("build isn't answering"));
    assert!(w.machines.get(&build).unwrap().reach.dimmed());
    w.on_pane_event(pane, Event::Error(yori_client::Error::KeysNotSent.to_string()));
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("not connected: keys not sent"));
    w.on_machine_reach(&build, Reach::Offline { why: "gone".into(), silent: false, last_seen: None });
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("not connected: keys not sent"));
    // Heard again: the note goes, and keys go again.
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(3)));
    assert_eq!(w.panes[&pane].note(), None);
    assert_eq!(w.panes[&pane].error, None);
}

/// A pane driving a shell on build, `rtt_ms` away, showing `$ `.
pub(crate) fn far_shell(rtt_ms: u64) -> (T, MachineId, PaneId) {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(rtt_ms)));
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let pane = w.layout.stored_focus().unwrap();
    w.on_pane_event(pane, Event::Redraw(Bytes::from_static(b"$ ")));
    w.panes.get_mut(&pane).unwrap().presence.driver = Some(crate::model::pane::driver_for_tests("me", true, None));
    w.take_effects();
    (w, build, pane)
}

/// Type `text` into `pane`, each key echoed before the next.
fn types_echoed(w: &mut T, pane: PaneId, text: &str) {
    for c in text.chars() {
        let key = c.to_string().into_bytes();
        w.type_bytes(key.clone());
        w.on_pane_event(pane, Event::Output(Bytes::from(key)));
    }
}

fn type_text(w: &mut T, text: &str) {
    for c in text.chars() {
        w.type_bytes(c.to_string().into_bytes());
    }
}

#[test]
fn a_far_machine_predicts_before_its_client_has_kept_a_round_trip() {
    // Connected, told online 300 ms away, its client's latest not kept
    // yet: the round trip drawn, and the one prediction goes by, is the
    // one it was told with, never 0 (S-051's flake: nothing predicted).
    let (mut w, build, pane) = far_shell(300);
    w.machines.get_mut(&build).unwrap().live_rtt = Some(std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)));
    let now = std::time::SystemTime::now();
    assert_eq!(w.machines.get(&build).unwrap().words(now).in_english(), "direct · 192.0.2.7 · 300 ms");
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, " hi");
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some(" hi"));
}

#[test]
fn typing_on_a_far_machine_is_drawn_before_its_echo_and_only_the_keys_are_sent() {
    let (mut w, _, pane) = far_shell(150);
    types_echoed(&mut w, pane, "echo");
    w.take_effects();
    type_text(&mut w, " hi");
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some(" hi"));
    // Nothing but the keys goes anywhere: the same inputs as without it.
    let effects = w.take_effects();
    assert_eq!(
        effects,
        vec![
            Effect::Input { pane, bytes: b" "[..].into() },
            Effect::Input { pane, bytes: b"h"[..].into() },
            Effect::Input { pane, bytes: b"i"[..].into() },
        ]
    );
    // The pane's screen (the daemon's copy, as fed) never has the guess.
    assert_eq!(w.panes[&pane].screen.rows()[0], "$ echo");
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b" hi")));
    assert_eq!(w.panes[&pane].predict.text(), None, "the echo confirms it");
    assert_eq!(w.panes[&pane].predict.rollbacks, 0);
}

#[test]
fn the_local_echo_setting_says_where_typing_is_predicted() {
    // `remote` (the default): not on a machine under 30 ms away.
    let (mut w, _, pane) = far_shell(5);
    assert_eq!(w.local_echo, LocalEcho::Remote);
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    assert_eq!(w.panes[&pane].predict.text(), None);
    // `always`: there too.
    let (mut w, _, pane) = far_shell(5);
    w.local_echo = LocalEcho::Always;
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some("x"));
    // `off`: nowhere.
    let (mut w, _, pane) = far_shell(150);
    w.local_echo = LocalEcho::Off;
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    assert_eq!(w.panes[&pane].predict.text(), None);
    // `remote` never on this machine's own terminals, however slow.
    let mut w = connected(None, vec![]);
    let a = driving(&mut w);
    w.on_pane_event(a, Event::Redraw(Bytes::from_static(b"$ ")));
    types_echoed(&mut w, a, "echo");
    type_text(&mut w, "x");
    assert_eq!(w.panes[&a].predict.text(), None);
}

#[test]
fn nothing_is_predicted_on_no_echo_or_hidden_cursor_and_alt_screen_transitions_reset_guesses() {
    let (mut w, _, pane) = far_shell(150);
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b[?25l")));
    types_echoed(&mut w, pane, "abcd");
    type_text(&mut w, "x");
    assert_eq!(w.panes[&pane].predict.text(), None, "hidden cursor");
    // Entering the alternate screen with guesses drawn takes them away.
    let (mut w, _, pane) = far_shell(150);
    types_echoed(&mut w, pane, "vim ");
    type_text(&mut w, "x");
    assert!(w.panes[&pane].predict.shows());
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"\x1b[?1049h")));
    assert_eq!(w.panes[&pane].predict.text(), None);
}

#[test]
fn guesses_go_when_the_machine_stops_answering_or_the_pane_stops_driving() {
    let (mut w, build, pane) = far_shell(150);
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    assert!(w.panes[&pane].predict.shows());
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert_eq!(w.panes[&pane].predict.text(), None);
    type_text(&mut w, "y");
    assert_eq!(w.panes[&pane].predict.text(), None, "keys typed meanwhile aren't guessed");

    let (mut w, _, pane) = far_shell(150);
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    w.on_pane_event(pane, Event::Driver(None));
    assert_eq!(w.panes[&pane].predict.text(), None, "no longer driving");

    // A paste guesses nothing; what was guessed before it stays until
    // the echo, and nothing typed during it is guessed.
    let (mut w, _, pane) = far_shell(150);
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    assert!(w.paste_to(pane, b"pasted".to_vec()));
    assert_eq!(w.panes[&pane].predict.text().as_deref(), Some("x"));
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"xpasted")));
    assert_eq!(w.panes[&pane].predict.text(), None);
    assert_eq!(w.panes[&pane].predict.rollbacks, 0);
}

#[test]
fn a_guess_whose_echo_never_comes_is_given_up_on_and_nothing_is_due_while_idle() {
    let (mut w, _, pane) = far_shell(150);
    let now = std::time::Instant::now();
    assert_eq!(w.next_guess_due(now), None, "idle: no frame is due");
    types_echoed(&mut w, pane, "echo");
    type_text(&mut w, "x");
    // First its mark, then its give-up.
    let mark = w.next_guess_due(now).expect("the mark");
    assert!(!w.expire_guesses(mark), "marked, not given up on");
    let due = w.next_guess_due(mark).expect("the give-up");
    assert!(due > mark + predict::MARK_AFTER);
    assert!(w.expire_guesses(due));
    assert_eq!(w.panes[&pane].predict.text(), None);
    assert_eq!(w.next_guess_due(due), None);
}

#[test]
fn panes_on_a_machine_that_no_longer_trusts_this_one_are_detached_saying_so_not_left_reconnecting() {
    // It is never dialed again,
    // so nothing would come back to a pane left reconnecting.
    let (mut w, build, pane) = far_shell(5);
    w.on_pane_event(pane, Event::Reconnecting);
    assert_eq!(w.panes[&pane].status, Status::Reconnecting);
    let why = "this machine no longer trusts your key 4f2c…a91e";
    w.on_machine_reach(&build, Reach::NotTrusted { why: why.into() });
    assert_eq!(w.panes[&pane].status.as_str(), "detached");
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("detached: build doesn't trust this machine"));
    assert!(!w.panes[&pane].status.takes_keys());

    // A shared session's pane: this home's access there was removed.
    let kai = MachineId::of(&fp(4));
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(5)));
    w.on_machine_sessions(&kai, vec![terminal("pair", TerminalState::Running)]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    let shared = w.layout.stored_focus().unwrap();
    assert_ne!(shared, pane);
    w.on_pane_event(shared, Event::Redraw(Bytes::from_static(b"$ ")));
    w.on_machine_reach(&kai, Reach::NotTrusted { why: why.into() });
    let removed = w.panes[&shared].status.clone();
    assert_eq!(w.panes[&shared].note().in_english().as_deref(), Some("detached: your access to kai-box was removed"));
    // Its attachment, ending, says the same; a pane that had ended
    // already keeps what it said.
    w.on_pane_event(shared, Event::Detached(Some("your access to kai-box was removed".into())));
    assert_eq!(w.panes[&shared].status, removed);
    w.on_machine_reach(&kai, Reach::Offline { why: "gone".into(), silent: false, last_seen: None });
    w.on_machine_reach(&kai, Reach::NotTrusted { why: why.into() });
    assert_eq!(w.panes[&shared].status, removed);
}

/// kai-box, of two homes, lets this home in as a Viewer of `pair`;
/// listed with `pair` as `s` says, shared, its window showing it.
fn shared_pair(s: Session) -> (T, MachineId) {
    let (mut w, _, kai) = with_machines();
    w.on_machine_reach(&kai, Reach::online(std::time::Duration::from_millis(5)));
    w.on_machine_connected(&kai);
    w.on_machine_sessions(&kai, vec![Session { shared: true, role: Role::Viewer, ..s }]);
    w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap();
    w.take_effects();
    (w, kai)
}

/// The panes of `pair`'s tabs, by their terminals, tab by tab.
fn pair_panes(w: &T) -> Vec<Vec<(PaneId, String)>> {
    w.layout
        .tabs()
        .iter()
        .filter(|t| w.place_of_tab(t.id).is_some_and(|p| p.session.as_str() == "pair"))
        .map(|t| {
            let name = |p: &PaneId| w.panes[p].terminal.as_ref().map(|t| t.as_str().to_string()).unwrap_or_default();
            t.root.panes().iter().map(|p| (*p, name(p))).collect()
        })
        .collect()
}

/// kai-box removes this home from `pair`: it says `pair` is solo (its
/// structure dropped), then that it no longer trusts this machine.
fn removed_from_pair(w: &mut T, kai: &MachineId, s: Session) {
    let mut solo = Session { shared: false, role: Role::Viewer, ..s };
    solo.structure.tabs.clear();
    w.on_machine_sessions(kai, vec![solo]);
    w.on_machine_reach(kai, Reach::NotTrusted { why: "this machine no longer trusts your key".into() });
}

#[test]
fn a_removed_members_tabs_are_this_devices_alone_closed_at_once_sending_nothing_and_kept_no_more() {
    // As a forgotten machine's are.
    let pair = structured("pair", &["pair-1", "pair-2"], &[&["pair-1"], &["pair-2"]]);
    let (mut w, kai) = shared_pair(pair.clone());
    assert_eq!(pair_panes(&w).len(), 2);
    removed_from_pair(&mut w, &kai, pair);
    let panes = pair_panes(&w);
    assert_eq!(panes.iter().map(|t| t.len()).collect::<Vec<_>>(), [1, 1], "nothing moved: {panes:?}");
    for (pane, _) in panes.iter().flatten() {
        assert_eq!(w.panes[pane].note().in_english().as_deref(), Some("detached: your access to kai-box was removed"));
    }
    // Closing one goes at once, and nothing is sent.
    w.close_pane(panes[1][0].0).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Arrange { .. })), "{effects:?}");
    assert_eq!(pair_panes(&w), [panes[0].clone()]);
    assert!(w.saved().layouts.iter().any(|l| l.session == "pair"), "kept while a tab shows it");
    // The last one too: its copy goes from `window-state.json`.
    w.close_pane(panes[0][0].0).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Arrange { .. })), "{effects:?}");
    assert!(pair_panes(&w).is_empty());
    assert!(!w.saved().layouts.iter().any(|l| l.session == "pair"), "{:?}", w.saved().layouts);
}

#[test]
fn a_removed_viewer_who_saw_a_session_side_by_side_keeps_it_so_and_closes_it_at_once() {
    // No owner's device had given `pair` its tabs: side by side, read-only.
    let pair = structured("pair", &["pair-1", "pair-2"], &[]);
    let (mut w, kai) = shared_pair(pair.clone());
    let before = pair_panes(&w);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(), ["pair-1", "pair-2"]);
    removed_from_pair(&mut w, &kai, pair);
    assert_eq!(pair_panes(&w), before, "nothing moved");
    w.close_pane(before[0][1].0).unwrap();
    let effects = w.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::Arrange { .. })), "{effects:?}");
    assert_eq!(pair_panes(&w), [vec![before[0][0].clone()]]);
    w.close_pane(before[0][0].0).unwrap();
    assert!(pair_panes(&w).is_empty());
    assert!(!w.saved().layouts.iter().any(|l| l.session == "pair"), "{:?}", w.saved().layouts);
}

#[test]
fn a_machine_forgotten_elsewhere_keeps_its_tabs_detached_saying_so_until_closed_here() {
    // `yori machines rm build` at the command line.
    let (mut w, build, pane) = far_shell(5);
    w.on_pane_event(pane, Event::Output(Bytes::from_static(b"from-alice")));
    w.on_machine_pins(&build, None);
    w.run(Command::OpenFile, &["build".into(), "notes.txt".into()]).unwrap();
    let viewer = w.layout.stored_focus().unwrap();
    w.on_read(viewer, Ok(read_of("notes.txt", "first line\n", 1)));
    w.run(Command::StarMachine, &["build".into()]).unwrap();
    // Asked whether to end its terminal, unanswered as it goes.
    w.focus(pane);
    w.run(Command::EndTerminal, &[]).unwrap();
    assert!(w.win().prompt.is_some());
    w.take_effects();
    assert_eq!(w.groups().iter().filter(|g| label(g) == "far · build").count(), 1);

    w.on_machines(vec![dialed("kai-box", 4, kai_gives())]);
    assert!(w.win().prompt.is_none(), "a question about it has nothing left to do");
    let effects = w.take_effects();
    // Its attachment goes, and its client with it (not kept any more).
    assert!(effects.contains(&Effect::Detach { pane }), "{effects:?}");
    assert!(effects.iter().any(|e| matches!(e, Effect::Keep { machines } if !machines.contains(&build))));
    assert!(!effects.iter().any(|e| matches!(e, Effect::Leave { .. } | Effect::Arrange { .. })), "{effects:?}");
    // Its row goes and the star comes back here.
    assert!(w.machines.get(&build).is_none());
    assert_eq!(w.machines.starred().id, *w.machines.local_id());
    // Its pane stays, detached, saying why, with its screen, taking no keys.
    let p = &w.panes[&pane];
    assert_eq!(p.note().in_english().as_deref(), Some("detached: build was removed"));
    assert!(!p.status.takes_keys() && !p.is_driving());
    assert!(p.screen.rows().iter().any(|r| r.contains("from-alice")));
    // Its tab stays in its group, and so does its viewer.
    assert_eq!(w.groups().iter().filter(|g| label(g) == "far · build").count(), 1);
    assert!(w.viewers.contains_key(&viewer));
    // Its launch-cache file goes; it isn't in the next launch's viewers.
    assert_eq!(w.take_cache_forgets(), vec![build.clone()]);
    assert!(w.saved().files.viewers.is_empty());
    // Nothing more is read, opened or done there; a late listing makes
    // no tree of it again.
    assert_eq!(w.open_session("far", Some(&build)).in_english(), Err("build was removed".into()));
    w.on_listed(
        &build,
        "",
        crate::model::files::Asker::Sidebar,
        Err(crate::model::files::Refusal::Other("gone".into())),
    );
    assert!(!w.files.trees.contains_key(&build));
    w.focus(viewer);
    assert_eq!(w.run(Command::ViewerReload, &[]).in_english(), Err("build was removed".into()));
    assert!(w.run(Command::OpenFile, &["build".into(), "notes.txt".into()]).is_err());
    w.on_pane_event(pane, Event::Reconnecting);
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("detached: build was removed"));
    w.focus(pane);
    w.type_bytes(b"never".to_vec());
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Input { .. })));

    // Closing its pane changes nothing there: it goes from here only.
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(!w.panes.contains_key(&pane));
    let effects = w.take_effects();
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::Arrange { .. } | Effect::EndChecked { .. } | Effect::Remove { .. })),
        "{effects:?}"
    );
    assert!(!w.groups().iter().any(|g| label(g) == "far · build"));
    // Its viewer still says which machine it was; once it closes,
    // nothing of build is kept.
    assert!(w.groups().iter().any(|g| label(g) == "files · build"));
    w.focus(viewer);
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.removed(&build).is_none());
}

#[test]
fn a_machine_recorded_again_has_its_tabs_back_from_its_structure_in_place_of_those_kept() {
    let (mut w, build, pane) = far_shell(5);
    w.on_machines(vec![dialed("kai-box", 4, kai_gives())]);
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("detached: build was removed"));
    w.take_effects();
    // Paired again: its tabs come from its structure, attached again.
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(5)));
    w.on_machine_sessions(&build, vec![terminal("far", TerminalState::Running)]);
    w.run(Command::OpenSession, &["far".into(), "build".into()]).unwrap();
    let now = w.layout.stored_focus().unwrap();
    assert_ne!(w.panes[&now].status.as_str(), "detached");
    assert!(w.take_effects().iter().any(|e| matches!(e, Effect::Attach { machine, .. } if *machine == build)));
    assert_eq!(w.groups().iter().filter(|g| label(g) == "far · build").count(), 1);
    assert!(w.removed(&build).is_none());
}

#[test]
fn a_machine_renamed_elsewhere_shows_its_new_name_at_once() {
    // Its row, its groups' labels and its panes' notes.
    let (mut w, build, pane) = far_shell(5);
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("build isn't answering"));
    w.on_machines(vec![dialed("ci", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert_eq!(w.machines.get(&build).unwrap().name, "ci");
    assert!(w.groups().iter().any(|g| label(g) == "far · ci"));
    assert_eq!(w.panes[&pane].note().in_english().as_deref(), Some("ci isn't answering"));
    assert_eq!(w.panes[&pane].status.as_str(), "running");
}

#[test]
fn removing_a_machine_from_the_sidebar_closes_its_panes_and_forgets_the_rest_once_it_is_gone() {
    // "Remove…" says its panes close, and they do; the
    // daemon's news that it is gone clears the rest.
    let (mut w, build, pane) = far_shell(5);
    w.on_machine_reach(&build, Reach::NotTrusted { why: "no".into() });
    w.run(Command::RemoveMachine, &["build".into()]).unwrap();
    w.answer(true);
    assert!(!w.panes.contains_key(&pane));
    w.take_effects();
    w.on_machines(vec![dialed("kai-box", 4, kai_gives())]);
    assert!(w.machines.get(&build).is_none());
    assert!(w.removed(&build).is_none(), "nothing of it is kept");
    assert_eq!(w.take_cache_forgets(), vec![build]);
}

#[test]
fn removing_a_machine_and_leaving_a_shared_session_ask_first() {
    let (mut w, build, kai) = with_machines();
    w.on_machine_reach(&build, Reach::NotTrusted { why: "no".into() });
    w.take_effects();
    w.run(Command::RemoveMachine, &["build".into()]).unwrap();
    let text = w.win().prompt.as_ref().unwrap().text.in_english();
    assert!(text.starts_with("Remove build? This home stops reaching it."), "{text}");
    assert!(text.contains("This home's chats of its sessions are deleted at once."), "{text}");
    w.answer(true);
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Forget { machine: build, leave: vec![], forget: true }), "{effects:?}");
    // Leaving kai-box's only shared session forgets kai-box too, saying so.
    w.run(Command::LeaveShared, &["kai-box".into(), "pair".into()]).unwrap();
    let text = w.win().prompt.as_ref().unwrap().text.in_english();
    assert!(text.contains("Leave pairing on kai-box?") && text.contains("This home stops reaching kai-box."), "{text}");
    assert!(text.contains("This home's chats of its sessions are deleted at once."), "{text}");
    w.answer(false);
    assert!(w.take_effects().is_empty(), "no is no");
    w.run(Command::LeaveShared, &["kai-box".into(), "pair".into()]).unwrap();
    w.answer(true);
    let pair = SessionId::new("pair");
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Forget { machine: kai, leave: vec![pair], forget: true }), "{effects:?}");
}

#[test]
fn the_star_the_order_and_collapsed_machines_are_this_devices_and_come_back() {
    let (mut w, build, kai) = with_machines();
    w.run(Command::StarMachine, &["build".into()]).unwrap();
    w.run(Command::CollapseMachine, &["build".into()]).unwrap();
    assert!(w.machines.is_collapsed(&build));
    let saved = w.saved();
    assert_eq!(saved.window.collapsed, vec![build.as_str().to_string()]);
    let mut again = Workspace::new(Keymap::defaults(Platform::Mac), Some(saved), "laptop".into(), None);
    again.on_this_machine(MachineId::of(&fp(1)), "laptop".into());
    again.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    assert_eq!(again.machines.starred().id, build);
    assert!(again.machines.is_collapsed(&build));
    assert!(!again.machines.is_collapsed(&kai));
    assert!(w.run(Command::StarMachine, &["nowhere".into()]).is_err());
}

#[test]
fn a_saved_star_waits_for_the_machines_to_be_listed_and_a_machine_not_reached_says_why() {
    let mut saved = connected(None, vec![]).saved();
    saved.window.star = Some(MachineId::of(&fp(3)).as_str().to_string());
    let mut w = Workspace::new(Keymap::defaults(Platform::Mac), Some(saved), "laptop".into(), None);
    w.set_geometry(geometry());
    w.on_connected();
    w.on_this_machine(MachineId::of(&fp(1)), "laptop".into());
    let refused = w.run(Command::NewSession, &[]).unwrap_err().in_english();
    assert!(refused.contains("aren't listed yet"), "{refused}");
    // A shared row clicked before its machine has listed: why, not "no session".
    w.on_machines(vec![dialed("build", 3, yori_client::Gives::Owner), dialed("kai-box", 4, kai_gives())]);
    let why = w.run(Command::OpenSession, &["pair".into(), "kai-box".into()]).unwrap_err();
    assert_eq!(why.in_english(), "kai-box isn't connected yet");
}

#[test]
fn a_machine_no_longer_kept_stays_not_checked_and_one_that_refused_is_dialed_again_on_focus() {
    let (mut w, build, kai) = with_machines();
    w.take_effects();
    // Any machine is removed, asked first (before it, only
    // one that refused this home).
    w.run(Command::RemoveMachine, &["build".into()]).unwrap();
    assert!(
        w.win().prompt.as_ref().unwrap().text.in_english().starts_with("Remove build? This home stops reaching it.")
    );
    w.answer(false);
    w.on_machine_reach(&build, Reach::NotTrusted { why: "no".into() });
    w.on_focus();
    let effects = w.take_effects();
    assert!(effects.contains(&Effect::Redial { machines: vec![build.clone()] }), "{effects:?}");
    // A shared machine that refused: its rows go, and nothing is left
    // of it under "Shared with you".
    w.on_machine_reach(&kai, Reach::NotTrusted { why: "no".into() });
    let (rows, _) = super::super::sidebar::rows(&w);
    assert!(
        !rows.iter().any(|r| matches!(&r.row, super::super::sidebar::Row::Shared { machine, .. } if *machine == kai))
    );
    assert!(
        !rows
            .iter()
            .any(|r| matches!(&r.row, super::super::sidebar::Row::Section(super::super::sidebar::Section::Shared)))
    );
    // Not kept any more (collapsed past the limit, say): what its old
    // task says changes nothing.
    w.kept.retain(|m| *m != build);
    w.machines.get_mut(&build).unwrap().reach = Reach::NotChecked;
    assert!(!w.on_machine_reach(&build, Reach::Connecting));
    assert_eq!(w.machines.get(&build).unwrap().reach, Reach::NotChecked);
}

#[test]
fn a_message_said_directly_is_about_no_machine_and_the_round_trip_drawn_is_the_latest() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::NotAnswering);
    assert!(w.run(Command::StarMachine, &["build".into()]).is_ok());
    assert!(w.run(Command::NewSession, &[]).is_err());
    w.say("couldn't leave: x");
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(2)));
    assert_eq!(w.footer_says().as_deref(), Some("couldn't leave: x"), "said directly: stays");
    let rtt = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(2_000));
    w.machines.get_mut(&build).unwrap().live_rtt = Some(rtt.clone());
    rtt.store(3_400, std::sync::atomic::Ordering::Relaxed);
    let now = std::time::SystemTime::now();
    assert_eq!(
        w.machines.get(&build).unwrap().words(now).in_english(),
        "direct · 192.0.2.7 · 3 ms",
        "the latest, when drawn"
    );
}

// ---- files ----

fn read_of(name: &str, text: &str, stamp: u64) -> Read {
    let doc = super::super::viewer::prepare(
        std::path::Path::new(name),
        text.as_bytes(),
        text.len() as u64,
        false,
        &Default::default(),
    );
    Read { file: format!("/home/me/{name}").into(), stamp: yori_client::files::test_stamp(stamp), doc: Some(doc) }
}

fn read_asked(w: &mut T) -> Option<(PaneId, String, Option<yori_client::files::Stamp>)> {
    w.take_effects().into_iter().find_map(|e| match e {
        Effect::ReadFile { pane, path, known, .. } => Some((pane, path, known)),
        _ => None,
    })
}

#[test]
fn a_file_opens_in_a_viewer_tab_of_the_focused_sessions_group_and_is_read_again_when_shown_again() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    let tabs = w.layout.tabs().len();
    // Find's keys are the terminal's until a viewer has the focus.
    assert!(!w.finds_here());
    w.run(Command::OpenFile, &["box".into(), "~/src/main.rs".into()]).unwrap();
    assert!(w.finds_here());
    assert_eq!(w.layout.tabs().len(), tabs + 1);
    let (pane, path, known) = read_asked(&mut w).expect("read");
    assert_eq!((path.as_str(), known), ("src/main.rs", None));
    let groups = w.groups();
    assert_eq!(groups.len(), 1, "in its session's group: {groups:?}");
    assert_eq!(w.tab_title(w.layout.active().unwrap().id).in_english(), "main.rs");
    w.on_read(pane, Ok(read_of("main.rs", "fn main() {}\n", 1)));
    let (_, v) = w.shown_viewer().unwrap();
    assert!(v.doc().unwrap().highlighted());
    // Opening it again goes to its tab and reads it again, with its stamp.
    w.run(Command::SelectTab(1), &[]).unwrap();
    w.take_effects();
    w.run(Command::OpenFile, &["box".into(), "src/main.rs".into()]).unwrap();
    let (again, _, known) = read_asked(&mut w).expect("read again");
    assert_eq!((again, known), (pane, Some(yori_client::files::test_stamp(1))));
    assert_eq!(w.layout.tabs().len(), tabs + 1, "no second tab");
    // Unchanged: nothing is redrawn; a selection stays.
    w.viewers.get_mut(&pane).unwrap().select_all();
    w.on_read(pane, Ok(Read { doc: None, ..read_of("main.rs", "", 1) }));
    assert_eq!(w.selection_text().as_deref(), Some("fn main() {}"));
    // It can't be split, and ⌘W closes it.
    assert!(w.run(Command::SplitRight, &[]).unwrap_err().in_english().contains("can't be split"));
    w.run(Command::ClosePane, &[]).unwrap();
    assert!(w.viewers.is_empty());
    assert_eq!(w.layout.tabs().len(), tabs);
}

#[test]
fn a_viewer_with_no_session_of_its_machine_sits_under_files_and_the_33rd_closes_the_least_recently_shown() {
    let (mut w, build, kai) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(2)));
    w.on_machine_sessions(&build, Vec::new());
    w.run(Command::OpenFile, &["build".into(), "notes.txt".into()]).unwrap();
    let groups = w.groups();
    let last = groups.last().unwrap();
    assert_eq!((label(last).as_str(), last.files.as_ref()), ("files · build", Some(&build)));
    // Only an Owner of a machine reads its files; the daemon refuses anyway.
    let refused = w.run(Command::OpenFile, &["kai-box".into(), "notes.txt".into()]).unwrap_err().in_english();
    assert!(refused.contains("only an owner of kai-box"), "{refused}");
    let _ = kai;
    for i in 1..super::super::viewer::MAX_VIEWERS {
        w.run(Command::OpenFile, &["build".into(), format!("f{i}.txt")]).unwrap();
    }
    assert_eq!(w.viewers.len(), super::super::viewer::MAX_VIEWERS);
    w.run(Command::OpenFile, &["build".into(), "one-more.txt".into()]).unwrap();
    assert_eq!(w.viewers.len(), super::super::viewer::MAX_VIEWERS);
    assert!(!w.viewers.values().any(|v| v.path == "notes.txt"), "the least recently shown closed");
    // And they come back at launch, read once their machine lists its sessions.
    let saved = w.saved();
    assert_eq!(saved.files.viewers.len(), super::super::viewer::MAX_VIEWERS);
}

#[test]
fn a_pin_shows_at_once_counts_its_tabs_and_a_refused_edit_is_undone_saying_why() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    w.run(Command::Pin, &["box".into(), "api".into()]).unwrap();
    let effects = w.take_effects();
    let Some(Effect::EditPins { op, edit: yori_client::PinEdit::Pin { folder, .. }, .. }) =
        effects.iter().find(|e| matches!(e, Effect::EditPins { .. }))
    else {
        panic!("{effects:?}")
    };
    // Its daemon hasn't listed its home yet (this app's `HOME` may not
    // be the daemon's): sent as typed, drawn under `HOME`, and not
    // opened until the daemon has kept it.
    assert_eq!(folder, std::path::Path::new("api"));
    let shown = w.shown_pins(&local());
    assert_eq!(super::super::files::all_pins(&shown)[0].0.folder, std::path::Path::new("/home/me/api"));
    let refused = w.run(Command::OpenPin, &["box".into(), "api".into()]).unwrap_err().in_english();
    assert!(refused.contains("still being pinned"), "{refused}");
    assert!(w.run(Command::Pin, &["box".into(), "api".into()]).unwrap_err().in_english().contains("pinned already"));
    // Refused: undone, and why is said.
    w.on_pins_edited(*op, Err("/home/me/api isn't a folder".into()));
    assert!(w.shown_pins(&local()).is_empty());
    assert!(w.message_says().as_deref().is_some_and(|m| m.contains("isn't a folder")));
    // A pin's count: the tabs with a pane in its folder or under it.
    let pinned = yori_client::Pins {
        pinned: vec![yori_client::Pinned::Pin(yori_client::Pin {
            id: yori_client::PinId::fresh(),
            folder: "/home/me".into(),
        })],
        read_only: None,
        kept_unseen: 0,
    };
    w.on_machine_pins(&local(), Some(pinned));
    let pane = w.layout.stored_focus().unwrap();
    w.panes.get_mut(&pane).unwrap().folder = Some("/home/me/api".into());
    assert_eq!(w.tabs_in(&local(), std::path::Path::new("/home/me")), 1);
    assert_eq!(w.tabs_in(&local(), std::path::Path::new("/home/me/web")), 0);
}

#[test]
fn a_pin_under_a_symlinked_path_shows_pinned_and_counts_its_tabs() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    let listing = |folder: &str| yori_client::files::Listing { folder: folder.into(), entries: vec![], cut: false };
    // Home (`HOME`, /home/me) is a link to /data/me, and ~/proj to /mnt/proj.
    w.on_listed(&local(), "", crate::model::files::Asker::Sidebar, Ok(listing("/data/me")));
    w.on_listed(&local(), "proj", crate::model::files::Asker::Sidebar, Ok(listing("/mnt/proj")));
    let api = yori_client::PinId::fresh();
    let yori = yori_client::PinId::fresh();
    let pinned = yori_client::Pins {
        pinned: vec![
            yori_client::Pinned::Pin(yori_client::Pin { id: api, folder: "/data/me/api".into() }),
            yori_client::Pinned::Pin(yori_client::Pin { id: yori, folder: "/mnt/proj/yori".into() }),
        ],
        read_only: None,
        kept_unseen: 0,
    };
    w.on_machine_pins(&local(), Some(pinned));
    // The tree's rows, as reached: pinned.
    let row = w.full_path(&local(), "proj/yori");
    assert_eq!(w.pin_of_folder(&local(), &row).map(|p| p.id), Some(yori));
    assert!(
        w.run(Command::Pin, &["box".into(), "proj/yori".into()]).unwrap_err().in_english().contains("pinned already")
    );
    // Terminals whose shells reached them through the links: counted.
    let pane = w.layout.stored_focus().unwrap();
    w.panes.get_mut(&pane).unwrap().folder = Some("/home/me/api/src".into());
    assert_eq!(w.tabs_in(&local(), std::path::Path::new("/data/me/api")), 1);
    w.panes.get_mut(&pane).unwrap().folder = Some("/data/me/proj/yori".into());
    assert_eq!(w.tabs_in(&local(), std::path::Path::new("/mnt/proj/yori")), 1);
    assert_eq!(w.tabs_in(&local(), std::path::Path::new("/data/me/api")), 0);
    // Unpinned by its path as reached.
    w.take_effects();
    w.run(Command::Unpin, &["box".into(), "~/proj/yori".into()]).unwrap();
    assert!(w.take_effects().iter().any(|e| matches!(
        e,
        Effect::EditPins { edit: yori_client::PinEdit::Unpin(yori_client::PinItem::Pin(p)), .. } if *p == yori
    )));
}

#[test]
fn a_pin_whose_machines_home_isnt_known_yet_is_still_being_pinned_and_starts_nothing() {
    let (mut w, build, _) = with_machines();
    w.on_machine_reach(&build, Reach::online(std::time::Duration::from_millis(2)));
    w.on_machine_sessions(&build, Vec::new());
    w.take_effects();
    let sent = |w: &mut T| {
        w.take_effects().into_iter().find_map(|e| match e {
            Effect::EditPins { edit: yori_client::PinEdit::Pin { folder, .. }, .. } => Some(folder),
            _ => None,
        })
    };
    // Build's home isn't listed yet: the folder goes as typed, for its
    // daemon to resolve, and no quick action uses it until it has.
    w.run(Command::Pin, &["build".into(), "ci".into()]).unwrap();
    assert_eq!(sent(&mut w).as_deref(), Some(std::path::Path::new("ci")));
    for refused in [
        w.run(Command::OpenPin, &["build".into(), "ci".into()]).unwrap_err(),
        {
            let pin = super::super::files::all_pins(&w.shown_pins(&build))[0].0.id;
            w.open_pin_in_editor(&build, pin).unwrap_err()
        },
        {
            let pin = super::super::files::all_pins(&w.shown_pins(&build))[0].0.id;
            w.start_pin_agent(&build, pin).unwrap_err()
        },
        w.run(Command::NewTerminalIn, &["build".into(), "ci".into()]).unwrap_err(),
    ]
    .map(|why| why.in_english())
    {
        assert!(refused.contains("still being pinned") || refused.contains("isn't known yet"), "{refused}");
    }
    assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. })), "nothing starts in a relative folder");
    // Once its home is listed, a new pin goes absolute; the one sent as
    // typed still waits for build to keep it.
    let home = yori_client::files::Listing { folder: "/home/bob".into(), entries: vec![], cut: false };
    w.on_listed(&build, "", crate::model::files::Asker::Sidebar, Ok(home));
    let refused = w.run(Command::OpenPin, &["build".into(), "ci".into()]).unwrap_err().in_english();
    assert!(refused.contains("still being pinned"), "{refused}");
    w.run(Command::Pin, &["build".into(), "web".into()]).unwrap();
    assert_eq!(sent(&mut w).as_deref(), Some(std::path::Path::new("/home/bob/web")));
    w.run(Command::OpenPin, &["build".into(), "web".into()]).unwrap();
    let started = w.take_effects().into_iter().find_map(|e| match e {
        Effect::Start { what, .. } => what.folder,
        _ => None,
    });
    assert_eq!(started.as_deref(), Some(std::path::Path::new("/home/bob/web")));
}

#[test]
fn a_pins_new_terminal_tab_opens_in_the_session_named_after_its_folder_else_a_new_session_there() {
    let mut w = connected(None, vec![]);
    started(&mut w);
    let api = yori_client::PinId::fresh();
    let pinned = yori_client::Pins {
        pinned: vec![yori_client::Pinned::Pin(yori_client::Pin { id: api, folder: "/home/me/api".into() })],
        read_only: None,
        kept_unseen: 0,
    };
    w.on_machine_pins(&local(), Some(pinned));
    w.take_effects();
    w.run(Command::OpenPin, &["box".into(), "api".into()]).unwrap();
    let effects = w.take_effects();
    let start = effects.iter().find_map(|e| match e {
        Effect::Start { what, .. } => Some(what.clone()),
        _ => None,
    });
    let what = start.expect("a terminal starts");
    assert_eq!((what.session, what.folder.as_deref()), (None, Some(std::path::Path::new("/home/me/api"))));
    // With a session called api, a new tab in it.
    let mut sessions = crate::model::workspace::tests::listed_again(w.local_sessions());
    let mut named = terminal("api-1", TerminalState::Running);
    named.id = SessionId::new("s-api");
    named.name = "api".into();
    named.terminals[0].session = named.id.clone();
    sessions.push(named);
    w.w.on_sessions(sessions);
    w.take_effects();
    w.run(Command::OpenPin, &["box".into(), "api".into()]).unwrap();
    let what = w
        .take_effects()
        .into_iter()
        .find_map(|e| match e {
            Effect::Start { what, .. } => Some(what),
            _ => None,
        })
        .expect("a terminal starts");
    assert_eq!(what.session, Some(SessionId::new("s-api")));
}
